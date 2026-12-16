<script setup>
import { computed, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from "vue";
import FieldForm from "./FieldForm.vue";
import WireLog from "./WireLog.vue";
import { BitboxHost, bitboxGist } from "../bitbox.js";
import { emptyState, indexSchema, toFields } from "../trezor.js";

// The BitBox02 host: what the BitBoxApp does over USB, done from the page
// on the running wallet (src/drive/bitbox/live.rs). Pair over Noise (the
// code shown here is the one the device shows), set the wallet up or
// restore it, then ask for keys and signatures; U2F as a browser would.
// The device itself is driven on its face, as always; the "device" row
// taps its sliders for you (typing on its keyboard, the two-finger
// confirm), through the same input seam.

const props = defineProps({ backend: Object, model: Object });
const emit = defineEmits(["log"]);

const state = ref({ session: false, paired: false, code: "", busy: false, fingers: 0, card: null });
const entries = ref([]);
const error = ref("");
const schema = shallowRef(null);
const sending = ref(false);

// The OPTIGA units (and the Nova) start their password keyboard on digits.
const digitsFirst = computed(() => props.model?.id !== "bitbox02");
// Setup.
const entropy = ref("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
const now = () => Math.floor(Date.now() / 1000);
const timestamp = ref(String(now()));
const password = ref(digitsFirst.value ? "123456" : "wltemu");
const keyboard = ref(digitsFirst.value ? "digits" : "lower");
const word = ref("");
const mnemonic = ref("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about");
const backups = ref([]);
const backupId = ref("");
// Use.
const coin = ref("BTC");
const account = ref("m/84'/0'/0'");
const addressPath = ref("m/84'/0'/0'/0/0");
const simpleType = ref("P2WPKH");
const xpubType = ref("ZPUB");
const display = ref(true);
const message = ref("hello from wltemu");
const xpub = ref("");
const txIn = ref({ path: "m/84'/0'/0'/0/0", amount: "100000" });
const txOut = ref({ address: "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g", amount: "90000" });
const txChange = ref({ path: "m/84'/0'/0'/1/0", amount: "9000" });
// U2F.
const appId = ref("https://wltemu.example");
const challenge = ref("a challenge");
// Any request.
const reqName = ref("device_info");
const form = ref(null);

const MAX = 3000;
const host = new BitboxHost(props.backend, {
  onEntries(list, reset) {
    if (reset) entries.value = [];
    entries.value.push(...list);
    if (entries.value.length > MAX) entries.value.splice(0, entries.value.length - MAX);
    for (const e of list) take(e);
  },
  onState(h) {
    state.value = { session: !!h.session, paired: !!h.paired, code: h.code ?? "", busy: !!h.busy, fingers: h.fingers ?? 0, card: h.card ?? null };
  },
});

// Results that fill the forms: the account xpub for signing, the card's backups.
function take(e) {
  if (e.dir !== "in") return;
  const f = (n) => e.fields.find((x) => x.name === n)?.value;
  if (e.name === "pub" && /^xpub/.test(f("pub") ?? "")) xpub.value = f("pub");
  if (e.name === "list_backups") {
    backups.value = e.fields.filter((x) => x.name === "info").map((x) => Object.fromEntries(x.value.map((y) => [y.name, y.value])));
    if (backups.value.length && !backups.value.some((b) => b.id === backupId.value)) backupId.value = backups.value[0].id;
  }
}

const last = computed(() => {
  for (let i = entries.value.length - 1; i >= 0; i--) {
    const e = entries.value[i];
    if (e.dir === "in" && e.name !== "btc_sign_next") return e;
  }
  return null;
});
const requests = computed(() => schema.value?.msg("Request")?.fields ?? []);
const reqDef = computed(() => requests.value.find((f) => f.name === reqName.value) ?? null);
watch([reqName, schema], () => {
  form.value = reqDef.value && schema.value ? reactive(emptyState(schema.value, reqDef.value.ref)) : null;
});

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

onMounted(() =>
  guard(async () => {
    schema.value = indexSchema(await host.schema());
    await host.reload();
  }),
);
onBeforeUnmount(() => host.dispose());

const start = () => guard(() => host.start());
const stop = () => guard(() => host.stop());

/** A call, starting the session first when there is none. */
function act(name, args = {}) {
  return guard(async () => {
    if (!state.value.session) await host.start();
    const r = await host.call(name, args);
    if (r?.session !== undefined) host.onState(r);
    // Taps queued: shown at once (the next push or poll says when they end).
    if (typeof r?.taps === "number") state.value = { ...state.value, fingers: Math.max(state.value.fingers, r.taps) };
    return r;
  });
}
const request = (name, fields = {}) => act("request", { name, fields });

// -- setup ---------------------------------------------------------------------

const setPassword = () => request("set_password", { entropy: entropy.value.trim() });
const randomEntropy = () => (entropy.value = [...crypto.getRandomValues(new Uint8Array(32))].map((b) => b.toString(16).padStart(2, "0")).join(""));
const stamp = () => ({ timestamp: timestamp.value.trim(), timezone_offset: 0 });
const typePassword = () => act("type", { text: password.value, keyboard: keyboard.value });

async function listBackups() {
  await request("list_backups");
}

// -- use -------------------------------------------------------------------------

function getXpub() {
  return request("btc_pub", { coin: coin.value, keypath: account.value, xpub_type: xpubType.value, display: display.value });
}
function getAddress() {
  return request("btc_pub", { coin: coin.value, keypath: addressPath.value, script_config: { simple_type: simpleType.value }, display: display.value });
}
function signMessage() {
  return request("btc", {
    sign_message: { coin: coin.value, script_config: { script_config: { simple_type: simpleType.value }, keypath: addressPath.value }, msg: { text: message.value } },
  });
}
async function fetchAccountXpub() {
  await request("btc_pub", { coin: "BTC", keypath: account.value, xpub_type: "XPUB", display: false });
}
function signTx() {
  return act("signTx", {
    account: account.value,
    xpub: xpub.value.trim(),
    inputs: [txIn.value],
    outputs: [txOut.value],
    change: txChange.value.path.trim() ? [txChange.value] : [],
  });
}

function sendForm() {
  let fields;
  try {
    fields = toFields(schema.value, reqDef.value.ref, form.value);
  } catch (e) {
    error.value = e.message;
    return;
  }
  request(reqName.value, fields);
}

function clear() {
  entries.value = [];
}
</script>

<template>
  <section class="bitbox">
    <header class="head">
      <h2>bitbox02 host</h2>
      <span class="state" :class="{ on: state.session }">{{ state.session ? (state.paired ? "paired" : "session open") : "no session" }}</span>
      <span v-if="state.busy" class="state on busy">working</span>
      <span v-if="state.fingers" class="state taps" title="taps still to play on the device">{{ state.fingers }} taps queued</span>
      <span class="grow"></span>
      <button v-if="!state.session" class="go" @click="start">start session</button>
      <button v-else class="stop" @click="stop">end session</button>
    </header>
    <p v-if="error" class="err mono">{{ error }}</p>

    <div class="cols">
      <div class="compose">
        <div class="sub">connect</div>
        <div class="quick">
          <button class="act" :disabled="sending" title="the unencrypted device info: version, platform, initialized" @click="act('info')">info</button>
          <button class="act" :disabled="sending" title="reset the device's host session (firmware 9.28 on)" @click="act('reset')">reset</button>
          <button class="act pair" :disabled="sending" title="the Noise handshake; the device shows the pairing code" @click="act('pair')">pair</button>
        </div>
        <div v-if="state.code" class="code" :class="{ ok: state.paired }">
          <span class="dim">pairing code</span>
          <span class="mono pcode">{{ state.code }}</span>
          <span class="dim">{{ state.paired ? "paired" : "the same on the device? confirm it there (top right)" }}</span>
        </div>

        <div class="sub">device <span class="dim lower">(taps its sliders for you)</span></div>
        <div class="quick">
          <button class="act" :disabled="sending" title="tap the upper slider's right end: the check mark, OK, next" @click="act('confirm')">tap ✓</button>
          <button class="act" :disabled="sending" title="tap the upper slider's left end: back, cancel" @click="act('tap', { x: 5, y: 4 })">tap ✕</button>
          <button class="act" :disabled="sending" title="the lower slider's left end (a choice: 12 words)" @click="act('tap', { x: 10, y: 60 })">tap ◀ below</button>
          <button class="act" :disabled="sending" title="the lower slider's right end (a choice: 24 words)" @click="act('tap', { x: 118, y: 60 })">tap ▶ below</button>
          <button class="act wait" :disabled="sending" title="the taps after this wait 2 s of the device's time (for the next screen to come up)" @click="act('wait', { ms: 2000 })">wait 2 s</button>
          <button class="act hold" :disabled="sending" title="hold both sliders until the arrows meet: confirms a password, a backup, a transaction" @click="act('hold')">hold both</button>
          <button v-if="state.fingers" class="act" @click="act('clearTaps')">drop queued taps</button>
        </div>
        <div class="qform">
          <label>password</label>
          <div class="pathrow">
            <input v-model="password" class="mono pw" spellcheck="false" />
            <select v-model="keyboard" class="kb" title="the keyboard the device opens on">
              <option value="lower">from abc</option>
              <option value="digits">from 123</option>
            </select>
            <button class="act type" :disabled="sending || !password" title="type it on the device's keyboard; then hold both to confirm" @click="typePassword">type</button>
          </div>
          <label>word</label>
          <div class="pathrow">
            <input v-model="word" class="mono" placeholder="one BIP-39 word" spellcheck="false" />
            <button class="act" :disabled="sending || !word.trim()" @click="act('word', { word: word })">type</button>
          </div>
          <label v-if="state.card !== null">microSD</label>
          <div v-if="state.card !== null" class="pathrow">
            <span class="mono dim">{{ state.card ? "a card is in" : "no card" }}</span>
            <button v-if="!state.card" class="act card-in" :disabled="sending" title="a blank FAT-formatted 32 MiB card" @click="act('card', { insert: true })">insert blank card</button>
            <button v-else class="act" :disabled="sending" @click="act('card', { insert: false })">eject</button>
            <span class="dim hint-card" title="a card image holding a backup (one this panel made, downloaded from the card panel) goes in there; then list and restore">a card with backups: the microSD card panel's "insert image…"</span>
          </div>
        </div>

        <div class="sub">set up</div>
        <div class="qform">
          <label>entropy</label>
          <div class="pathrow">
            <input v-model="entropy" class="mono" spellcheck="false" title="the host's 32 bytes, mixed into the new seed" />
            <button class="mini" title="fresh random bytes" @click="randomEntropy">random</button>
          </div>
          <label>time</label>
          <div class="pathrow">
            <input v-model="timestamp" class="mono" spellcheck="false" title="Unix time the device dates the seed and backup with" />
            <button class="mini" @click="timestamp = String(now())">now</button>
          </div>
        </div>
        <div class="quick">
          <button class="act create" :disabled="sending" title="a new seed under a device password: type it twice on the device, each time held to confirm" @click="setPassword">create wallet</button>
          <button class="act backup-sd" :disabled="sending" title="the backup onto the microSD card" @click="request('create_backup', stamp())">backup to microSD</button>
          <button class="act" :disabled="sending" title="the backup as recovery words, read off the device and checked there" @click="request('show_mnemonic')">backup: recovery words</button>
        </div>
        <div class="qform">
          <label>words</label>
          <textarea v-model="mnemonic" class="mono words" rows="2" spellcheck="false"></textarea>
        </div>
        <div class="quick">
          <button class="act" :disabled="sending" title="restore from recovery words, entered on the device" @click="request('restore_from_mnemonic', stamp())">restore from words</button>
          <button class="act" :disabled="sending || !mnemonic.trim()" title="type these words on the device's keyboard, each confirmed (12 or 18)" @click="act('words', { mnemonic })">type the words</button>
        </div>
        <div class="quick">
          <button class="act" :disabled="sending" @click="listBackups">list microSD backups</button>
          <select v-if="backups.length" v-model="backupId" class="mono backups">
            <option v-for="b in backups" :key="b.id" :value="b.id">{{ b.name || "(no name)" }} · {{ new Date((b.timestamp ?? 0) * 1000).toISOString().slice(0, 10) }}</option>
          </select>
          <button class="act" :disabled="sending || !backupId" title="restore the chosen backup from the card" @click="request('restore_backup', { id: backupId, ...stamp() })">restore from microSD</button>
        </div>

        <div class="sub">use</div>
        <div class="quick">
          <button class="act" :disabled="sending" @click="request('device_info')">device info</button>
          <button class="act" :disabled="sending" @click="request('fingerprint')">fingerprint</button>
        </div>
        <div class="qform">
          <label>coin</label>
          <div class="pathrow">
            <select v-model="coin"><option v-for="c in ['BTC', 'TBTC', 'LTC', 'TLTC']" :key="c">{{ c }}</option></select>
            <label class="opt"><input v-model="display" type="checkbox" /> show on the device</label>
          </div>
          <label>account</label>
          <div class="pathrow">
            <input v-model="account" class="mono" spellcheck="false" />
            <select v-model="xpubType" class="kb"><option v-for="t in ['XPUB', 'YPUB', 'ZPUB', 'TPUB', 'VPUB', 'UPUB']" :key="t">{{ t }}</option></select>
            <button class="act" :disabled="sending" @click="getXpub">xpub</button>
          </div>
          <label>address</label>
          <div class="pathrow">
            <input v-model="addressPath" class="mono" spellcheck="false" />
            <select v-model="simpleType" class="kb"><option v-for="t in ['P2WPKH', 'P2WPKH_P2SH', 'P2TR']" :key="t">{{ t }}</option></select>
            <button class="act" :disabled="sending" @click="getAddress">address</button>
          </div>
          <label>message</label>
          <div class="pathrow">
            <input v-model="message" class="mono" spellcheck="false" />
            <button class="act" :disabled="sending" title="signed with the key at the address path" @click="signMessage">sign</button>
          </div>
        </div>
        <div class="sub">sign a transaction <span class="dim lower">(P2WPKH; the spent output is made up)</span></div>
        <div class="qform">
          <label>xpub</label>
          <div class="pathrow">
            <input v-model="xpub" class="mono" placeholder="the account's xpub" spellcheck="false" />
            <button class="mini" :disabled="sending" title="ask the device for the account's xpub (not shown)" @click="fetchAccountXpub">fetch</button>
          </div>
          <label>in</label>
          <div class="pathrow"><input v-model="txIn.path" class="mono" spellcheck="false" /><input v-model="txIn.amount" class="mono amt" spellcheck="false" /></div>
          <label>out</label>
          <div class="pathrow"><input v-model="txOut.address" class="mono" spellcheck="false" /><input v-model="txOut.amount" class="mono amt" spellcheck="false" /></div>
          <label>change</label>
          <div class="pathrow"><input v-model="txChange.path" class="mono" placeholder="(none)" spellcheck="false" /><input v-model="txChange.amount" class="mono amt" spellcheck="false" /></div>
        </div>
        <div class="quick">
          <button class="act sign-tx" :disabled="sending || !xpub.trim()" @click="signTx">sign transaction</button>
        </div>

        <div class="sub">u2f <span class="dim lower">(the multi edition; as a browser, on the U2F interface)</span></div>
        <div class="qform">
          <label>app id</label>
          <input v-model="appId" class="mono" spellcheck="false" />
          <label>challenge</label>
          <input v-model="challenge" class="mono" spellcheck="false" />
        </div>
        <div class="quick">
          <button class="act" :disabled="sending" @click="act('u2fInit')">init</button>
          <button class="act" :disabled="sending" @click="act('u2fRegister', { appId, challenge })">register</button>
          <button class="act" :disabled="sending" @click="act('u2fAuth', { appId, challenge })">authenticate</button>
        </div>

        <div class="sub">any request</div>
        <div v-if="schema" class="picker">
          <select v-model="reqName" class="mono">
            <option v-for="f in requests" :key="f.name" :value="f.name">{{ f.name }}</option>
          </select>
          <button class="go" :disabled="sending || !reqDef" @click="sendForm">send</button>
        </div>
        <FieldForm v-if="reqDef && form" :key="reqName" :schema="schema" :msg="reqDef.ref" :state="form" />
      </div>

      <div class="history">
        <div class="sub hrow">
          <span>usb · {{ entries.length }}</span>
          <button class="mini" @click="clear">clear</button>
        </div>
        <div v-if="last && bitboxGist(last)" class="answer" :class="{ fail: last.name === 'failed' || last.name === 'error' }">
          <span class="dim">{{ last.name }}</span>
          <span class="mono">{{ bitboxGist(last) }}</span>
        </div>
        <WireLog :entries="entries" :describe="bitboxGist" class="log" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.bitbox { align-self: stretch; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); padding: 14px 16px; }
.head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; font-size: 12px; }
.head h2 { margin: 0; font: 600 11px/1 var(--mono); letter-spacing: .12em; text-transform: uppercase; color: var(--dim); }
.state { font: 600 10px/1 var(--mono); letter-spacing: .08em; text-transform: uppercase; padding: 4px 7px; border-radius: 4px; background: var(--raise); color: var(--dim); }
.state.on { color: var(--ok); }
.state.taps { color: var(--accent); }
.opt { display: inline-flex; align-items: center; gap: 5px; color: var(--dim); white-space: nowrap; }
.grow { flex: 1; }
.go { font: 600 10px/1 var(--mono); letter-spacing: .1em; text-transform: uppercase; padding: 6px 10px; border-radius: 4px; background: var(--accent); color: #000; }
.err { color: var(--bad); font-size: 12px; margin: 8px 0 0; white-space: pre-wrap; }
.cols { display: grid; grid-template-columns: minmax(280px, 1fr) minmax(300px, 1.2fr); gap: 18px; margin-top: 12px; }
@media (max-width: 1300px) { .cols { grid-template-columns: 1fr; } }
.sub { margin: 12px 0 6px; font: 600 10px/1 var(--mono); letter-spacing: .1em; text-transform: uppercase; color: var(--dim); }
.sub .lower { text-transform: none; letter-spacing: 0; font-weight: 400; }
.compose .sub:first-child, .history .sub:first-child { margin-top: 0; }
.quick { display: flex; flex-wrap: wrap; gap: 6px; margin: 6px 0; align-items: center; }
.act { padding: 5px 10px; border-radius: 5px; border: 1px solid var(--line); background: var(--raise); font: 12px var(--mono); white-space: nowrap; }
.act:hover { border-color: var(--accent); }
.qform { display: grid; grid-template-columns: 70px 1fr; gap: 6px 10px; align-items: center; font-size: 12px; color: var(--dim); }
.pathrow, .picker { display: flex; gap: 6px; align-items: center; }
.picker { margin-bottom: 10px; }
input:not([type]), input.mono, select, textarea { width: 100%; background: var(--raise); border: 1px solid var(--line); border-radius: 4px; color: var(--fg); padding: 4px 6px; font: 12px var(--mono); }
.kb { width: 110px !important; flex: none; }
.amt { width: 90px !important; flex: none; }
.backups { width: auto !important; max-width: 220px; }
.words { resize: vertical; }
.code { display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; margin: 6px 0; border-radius: 6px; border: 1px solid #ffb20055; background: #ffb2000d; font-size: 12px; }
.code.ok { border-color: #3ccf8e44; background: #3ccf8e0d; }
.pcode { font-size: 15px; letter-spacing: .06em; color: var(--fg); }
.hrow { display: flex; justify-content: space-between; align-items: center; }
.mini { padding: 2px 7px; border-radius: 4px; color: var(--dim); border: 1px solid var(--line); font: 11px var(--mono); white-space: nowrap; }
.answer { display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; margin-bottom: 8px; border-radius: 6px; border: 1px solid #3ccf8e44; background: #3ccf8e0d; font-size: 12px; word-break: break-all; }
.answer.fail { border-color: #ff5c5c55; background: #ff5c5c0d; color: var(--bad); }
.log { max-height: 620px; }
</style>
