<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import WireLog from "./WireLog.vue";
import { ABANDON, BTC_PATHS, PanelHost, accountOf, download, field, fromBase64, lastIn, psbtBase64 } from "../hosts.js";

// The LNbits hardware wallet (Bowser) host: what the LNbits OnchainWallet
// extension does over the device's serial link, done from the page on the
// running wallet (src/drive/lnbits/live.rs). Pair (the device shows a code
// to compare), then every command goes encrypted. The device keeps running
// and takes its buttons meanwhile: what it shows for review is accepted on
// the device face above.

const props = defineProps({ backend: Object });
const emit = defineEmits(["log"]);

const state = ref({ session: false, paired: false, code: null, busy: null });
const entries = ref([]);
const error = ref("");
const network = ref("Mainnet");
const password = ref("password1");
const words = ref(ABANDON);
const path = ref("m/84'/0'/0'/0/0");
const address = ref("");
const psbt = ref("");
const line = ref("/help");

const MAX = 3000;
const host = new PanelHost(props.backend, "lnbits", {
  onEntries(list, reset) {
    if (reset) entries.value = [];
    entries.value.push(...list);
    if (entries.value.length > MAX) entries.value.splice(0, entries.value.length - MAX);
  },
  onState(h) {
    state.value = { session: !!h.session, paired: !!h.paired, code: h.code ?? null, busy: h.busy ?? null };
  },
});

// The last line from the device (or the session's own note), made readable.
const answer = computed(() => {
  const e = lastIn(entries.value, (x) => x.name !== "/log") ?? null;
  const note = entries.value.length && entries.value[entries.value.length - 1].name === "host" ? entries.value[entries.value.length - 1] : null;
  const pick = note && (!e || note.index > e.index) ? note : e;
  if (!pick) return null;
  if (pick.name === "host") return { name: "wltemu", text: field(pick, "note") };
  const args = field(pick, "args") ?? "";
  // Bowser answers 1 for done and 0 for refused, but for /pair and /ping, where 0 is its success.
  const ok = ["/pair", "/ping"].includes(pick.name) || !/^0(\s|$)/.test(args);
  return { name: pick.name, text: args, fail: !ok, signed: pick.name === "/sign" && ok ? args.replace(/^1\s+/, "") : null };
});

async function guard(fn) {
  error.value = "";
  try {
    return await fn();
  } catch (e) {
    error.value = e.message;
  }
}

onMounted(() => guard(() => host.reload()));
onBeforeUnmount(() => host.dispose());

const start = () => guard(() => host.start());
const stop = () => guard(() => host.stop());
const act = (name, args) =>
  guard(async () => {
    if (!state.value.session) await host.start();
    await host.act(name, args);
  });
const send = (l) => act("Send", { line: l });
const pair = () => act("Pair");
const devicePath = (p) => p.trim().replace(/h/gi, "'");

const login = () => send(`/password ${password.value}`);
const restore = () => send(`/restore ${password.value} ${words.value.trim().split(/\s+/).join(" ")}`);
const wipe = () => send(`/wipe ${password.value}`);
const xpub = () => send(`/xpub ${network.value} ${devicePath(accountOf(path.value))}`);
const showAddress = () => send(`/address ${network.value} ${devicePath(path.value)} ${address.value.trim() || "-"}`);
function sendPsbt() {
  const b64 = psbt.value.trim();
  if (!b64) return (error.value = "paste a PSBT (Base64) or load a file");
  return act("Psbt", { network: network.value, psbt: b64 });
}
async function psbtFile(ev) {
  const f = ev.target.files?.[0];
  ev.target.value = "";
  if (f) psbt.value = psbtBase64(new Uint8Array(await f.arrayBuffer()));
}
const sign = () => send("/sign");
function saveSigned() {
  if (answer.value?.signed) download("signed.psbt", fromBase64(answer.value.signed));
}
const clear = () => (entries.value = []);
</script>

<template>
  <section class="host lnbits">
    <header class="head">
      <h2>lnbits host</h2>
      <span class="state" :class="{ on: state.session }">{{ state.session ? "session open" : "no session" }}</span>
      <span v-if="state.paired" class="state on paired" title="the code the device shows for this pairing: compare it">paired · code {{ state.code }}</span>
      <span v-if="state.busy" class="state warn">{{ state.busy }}</span>
      <label class="opt">network
        <select v-model="network" class="net">
          <option>Mainnet</option>
          <option>Testnet</option>
        </select>
      </label>
      <span class="grow"></span>
      <button v-if="!state.session" class="go" @click="start">start session</button>
      <button v-else class="stop" @click="stop">end session</button>
    </header>
    <p class="note">
      At its first boot the device shows its image's SHA-256: press <b>accept</b> on the device; it then opens a <b>10-second pairing window</b>
      (“Open for pairing”). <b>Pair</b> within it; the device shows <code>Code:</code> and five characters, which must be the code above. Every
      command after that goes encrypted. A PSBT goes over in chunks; review each output and the fee with accept on the device, then <b>sign</b>.
    </p>
    <p v-if="error" class="err mono">{{ error }}</p>

    <div class="cols">
      <div class="compose">
        <div class="sub">link</div>
        <div class="quick">
          <button class="act" @click="send('/ping')">/ping</button>
          <button class="act pair" title="/pair with the host's key; the device shows the code" @click="pair">pair</button>
          <button class="act" @click="send('/check-pairing')">/check-pairing</button>
        </div>

        <div class="sub">wallet</div>
        <div class="qform">
          <label>password</label>
          <input v-model="password" class="mono password" spellcheck="false" title="at least 8 letters or digits" />
          <label>words</label>
          <textarea v-model="words" class="mono words" rows="2" spellcheck="false"></textarea>
        </div>
        <div class="quick">
          <button class="act restore" title="/restore: the words, kept under the password" @click="restore">restore</button>
          <button class="act" title="/wipe: a new 24-word wallet from the device's RNG, shown on its screen" @click="wipe">generate (wipe)</button>
          <button class="act" title="/password: unlock the wallet kept on the device" @click="login">log in</button>
          <button class="act" title="/seed: show the words on the device" @click="send('/seed')">/seed</button>
        </div>

        <div class="sub">keys and addresses</div>
        <div class="qform">
          <label>path</label>
          <div class="pathrow">
            <input v-model="path" class="mono path" spellcheck="false" />
            <select class="presets" @change="path = $event.target.value; $event.target.value = ''">
              <option value="">paths…</option>
              <option v-for="[p, d] in BTC_PATHS" :key="p" :value="p">{{ p }} — {{ d }}</option>
            </select>
          </div>
          <label>address</label>
          <input v-model="address" class="mono" placeholder="(optional) the address to compare" spellcheck="false" />
        </div>
        <div class="quick">
          <button class="act xpub" title="/xpub: the account key (the path's first three levels) and fingerprint" @click="xpub">/xpub</button>
          <button class="act" title="/address: derived and shown on the device" @click="showAddress">/address</button>
        </div>

        <div class="sub">sign a psbt</div>
        <textarea v-model="psbt" class="mono psbt" rows="3" placeholder="PSBT, Base64" spellcheck="false"></textarea>
        <div class="quick">
          <label class="act file">load file<input type="file" @change="psbtFile" /></label>
          <button class="act send-psbt" :disabled="!!state.busy" title="/psbt-begin, chunks, /psbt-commit; then review on the device" @click="sendPsbt">send psbt</button>
          <button class="act sign" title="/sign: confirm on the device" @click="sign">/sign</button>
        </div>

        <div class="sub">any command</div>
        <div class="pathrow">
          <input v-model="line" class="mono line" spellcheck="false" @keyup.enter="send(line)" />
          <button class="go" @click="send(line)">send</button>
        </div>
      </div>

      <div class="history">
        <div class="sub hrow">
          <span>serial · {{ entries.length }}</span>
          <button class="mini" @click="clear">clear</button>
        </div>
        <div v-if="answer" class="answer" :class="{ fail: answer.fail }">
          <span class="dim">{{ answer.name }}</span>
          <span class="mono result">{{ answer.text }}</span>
          <span v-if="answer.signed" class="row"><button class="mini" @click="saveSigned">download signed psbt</button></span>
        </div>
        <WireLog :entries="entries" class="log" />
      </div>
    </div>
  </section>
</template>

<style scoped src="./host-panel.css"></style>
