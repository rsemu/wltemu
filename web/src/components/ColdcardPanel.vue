<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import WireLog from "./WireLog.vue";
import { BTC_PATHS, PanelHost, accountOf, download, field, hexBytes, lastIn, psbtBase64, purpose, toBase64 } from "../hosts.js";

// The Coldcard host: what Coinkite's `ckcc` tool or a desktop wallet does
// over USB (the ckcc protocol, hw-reference usb-ckcc-protocol.md), done from
// the page on the running wallet (src/drive/ckcc/live.rs). Stock firmware on
// the Mk3, Mk4, Mk5 and Q, and CatCard in its ckcc USB mode. The device
// keeps running and takes its keys meanwhile: what it asks to approve is
// approved on the device face above; the session polls until it is.

const props = defineProps({ backend: Object, model: Object });
const emit = defineEmits(["log"]);

const state = ref({ session: false, encrypted: false, idle: true, xfp: null });
const entries = ref([]);
const error = ref("");
// The Mk3's firmware speaks link versions 1 and 2; the Mk4 and later 3.
const version = ref(props.model?.id === "coldcard-mk3" ? "1" : "3");
const path = ref("m/84'/0'/0'/0/0");
const message = ref("hello from wltemu");
const psbt = ref("");
const finalize = ref(false);
const passphrase = ref("");
const opcode = ref("vers");
const arg = ref("");

const MAX = 3000;
const host = new PanelHost(props.backend, "ckcc", {
  onEntries(list, reset) {
    if (reset) entries.value = [];
    entries.value.push(...list);
    if (entries.value.length > MAX) entries.value.splice(0, entries.value.length - MAX);
  },
  onState(h) {
    state.value = { session: !!h.session, encrypted: !!h.encrypted, idle: h.idle ?? true, xfp: h.xfp ?? null };
  },
});

const format = computed(() => ({ 84: "p2wpkh", 49: "p2sh-p2wpkh", 44: "p2pkh", 86: "p2tr" })[purpose(path.value)] ?? "p2wpkh");

// The last outcome, made readable.
const answer = computed(() => {
  const e = lastIn(entries.value);
  if (!e) return null;
  const f = (n) => field(e, n);
  const bytesOut = (n, file) => ({ name: e.name, file, data: f(n) });
  switch (e.name) {
    case "mypb":
      return { name: "link up", text: `fingerprint ${f("xfp")}${f("xpub") ? ` · ${f("xpub")}` : ""}` };
    case "xpub":
    case "pass":
      return { name: e.name, text: f("xpub") };
    case "addr":
      return { name: "address", text: f("address") };
    case "msg":
    case "smrx":
      return { name: "signed message", text: `${f("address")} · ${toBase64(hexBytes(f("signature") ?? ""))}` };
    case "mitm":
      return { name: "mitm", text: "the device signed the session key with its master key (checked)" };
    case "psbt":
      return { ...bytesOut("psbt", "signed.psbt"), text: toBase64(hexBytes(f("psbt"))) };
    case "tx":
      return { ...bytesOut("tx", "signed.txn"), text: f("tx") };
    case "backup":
      return { ...bytesOut("backup", "backup.7z"), text: `backup file, ${f("backup").length / 2} bytes (7-Zip, AES; the password is the words the device shows)` };
    case "asci":
      return { name: e.name, text: f("text") };
    case "okay":
      return { name: "okay", text: "done" };
    case "refu":
      return { name: "refused", text: "the device refused (or the person at it did)", fail: true };
    case "busy":
      return { name: "busy", text: "the device is busy", fail: true };
    case "err_":
    case "error":
      return { name: "error", text: f("text"), fail: true };
    default:
      return null;
  }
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

const start = () => guard(() => host.start({ version: version.value === "clear" ? null : Number(version.value) }));
const stop = () => guard(() => host.stop());
const op = (args) =>
  guard(async () => {
    if (!state.value.session) await host.start({ version: version.value === "clear" ? null : Number(version.value) });
    await host.act("Send", args);
  });
const raw = (code, a) => op(a ? { op: "raw", opcode: code, arg: a } : { op: "raw", opcode: code });
const xpub = () => op({ op: "xpub", path: accountOf(path.value) });
const addr = () => op({ op: "addr", path: path.value, format: format.value });
const msg = () => op({ op: "msg", path: path.value, format: format.value, text: message.value });
function signPsbt() {
  const b64 = psbt.value.trim();
  if (!b64) return (error.value = "paste a PSBT (Base64) or load a file");
  return op({ op: "psbt", psbt: b64, finalize: finalize.value });
}
async function psbtFile(ev) {
  const f = ev.target.files?.[0];
  ev.target.value = "";
  if (f) psbt.value = psbtBase64(new Uint8Array(await f.arrayBuffer()));
}
function save() {
  const a = answer.value;
  if (a?.data) download(a.file, hexBytes(a.data));
}
const clear = () => (entries.value = []);
</script>

<template>
  <section class="host ckcc">
    <header class="head">
      <h2>coldcard host</h2>
      <span class="state" :class="{ on: state.session }">{{ state.session ? "session open" : "no session" }}</span>
      <span v-if="state.session" class="state" :class="{ on: state.encrypted }">{{ state.encrypted ? "encrypted" : "in the clear" }}</span>
      <span v-if="state.xfp" class="state on xfp">xfp {{ state.xfp }}</span>
      <span v-if="state.session && !state.idle" class="state warn" title="a request is out; one that needs the person at the device waits for them">working</span>
      <label class="opt" title="ncry: the encrypted link's version (Mk3: 1 or 2; Mk4, Mk5, Q: 3)">link
        <select v-model="version" class="net" :disabled="state.session">
          <option value="1">v1</option>
          <option value="2">v2</option>
          <option value="3">v3</option>
          <option value="clear">clear</option>
        </select>
      </label>
      <span class="grow"></span>
      <button v-if="!state.session" class="go" @click="start">start session</button>
      <button v-else class="stop" @click="stop">end session</button>
    </header>
    <p class="note">
      The device's USB must be on: stock firmware from 5.6 turns it off with the first seed (Settings → Hardware On/Off → USB Port → Default On);
      <b>CatCard</b> speaks ckcc only in its ckcc USB mode (Settings → Hardware On/Off → USB mode → ckcc). Requests that need the person at the
      device (an address shown, a message or a PSBT signed, a backup) are approved there; the session polls until they are.
    </p>
    <p v-if="error" class="err mono">{{ error }}</p>

    <div class="cols">
      <div class="compose">
        <div class="sub">device</div>
        <div class="quick">
          <button class="act vers" title="version, build, hardware" @click="raw('vers')">version</button>
          <button class="act" title="the chain it is set to" @click="raw('blkc')">chain</button>
          <button class="act" title="the device signs the session key with its master key" :disabled="!state.encrypted" @click="op({ op: 'mitm' })">mitm check</button>
          <button class="act" title="a 7-Zip backup, encrypted under words the device shows" :disabled="!state.encrypted" @click="op({ op: 'backup' })">backup</button>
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
          <button class="act xpub" title="the account key: the path's first three levels" @click="xpub">xpub</button>
          <button class="act" :title="`${format}, shown on the device`" @click="addr">address</button>
        </div>
        <div class="qform">
          <label>message</label>
          <input v-model="message" class="mono msg" spellcheck="false" />
        </div>
        <div class="quick">
          <button class="act" title="approve on the device" @click="msg">sign message</button>
        </div>

        <div class="sub">sign a psbt</div>
        <textarea v-model="psbt" class="mono psbt" rows="3" placeholder="PSBT, Base64 or hex" spellcheck="false"></textarea>
        <div class="quick">
          <label class="act file">load file<input type="file" @change="psbtFile" /></label>
          <label class="opt" title="ask for the finalized transaction instead of the signed PSBT"><input v-model="finalize" type="checkbox" /> finalize</label>
          <button class="act sign-psbt" title="upload, then review and approve on the device" @click="signPsbt">sign psbt</button>
        </div>

        <div class="sub">passphrase</div>
        <div class="pathrow">
          <input v-model="passphrase" class="mono" placeholder="BIP-39 passphrase" spellcheck="false" />
          <button class="act" :disabled="!state.encrypted" title="applied once confirmed on the device" @click="op({ op: 'passphrase', text: passphrase })">apply</button>
        </div>

        <div class="sub">any request</div>
        <div class="pathrow">
          <input v-model="opcode" class="mono opcode" spellcheck="false" placeholder="opcode" />
          <input v-model="arg" class="mono" spellcheck="false" placeholder="argument: text or hex:..." />
          <button class="go" @click="raw(opcode.trim(), arg.trim())">send</button>
        </div>
      </div>

      <div class="history">
        <div class="sub hrow">
          <span>usb · {{ entries.length }}</span>
          <button class="mini" @click="clear">clear</button>
        </div>
        <div v-if="answer" class="answer" :class="{ fail: answer.fail }">
          <span class="dim">{{ answer.name }}</span>
          <span class="mono result">{{ answer.text }}</span>
          <span v-if="answer.data" class="row"><button class="mini" @click="save">download {{ answer.file }}</button></span>
        </div>
        <WireLog :entries="entries" class="log" />
      </div>
    </div>
  </section>
</template>

<style scoped src="./host-panel.css"></style>
