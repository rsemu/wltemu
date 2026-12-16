<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import WireLog from "./WireLog.vue";
import { PATHS, TrezorHost, gist, scriptTypeFor } from "../trezor.js";

// The KeepKey host: what KeepKey's desktop client does over USB, done from
// the page on the running wallet. A KeepKey speaks the Trezor framing with
// its own messages (src/drive/keepkey.rs), so this is the Trezor host
// session (src/drive/trezor/live.rs) with KeepKey's schema, and the flows a
// person needs on top: set up (the host's entropy answered by the session
// itself), recover (the cipher read off the device, typed here), the PIN
// matrix, then addresses and signatures. The device's one button is on its
// face, held to confirm, as always. The raw messages are in the panel below.

const props = defineProps({ backend: Object });
const emit = defineEmits(["log"]);

const error = ref("");
const state = ref({ session: false, autoAck: true, passphrase: null, entropy: false, signing: false });
const entries = ref([]);
const sending = ref(false);
// Button holds still to play (`press`, src/drive/fingers.rs).
const taps = ref(0);
// Set up.
const label = ref("wltemu");
const strength = ref(128);
const pinProtection = ref(false);
const passphraseProtection = ref(false);
const entropy = ref("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08");
const wordCount = ref(12);
const usePass = ref(false);
const passphrase = ref("");
// PIN and recovery.
const pin = ref("");
const cipher = ref("");
const word = ref("");
// Use.
const path = ref("m/84'/0'/0'/0/0");
const coin = ref("Bitcoin");
const show = ref(true);
const message = ref("hello from wltemu");
const txIn = ref({ path: "m/84'/0'/0'/0/0", address: "", amount: "100000" });
const txOut = ref({ address: "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g", amount: "90000" });
const txChange = ref({ path: "m/84'/0'/0'/1/0", amount: "9000" });

const MAX = 3000;
const host = new TrezorHost(props.backend, {
  onEntries(list, reset) {
    if (reset) entries.value = [];
    entries.value.push(...list);
    if (entries.value.length > MAX) entries.value.splice(0, entries.value.length - MAX);
    for (const e of list) take(e);
  },
  onState(h) {
    state.value = { session: !!h.session, autoAck: h.autoAck ?? true, passphrase: h.passphrase ?? null, entropy: !!h.entropy, signing: !!h.signing };
  },
});

// The address a GetAddress for the input's path answered fills the input.
let wantInputAddress = false;
function take(e) {
  if (e.dir === "in" && e.name === "Address" && wantInputAddress) {
    wantInputAddress = false;
    txIn.value.address = e.fields.find((f) => f.name === "address")?.value ?? "";
  }
}

// What the device waits for: the last message it sent that the session did
// not answer by itself.
const waiting = computed(() => {
  for (let i = entries.value.length - 1; i >= 0; i--) {
    const e = entries.value[i];
    if (e.dir === "out" && !e.auto) return null;
    if (e.dir === "in" && !e.auto) return e;
  }
  return null;
});
const asks = computed(() => waiting.value?.name ?? "");
const charAt = computed(() => {
  const f = (n) => waiting.value?.fields.find((x) => x.name === n)?.value;
  return asks.value === "CharacterRequest" ? `word ${(f("word_pos") ?? 0) + 1}, letter ${(f("character_pos") ?? 0) + 1}` : "";
});
const last = computed(() => {
  for (let i = entries.value.length - 1; i >= 0; i--) {
    const e = entries.value[i];
    if (e.dir === "in" && !e.auto) return e;
  }
  return null;
});
const scriptType = computed(() => scriptTypeFor(path.value));

async function guard(fn) {
  error.value = "";
  sending.value = true;
  try {
    return await fn();
  } catch (e) {
    error.value = e.message;
  } finally {
    sending.value = false;
  }
}

onMounted(() => guard(() => host.reload()));
onBeforeUnmount(() => host.dispose());

function opts() {
  return { autoAck: true, passphrase: usePass.value ? passphrase.value : null, entropy: entropy.value.trim() || null };
}
const start = () => guard(() => host.start(opts()));
const stop = () => guard(() => host.stop());

async function send(name, fields = {}) {
  return guard(async () => {
    // Every send carries the session's settings: the entropy and passphrase
    // here are what it answers with.
    await host.start(opts());
    await host.send(name, fields);
  });
}

function reset() {
  return send("ResetDevice", { strength: Number(strength.value), label: label.value, pin_protection: pinProtection.value, passphrase_protection: passphraseProtection.value });
}
function recover() {
  return send("RecoveryDevice", { word_count: Number(wordCount.value), label: label.value, enforce_wordlist: true, pin_protection: pinProtection.value, passphrase_protection: passphraseProtection.value });
}

// The PIN matrix: the device shows its digits scrambled on a 3x3 grid; the
// host sends the positions clicked, numbered as on a keypad (7 8 9 on top).
const GRID = [7, 8, 9, 4, 5, 6, 1, 2, 3];
async function sendPin() {
  await send("PinMatrixAck", { pin: pin.value });
  pin.value = "";
}

// The cipher: each key typed goes at once, as the device asks for one
// letter at a time (its scrambled alphabet read off its screen).
async function cipherKey(ev) {
  const k = ev.key;
  if (k === "Enter") {
    ev.preventDefault();
    return send("CharacterAck", { done: true });
  }
  if (k === "Backspace") {
    ev.preventDefault();
    cipher.value = cipher.value.slice(0, -1);
    return send("CharacterAck", { delete: true });
  }
  if (k === " " || /^[a-z]$/i.test(k)) {
    ev.preventDefault();
    cipher.value += k.toLowerCase();
    return send("CharacterAck", { character: k.toLowerCase() });
  }
}

// Hold the device's button 1.5 s of virtual time (a KeepKey confirms on a
// held press; past the check mark, as a person lets go once it shows),
// whatever pace the page runs the emulator at.
async function holdButton() {
  await guard(async () => {
    taps.value = (await props.backend.trezor("trezorPress", { index: 0, ms: 1500 })).taps;
  });
  while (taps.value > 0) {
    await new Promise((r) => setTimeout(r, 200));
    try {
      const h = await props.backend.trezor("trezorHistory", { from: 1e9 });
      taps.value = h.taps ?? 0;
    } catch {
      taps.value = 0;
    }
  }
}

function inputAddress() {
  wantInputAddress = true;
  return send("GetAddress", { address_n: txIn.value.path, coin_name: coin.value, script_type: scriptTypeFor(txIn.value.path), show_display: false });
}
function signTx() {
  return guard(async () => {
    await host.start(opts());
    await props.backend.trezor("trezorSignTx", {
      inputs: [txIn.value],
      outputs: [txOut.value],
      change: txChange.value.path.trim() ? [txChange.value] : [],
    });
    if (props.backend.kind !== "server") await host.refresh();
  });
}

function clear() {
  entries.value = [];
}
</script>

<template>
  <section class="keepkey">
    <header class="head">
      <h2>keepkey host</h2>
      <span class="state" :class="{ on: state.session }">{{ state.session ? "session open" : "no session" }}</span>
      <span v-if="taps" class="state taps" title="the button hold still to play">button held</span>
      <span v-if="asks" class="state on asks" :title="'the device sent ' + asks">{{ asks }}</span>
      <label class="opt" title="answer PassphraseRequest with this passphrase"><input v-model="usePass" type="checkbox" /> passphrase</label>
      <input v-if="usePass" v-model="passphrase" class="pass mono" placeholder="(empty)" spellcheck="false" />
      <span class="grow"></span>
      <button v-if="!state.session" class="go" @click="start">start session</button>
      <button v-else class="stop" @click="stop">end session</button>
    </header>
    <p v-if="error" class="err mono">{{ error }}</p>

    <div class="cols">
      <div class="compose">
        <div class="quick">
          <button class="act" :disabled="sending" @click="send('Initialize')">Initialize</button>
          <button class="act" :disabled="sending" @click="send('GetFeatures')">GetFeatures</button>
          <button class="act" :disabled="sending" title="erase the wallet (confirmed on the device)" @click="send('WipeDevice')">wipe</button>
          <button class="act hold" :disabled="sending || taps > 0" title="hold the device's button 1.5 s (of the device's time): confirms what it shows" @click="holdButton">hold button</button>
        </div>

        <div v-if="asks === 'PinMatrixRequest'" class="ask">
          <div class="sub">pin <span class="dim lower">(click where the device shows each digit)</span></div>
          <div class="pinrow">
            <div class="grid">
              <button v-for="n in GRID" :key="n" class="cell" @click="pin += String(n)">•</button>
            </div>
            <div class="pinside">
              <span class="mono">{{ "•".repeat(pin.length) || "—" }}</span>
              <button class="mini" @click="pin = pin.slice(0, -1)">⌫</button>
              <button class="act send-pin" :disabled="sending || !pin" @click="sendPin">send PIN</button>
            </div>
          </div>
        </div>
        <div v-if="asks === 'CharacterRequest'" class="ask">
          <div class="sub">recovery cipher <span class="dim lower">({{ charAt }}: type the letter the device's cipher shows; space ends a word, enter the last)</span></div>
          <input class="mono cipher" :value="cipher" placeholder="type here" spellcheck="false" autocomplete="off" @keydown="cipherKey" />
          <div class="quick">
            <button class="act" :disabled="sending" @click="send('CharacterAck', { character: ' ' })">next word</button>
            <button class="act" :disabled="sending" @click="send('CharacterAck', { done: true })">done</button>
          </div>
        </div>
        <div v-if="asks === 'WordRequest'" class="ask">
          <div class="sub">recovery word <span class="dim lower">(the word the device names)</span></div>
          <div class="pathrow">
            <input v-model="word" class="mono" spellcheck="false" @keyup.enter="send('WordAck', { word }).then(() => (word = ''))" />
            <button class="act" :disabled="sending || !word" @click="send('WordAck', { word }).then(() => (word = ''))">send</button>
          </div>
        </div>
        <div v-if="asks === 'EntropyRequest'" class="ask">
          <button class="act" :disabled="sending" @click="send('EntropyAck', { entropy })">send entropy</button>
        </div>

        <div class="sub">set up</div>
        <div class="qform">
          <label>label</label>
          <input v-model="label" class="mono" spellcheck="false" />
          <label>words</label>
          <div class="pathrow">
            <select v-model="strength" title="ResetDevice: the new seed's strength"><option :value="128">12 (new)</option><option :value="192">18 (new)</option><option :value="256">24 (new)</option></select>
            <select v-model="wordCount" title="RecoveryDevice: the phrase's length"><option :value="12">12 (restore)</option><option :value="18">18 (restore)</option><option :value="24">24 (restore)</option></select>
          </div>
          <label>protect</label>
          <div class="pathrow">
            <label class="opt"><input v-model="pinProtection" type="checkbox" /> PIN</label>
            <label class="opt"><input v-model="passphraseProtection" type="checkbox" /> passphrase</label>
          </div>
          <label>entropy</label>
          <input v-model="entropy" class="mono" spellcheck="false" title="EntropyAck: the host's share of the new seed, sent when the device asks" />
        </div>
        <div class="quick">
          <button class="act reset" :disabled="sending" title="a new wallet: write the words down off the device, holding its button on each page" @click="reset">new wallet</button>
          <button class="act recover" :disabled="sending" title="restore from recovery words, entered through the device's cipher" @click="recover">restore</button>
        </div>

        <div class="sub">use</div>
        <div class="qform">
          <label>path</label>
          <div class="pathrow">
            <input v-model="path" class="mono" spellcheck="false" />
            <select class="presets" @change="path = $event.target.value; $event.target.value = ''">
              <option value="">paths…</option>
              <option v-for="[p, d] in PATHS" :key="p" :value="p">{{ p }} — {{ d }}</option>
            </select>
          </div>
          <label>coin</label>
          <div class="pathrow">
            <input v-model="coin" class="mono" spellcheck="false" />
            <span class="dim mono st">{{ scriptType }}</span>
            <label class="opt"><input v-model="show" type="checkbox" /> show</label>
          </div>
        </div>
        <div class="quick">
          <button class="act get-address" :disabled="sending" @click="send('GetAddress', { address_n: path, coin_name: coin, script_type: scriptType, show_display: show })">GetAddress</button>
          <button class="act" :disabled="sending" title="the account key: the path's first three levels" @click="send('GetPublicKey', { address_n: path.split('/').slice(0, 4).join('/'), coin_name: coin, script_type: scriptType, show_display: show })">GetPublicKey</button>
        </div>
        <div class="qform">
          <label>message</label>
          <div class="pathrow">
            <input v-model="message" class="mono" spellcheck="false" />
            <button class="act" :disabled="sending" @click="send('SignMessage', { address_n: path, coin_name: coin, script_type: scriptType, message: { text: message } })">SignMessage</button>
          </div>
        </div>

        <div class="sub">sign a transaction <span class="dim lower">(the spent output is made up)</span></div>
        <div class="qform">
          <label>in</label>
          <div class="pathrow"><input v-model="txIn.path" class="mono" spellcheck="false" /><input v-model="txIn.amount" class="mono amt" spellcheck="false" /></div>
          <label></label>
          <div class="pathrow">
            <input v-model="txIn.address" class="mono" placeholder="the input path's address" spellcheck="false" />
            <button class="mini" :disabled="sending" title="ask the device (not shown)" @click="inputAddress">fetch</button>
          </div>
          <label>out</label>
          <div class="pathrow"><input v-model="txOut.address" class="mono" spellcheck="false" /><input v-model="txOut.amount" class="mono amt" spellcheck="false" /></div>
          <label>change</label>
          <div class="pathrow"><input v-model="txChange.path" class="mono" placeholder="(none)" spellcheck="false" /><input v-model="txChange.amount" class="mono amt" spellcheck="false" /></div>
        </div>
        <div class="quick">
          <button class="act sign-tx" :disabled="sending || !txIn.address.trim()" @click="signTx">SignTx</button>
          <span v-if="state.signing" class="dim">signing: the session answers each TxRequest</span>
        </div>
      </div>

      <div class="history">
        <div class="sub hrow">
          <span>wire · {{ entries.length }}</span>
          <button class="mini" @click="clear">clear</button>
        </div>
        <div v-if="last && gist(last)" class="answer" :class="{ fail: last.name === 'Failure' }">
          <span class="dim">{{ last.name }}</span>
          <span class="mono">{{ gist(last) }}</span>
        </div>
        <div v-else-if="last?.name === 'TxRequest' && last.fields.some((f) => f.name === 'signed_tx')" class="answer">
          <span class="dim">signed transaction</span>
          <span class="mono">{{ last.fields.find((f) => f.name === "signed_tx").value }}</span>
        </div>
        <WireLog :entries="entries" class="log" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.keepkey { align-self: stretch; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); padding: 14px 16px; }
.head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; font-size: 12px; }
.head h2 { margin: 0; font: 600 11px/1 var(--mono); letter-spacing: .12em; text-transform: uppercase; color: var(--dim); }
.state { font: 600 10px/1 var(--mono); letter-spacing: .08em; text-transform: uppercase; padding: 4px 7px; border-radius: 4px; background: var(--raise); color: var(--dim); }
.state.on { color: var(--ok); }
.state.taps { color: var(--accent); }
.state.asks { color: var(--accent); text-transform: none; }
.opt { display: inline-flex; align-items: center; gap: 5px; color: var(--dim); white-space: nowrap; }
.pass { width: 140px; }
.grow { flex: 1; }
.go { font: 600 10px/1 var(--mono); letter-spacing: .1em; text-transform: uppercase; padding: 6px 10px; border-radius: 4px; background: var(--accent); color: #000; }
.err { color: var(--bad); font-size: 12px; margin: 8px 0 0; white-space: pre-wrap; }
.cols { display: grid; grid-template-columns: minmax(280px, 1fr) minmax(300px, 1.2fr); gap: 18px; margin-top: 12px; }
@media (max-width: 1300px) { .cols { grid-template-columns: 1fr; } }
.sub { margin: 12px 0 6px; font: 600 10px/1 var(--mono); letter-spacing: .1em; text-transform: uppercase; color: var(--dim); }
.sub .lower { text-transform: none; letter-spacing: 0; font-weight: 400; }
.quick { display: flex; flex-wrap: wrap; gap: 6px; margin: 6px 0; align-items: center; }
.act { padding: 5px 10px; border-radius: 5px; border: 1px solid var(--line); background: var(--raise); font: 12px var(--mono); white-space: nowrap; }
.act:hover { border-color: var(--accent); }
.qform { display: grid; grid-template-columns: 70px 1fr; gap: 6px 10px; align-items: center; font-size: 12px; color: var(--dim); }
.pathrow { display: flex; gap: 6px; align-items: center; }
.st { font-size: 11px; white-space: nowrap; }
input:not([type]), input.mono, select { width: 100%; background: var(--raise); border: 1px solid var(--line); border-radius: 4px; color: var(--fg); padding: 4px 6px; font: 12px var(--mono); }
.presets { width: 92px !important; flex: none; }
.amt { width: 90px !important; flex: none; }
.ask { border: 1px solid #ffb20055; background: #ffb2000d; border-radius: 6px; padding: 8px 10px; margin: 8px 0; }
.ask .sub { margin-top: 0; }
.pinrow { display: flex; gap: 14px; align-items: center; }
.grid { display: grid; grid-template-columns: repeat(3, 34px); gap: 4px; }
.cell { height: 34px; border-radius: 5px; border: 1px solid var(--line); background: var(--raise); font-size: 16px; }
.cell:hover { border-color: var(--accent); }
.pinside { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
.hrow { display: flex; justify-content: space-between; align-items: center; }
.mini { padding: 2px 7px; border-radius: 4px; color: var(--dim); border: 1px solid var(--line); font: 11px var(--mono); white-space: nowrap; }
.answer { display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; margin-bottom: 8px; border-radius: 6px; border: 1px solid #3ccf8e44; background: #3ccf8e0d; font-size: 12px; word-break: break-all; }
.answer.fail { border-color: #ff5c5c55; background: #ff5c5c0d; color: var(--bad); }
.log { max-height: 560px; }
</style>
