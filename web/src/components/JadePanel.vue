<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import WireLog from "./WireLog.vue";
import { ABANDON, BTC_PATHS, PanelHost, accountOf, download, field, hexBytes, lastIn, psbtBase64, purpose, toBase64 } from "../hosts.js";

// The Jade host: what Blockstream's jadepy or a companion app does over
// Jade's CBOR RPC (USB serial on the v1 boards, USB CDC on the Plus and
// Core), done from the page on the running wallet (src/drive/jade/live.rs).
// The device keeps running and takes its buttons meanwhile: anything Jade
// shows for confirmation is confirmed on the device face above.

const props = defineProps({ backend: Object });
const emit = defineEmits(["log"]);

const state = ref({ session: false, pending: 0 });
const entries = ref([]);
const error = ref("");
const network = ref("mainnet");
const mnemonic = ref(ABANDON);
const passphrase = ref("");
const temporary = ref(true);
const path = ref("m/84'/0'/0'/0/0");
const message = ref("hello from wltemu");
const psbt = ref("");
const method = ref("get_version_info");
const params = ref("");

const MAX = 3000;
const host = new PanelHost(props.backend, "jade", {
  onEntries(list, reset) {
    if (reset) entries.value = [];
    entries.value.push(...list);
    if (entries.value.length > MAX) entries.value.splice(0, entries.value.length - MAX);
  },
  onState(h) {
    state.value = { session: !!h.session, pending: h.pending ?? 0 };
  },
});

// Jade's address variants (descriptor forms) by the path's purpose.
const variant = computed(() => ({ 84: "wpkh(k)", 49: "sh(wpkh(k))", 44: "pkh(k)", 86: "tr(k)" })[purpose(path.value)] ?? "wpkh(k)");

// The last reply, made readable: a result's text (bytes as Base64), or the error.
const last = computed(() => lastIn(entries.value));
const answer = computed(() => {
  const e = last.value;
  if (!e) return null;
  const err = field(e, "error");
  if (err) return { fail: true, name: e.name, text: `${field(e, "error.code") ?? ""} ${field(e, "error.message") ?? ""}`.trim() };
  const r = e.fields.find((f) => f.name === "result");
  if (!r) return null;
  const text = r.type === "bytes" ? toBase64(hexBytes(r.value)) : r.type === "message" ? r.value.map((f) => `${f.name}: ${f.type === "message" ? "{…}" : f.value}`).join(" · ") : String(r.value);
  return { name: e.name, text, bytes: r.type === "bytes" ? r.value : null };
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

async function rpc(m, p) {
  await guard(async () => {
    if (!state.value.session) await host.start();
    await host.act("Send", p === undefined ? { method: m } : { method: m, params: p });
  });
}

const pathArg = (p) => `path:${p.trim().replace(/'/g, "h")}`;

function setMnemonic() {
  const p = { mnemonic: mnemonic.value.trim().split(/\s+/).join(" "), temporary_wallet: temporary.value };
  if (passphrase.value) p.passphrase = passphrase.value;
  return rpc("debug_set_mnemonic", p);
}
const authUser = () => rpc("auth_user", { network: network.value });
const getXpub = () => rpc("get_xpub", { network: network.value, path: pathArg(accountOf(path.value)) });
const getAddress = () => rpc("get_receive_address", { network: network.value, path: pathArg(path.value), variant: variant.value });
const signMessage = () => rpc("sign_message", { path: pathArg(path.value), message: message.value });
function signPsbt() {
  const b64 = psbt.value.trim();
  if (!b64) return (error.value = "sign_psbt: paste a PSBT (Base64) or load a file");
  return rpc("sign_psbt", { network: network.value, psbt: `b64:${b64}` });
}
async function psbtFile(ev) {
  const f = ev.target.files?.[0];
  ev.target.value = "";
  if (f) psbt.value = psbtBase64(new Uint8Array(await f.arrayBuffer()));
}
function sendRaw() {
  let p;
  if (params.value.trim()) {
    try {
      p = JSON.parse(params.value);
    } catch (e) {
      return (error.value = `params: ${e.message}`);
    }
  }
  return rpc(method.value.trim(), p);
}
function saveResult() {
  const a = answer.value;
  if (a?.bytes) download(a.name === "sign_psbt" ? "signed.psbt" : `${a.name}.bin`, hexBytes(a.bytes));
}
function useSigned() {
  if (answer.value?.bytes) psbt.value = toBase64(hexBytes(answer.value.bytes));
}
const clear = () => (entries.value = []);
</script>

<template>
  <section class="host jade">
    <header class="head">
      <h2>jade host</h2>
      <span class="state" :class="{ on: state.session }">{{ state.session ? "session open" : "no session" }}</span>
      <span v-if="state.pending" class="state" title="requests Jade has not answered yet (it may be waiting for a press on the device)">{{ state.pending }} waiting</span>
      <label class="opt">network
        <select v-model="network" class="net">
          <option>mainnet</option>
          <option>testnet</option>
        </select>
      </label>
      <span class="grow"></span>
      <button v-if="!state.session" class="go" @click="start">start session</button>
      <button v-else class="stop" @click="stop">end session</button>
    </header>
    <p class="note">
      <b>PIN setup is not modelled.</b> A wallet set up on Jade is saved under a PIN that Jade checks with Blockstream's PIN server (the companion
      app relays it); wltemu has no PIN server, so <code>auth_user</code> on such a wallet cannot finish. Use a <b>temporary wallet</b>: restore one
      below (<code>debug_set_mnemonic</code>, development builds only; a production build answers “Unknown method”), or on the device (Options →
      Temporary Signer), then sign here.
    </p>
    <p v-if="error" class="err mono">{{ error }}</p>

    <div class="cols">
      <div class="compose">
        <div class="sub">wallet</div>
        <div class="quick">
          <button class="act" @click="rpc('get_version_info')">get_version_info</button>
          <button class="act" title="a temporary wallet answers true at once; a PIN-protected one needs the PIN server" @click="authUser">auth_user</button>
        </div>
        <div class="qform">
          <label>mnemonic</label>
          <textarea v-model="mnemonic" class="mono words" rows="2" spellcheck="false"></textarea>
          <label>passphrase</label>
          <input v-model="passphrase" class="mono" placeholder="(none)" spellcheck="false" />
          <label></label>
          <label class="opt" title="a temporary signer: kept until power-off, no PIN"><input v-model="temporary" type="checkbox" /> temporary wallet</label>
        </div>
        <div class="quick">
          <button class="act set-mnemonic" title="debug_set_mnemonic (development builds)" @click="setMnemonic">restore mnemonic</button>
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
        </div>
        <div class="quick">
          <button class="act" title="the account key: the path's first three levels" @click="getXpub">get_xpub</button>
          <button class="act" :title="`variant ${variant}; Jade shows it to confirm`" @click="getAddress">get_receive_address</button>
        </div>
        <div class="qform">
          <label>message</label>
          <input v-model="message" class="mono msg" spellcheck="false" />
        </div>
        <div class="quick">
          <button class="act" title="confirm on the device" @click="signMessage">sign_message</button>
        </div>

        <div class="sub">sign a psbt</div>
        <textarea v-model="psbt" class="mono psbt" rows="3" placeholder="PSBT, Base64" spellcheck="false"></textarea>
        <div class="quick">
          <label class="act file">load file<input type="file" accept=".psbt,.txt,*/*" @change="psbtFile" /></label>
          <button class="act sign-psbt" title="review and confirm on the device" @click="signPsbt">sign_psbt</button>
        </div>

        <div class="sub">any method</div>
        <div class="pathrow">
          <input v-model="method" class="mono method" spellcheck="false" placeholder="method" />
          <button class="go" @click="sendRaw">send</button>
        </div>
        <textarea v-model="params" class="mono params" rows="2" placeholder='params as JSON, e.g. {"network": "mainnet"}; "hex:..", "b64:..", "path:m/84h/0h/0h"' spellcheck="false"></textarea>
      </div>

      <div class="history">
        <div class="sub hrow">
          <span>rpc · {{ entries.length }}</span>
          <button class="mini" @click="clear">clear</button>
        </div>
        <div v-if="answer" class="answer" :class="{ fail: answer.fail }">
          <span class="dim">{{ answer.name }}</span>
          <span class="mono result">{{ answer.text }}</span>
          <span v-if="answer.bytes" class="row">
            <button class="mini" @click="saveResult">download</button>
            <button v-if="answer.name === 'sign_psbt'" class="mini" @click="useSigned">use as PSBT</button>
          </span>
        </div>
        <WireLog :entries="entries" class="log" />
      </div>
    </div>
  </section>
</template>

<style scoped src="./host-panel.css"></style>
