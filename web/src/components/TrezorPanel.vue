<script setup>
import { computed, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from "vue";
import FieldForm from "./FieldForm.vue";
import WireLog from "./WireLog.vue";
import { PATHS, TrezorHost, emptyState, gist, scriptTypeFor, stateFrom, toFields } from "../trezor.js";

// The Trezor host: what trezorctl does over USB, done from the page on the
// running wallet (src/drive/trezor/live.rs). Start a session, pick any wire
// message, fill its fields in a form built from the schema, send it, and
// watch both directions; the device keeps running and takes button presses
// and touches as usual meanwhile.

// `title`: the heading (a KeepKey's raw messages go through it too).
// `model`: the catalog entry (a OneKey Touch or Pro gets its factory
// provisioning, below).
const props = defineProps({ backend: Object, thp: Boolean, model: { type: Object, default: null }, title: { type: String, default: "trezor host" } });
const emit = defineEmits(["log"]);

const schema = shallowRef(null);
const error = ref("");
const state = ref({ session: false, autoAck: true, passphrase: null, thp: false, credential: false });
const entries = ref([]);
const autoAck = ref(true);
const usePass = ref(false);
const passphrase = ref("");
const msgName = ref("GetFeatures");
const form = ref({});
const sending = ref(false);
// Quick actions.
const path = ref("m/84'/0'/0'/0/0");
const show = ref(true);
const message = ref("hello from wltemu");
const coin = ref("Bitcoin");
// THP (the Safe 7): the channel and handshake happen by themselves at the
// start; pairing is the Thp* messages below, the code read off the screen.
const useThp = ref(props.thp);
const unlock = ref(false);
const hostName = ref("wltemu");
const appName = ref("wltemu");
const code = ref("");
const autoconnect = ref(false);

const MAX = 3000;
const host = new TrezorHost(props.backend, {
  onEntries(list, reset) {
    if (reset) entries.value = [];
    entries.value.push(...list);
    if (entries.value.length > MAX) entries.value.splice(0, entries.value.length - MAX);
  },
  onState(h) {
    state.value = { session: !!h.session, autoAck: h.autoAck ?? true, passphrase: h.passphrase ?? null, thp: !!h.thp, credential: !!h.credential };
  },
});

const def = computed(() => schema.value?.msg(msgName.value) ?? null);
// `#ID`: a message by wire id the schema lacks, its payload typed as hex.
const rawId = computed(() => (/^#\d{1,5}$/.test(msgName.value.trim()) ? Number(msgName.value.trim().slice(1)) : null));
const rawHex = ref("");
const isWire = computed(() => def.value && def.value.wireId !== null);
const last = computed(() => {
  for (let i = entries.value.length - 1; i >= 0; i--) {
    const e = entries.value[i];
    if (e.dir === "in" && !e.auto) return e;
  }
  return null;
});
const scriptType = computed(() => scriptTypeFor(path.value));

// A history entry being edited: its fields fill the form of its message.
let pending = null;
watch(msgName, (n) => {
  if (!schema.value?.msg(n)) return;
  form.value = reactive(pending ?? emptyState(schema.value, n));
  pending = null;
});

async function guard(fn) {
  error.value = "";
  try {
    return await fn();
  } catch (e) {
    error.value = e.message;
  }
}

onMounted(() =>
  guard(async () => {
    schema.value = await host.schema();
    form.value = reactive(emptyState(schema.value, msgName.value));
    await host.reload();
  }),
);
onBeforeUnmount(() => host.dispose());

function opts() {
  return { autoAck: autoAck.value, passphrase: usePass.value ? passphrase.value : null, thp: useThp.value, unlock: unlock.value };
}
const start = () => guard(() => host.start(opts()));
// A new THP connection on the open session: a new channel, the pairing
// credential the device gave presented, so pairing is skipped.
const reconnect = () => guard(() => host.start({ ...opts(), reconnect: true }));
const sendCode = () =>
  guard(async () => {
    await host.code(code.value);
    code.value = "";
  });
const stop = () => guard(() => host.stop());
// Settings apply to a running session at once.
watch([autoAck, usePass, passphrase], () => state.value.session && start());

async function send(name, fields) {
  sending.value = true;
  try {
    await guard(async () => {
      if (!state.value.session) await host.start(opts());
      await host.send(name, fields);
    });
  } finally {
    sending.value = false;
  }
}

function sendForm() {
  if (rawId.value !== null) return sendRaw(rawId.value, rawHex.value.replace(/\s+/g, ""));
  let fields;
  try {
    fields = toFields(schema.value, msgName.value, form.value);
  } catch (e) {
    error.value = e.message;
    return;
  }
  send(msgName.value, fields);
}

async function sendRaw(id, hex) {
  sending.value = true;
  try {
    await guard(async () => {
      if (!/^(hex:)?([0-9a-fA-F]{2})*$/.test(hex)) throw new Error(`#${id}: the payload as hex bytes`);
      if (!state.value.session) await host.start(opts());
      await host.sendRaw(id, hex.replace(/^hex:/, ""));
    });
  } finally {
    sending.value = false;
  }
}

// A OneKey Touch or Pro leaves the factory once a host has given it a serial
// number (#10001), a device certificate (#10006) and told it to reboot
// (#30000): what the factory's station does over USB after the on-device
// tests (scenarios/onekey-touch/factory.inc). The serial and certificate
// are minted here, never a real device's (CLAUDE.md). Each waits for the
// device's Success before the next goes.
const factory = computed(() => ["onekey-touch", "onekey-pro"].includes(props.model?.id));
const hexOf = (s) => [...new TextEncoder().encode(s)].map((b) => b.toString(16).padStart(2, "0")).join("");
async function untilAnswer(from, ms = 30_000) {
  const t0 = Date.now();
  for (;;) {
    const e = entries.value.slice(from).find((x) => x.dir === "in" && !x.auto && (x.name === "Success" || x.name === "Failure"));
    if (e) {
      if (e.name === "Failure") throw new Error(`the device refused: ${gist(e)}`);
      return;
    }
    if (Date.now() - t0 > ms) throw new Error("no answer from the device");
    await new Promise((r) => setTimeout(r, 200));
  }
}
async function provision() {
  sending.value = true;
  try {
    await guard(async () => {
      if (!state.value.session) await host.start(opts());
      const serial = `WLTEMU-${props.model.id === "onekey-pro" ? "20240601" : "20221201"}-0001`;
      // A field 1 (bytes) of 300 bytes: 0a ac 02, then 0, 1, 2, ... (mod 256).
      const cert = "0aac02" + Array.from({ length: 300 }, (_, i) => (i & 0xff).toString(16).padStart(2, "0")).join("");
      for (const [id, hex] of [[10001, `0a${serial.length.toString(16).padStart(2, "0")}${hexOf(serial)}`], [10006, cert], [30000, "0800"]]) {
        const n = entries.value.length;
        await host.sendRaw(id, hex);
        if (id !== 30000) await untilAnswer(n);
      }
      emit("log", `onekey factory: serial ${serial}, a certificate minted here, reboot`);
    });
  } finally {
    sending.value = false;
  }
}

function edit(e) {
  if (!schema.value.msg(e.name)) return;
  const st = stateFrom(schema.value, e.name, e.fields);
  if (msgName.value === e.name) form.value = reactive(st);
  else {
    pending = st;
    msgName.value = e.name;
  }
}

const has = (m, f) => !!schema.value?.msg(m)?.fields.some((x) => x.name === f);
function quick(kind) {
  const base = { address_n: path.value };
  switch (kind) {
    case "Initialize":
    case "GetFeatures":
    case "WipeDevice":
      return send(kind, {});
    case "ResetDevice":
      // A new wallet: the entropy the device asks for goes by itself
      // (the session answers EntropyRequest), the words are on the device.
      return send(kind, has(kind, "strength") ? { strength: 128 } : {});
    case "GetAddress":
      return send("GetAddress", { ...base, coin_name: coin.value, script_type: scriptType.value, show_display: show.value });
    case "GetPublicKey": {
      // An account-level key: the path up to the account.
      const acct = path.value.split("/").slice(0, 4).join("/");
      const f = { address_n: acct, coin_name: coin.value, script_type: scriptType.value, show_display: show.value };
      if (!has("GetPublicKey", "script_type")) delete f.script_type;
      return send("GetPublicKey", f);
    }
    case "SignMessage":
      return send("SignMessage", { ...base, coin_name: coin.value, script_type: scriptType.value, message: { text: message.value } });
    case "ThpPairingRequest":
      return send(kind, { host_name: hostName.value, app_name: appName.value });
    case "ThpSelectMethod":
      return send(kind, { selected_pairing_method: 2 });
    case "ThpCredentialRequest":
      return send(kind, autoconnect.value ? { autoconnect: true } : {});
    case "ThpEndRequest":
      return send(kind, {});
    case "ThpCreateNewSession":
      return send(kind, usePass.value ? { passphrase: passphrase.value } : {});
  }
}

function clear() {
  entries.value = [];
}
</script>

<template>
  <section class="trezor">
    <header class="head">
      <h2>{{ title }}</h2>
      <span class="state" :class="{ on: state.session }">{{ state.session ? "session open" : "no session" }}</span>
      <label class="opt" title="answer ButtonRequest with ButtonAck by itself; the device then waits for its own button"><input v-model="autoAck" type="checkbox" /> auto ButtonAck</label>
      <label class="opt" title="answer PassphraseRequest with this passphrase"><input v-model="usePass" type="checkbox" /> passphrase</label>
      <input v-if="usePass" v-model="passphrase" class="pass mono" placeholder="(empty)" spellcheck="false" />
      <label class="opt" title="speak the Trezor Host Protocol (the Safe 7): a channel and the Noise handshake, then pairing"><input v-model="useThp" class="thp" type="checkbox" :disabled="state.session" /> THP</label>
      <label v-if="useThp" class="opt" title="the handshake asks a locked device for its PIN (otherwise: device locked)"><input v-model="unlock" type="checkbox" /> unlock</label>
      <span v-if="state.thp && state.credential" class="state on" title="presented at the next connection">credential</span>
      <span class="grow"></span>
      <button v-if="state.session && state.thp" class="act reconnect" title="a new channel, presenting the pairing credential" @click="reconnect">reconnect</button>
      <button v-if="!state.session" class="go" @click="start">start session</button>
      <button v-else class="stop" @click="stop">end session</button>
    </header>
    <p v-if="error" class="err mono">{{ error }}</p>

    <div class="cols">
      <div class="compose">
        <template v-if="useThp">
          <div class="sub">thp pairing</div>
          <div class="qform">
            <label>host</label>
            <div class="pathrow">
              <input v-model="hostName" class="mono" spellcheck="false" />
              <input v-model="appName" class="mono" spellcheck="false" title="app name" />
            </div>
          </div>
          <div class="quick thp-pair">
            <button class="act" :disabled="sending" title="the device asks to allow this host" @click="quick('ThpPairingRequest')">pair</button>
            <button class="act" :disabled="sending" title="code entry: the device shows a six-digit code" @click="quick('ThpSelectMethod')">code entry</button>
          </div>
          <div class="qform">
            <label>code</label>
            <div class="pathrow">
              <input v-model="code" class="mono thp-code" placeholder="6 digits off the screen" spellcheck="false" @keyup.enter="sendCode" />
              <button class="act" :disabled="sending || !code.trim()" @click="sendCode">send code</button>
            </div>
          </div>
          <div class="quick">
            <button class="act" :disabled="sending" title="a pairing credential for the next connection" @click="quick('ThpCredentialRequest')">credential</button>
            <label class="opt" title="ask for an autoconnect credential (only on a connection made with a credential)"><input v-model="autoconnect" type="checkbox" /> autoconnect</label>
            <button class="act" :disabled="sending" title="end pairing: the channel then takes every message" @click="quick('ThpEndRequest')">end pairing</button>
            <button class="act" :disabled="sending" title="a session with the seed (the passphrase above, when set)" @click="quick('ThpCreateNewSession')">new session</button>
          </div>
        </template>
        <div class="sub">quick</div>
        <div class="quick">
          <button class="act" :disabled="sending" @click="quick('Initialize')">Initialize</button>
          <button class="act" :disabled="sending" @click="quick('GetFeatures')">GetFeatures</button>
          <button class="act reset" :disabled="sending" title="ResetDevice: a new 12-word wallet; the host's entropy goes by itself, the rest is on the device" @click="quick('ResetDevice')">new wallet</button>
          <button class="act" :disabled="sending" title="WipeDevice: confirmed on the device" @click="quick('WipeDevice')">wipe</button>
          <button v-if="factory" class="act factory" :disabled="sending" title="after the on-device factory tests: a serial number (#10001), a device certificate (#10006), both minted here, then reboot (#30000)" @click="provision">onekey factory</button>
        </div>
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
            <span class="dim mono st" title="from the path's purpose">{{ scriptType }}</span>
          </div>
          <label>show</label>
          <label class="opt"><input v-model="show" type="checkbox" /> on the device</label>
        </div>
        <div class="quick">
          <button class="act" :disabled="sending" @click="quick('GetAddress')">GetAddress</button>
          <button class="act" :disabled="sending" title="the account key: the path's first three levels" @click="quick('GetPublicKey')">GetPublicKey</button>
        </div>
        <div class="qform">
          <label>message</label>
          <input v-model="message" class="mono" spellcheck="false" />
        </div>
        <div class="quick">
          <button class="act" :disabled="sending" @click="quick('SignMessage')">SignMessage</button>
        </div>

        <div class="sub">any message</div>
        <div v-if="schema" class="picker">
          <input v-model="msgName" class="mono" list="trezor-wire-messages" spellcheck="false" placeholder="message name" />
          <datalist id="trezor-wire-messages">
            <option v-for="m in schema.wire" :key="m.name" :value="m.name">#{{ m.wireId }}</option>
          </datalist>
          <span v-if="def" class="dim mono">#{{ def.wireId ?? "—" }}</span>
          <button class="go" :disabled="sending || (!isWire && rawId === null)" @click="sendForm">send</button>
        </div>
        <div v-if="rawId !== null" class="qform">
          <label>payload</label>
          <input v-model="rawHex" class="mono raw" placeholder="hex bytes (protobuf as is)" spellcheck="false" />
        </div>
        <p v-if="rawId !== null" class="dim">#{{ rawId }}: a message by wire id, its payload sent as is.</p>
        <p v-else-if="schema && !def" class="dim">{{ schema.wire.length }} wire messages (or #ID for one by wire id); type to search.</p>
        <p v-else-if="def && !isWire" class="dim">{{ msgName }} only travels inside another message.</p>
        <FieldForm v-if="def && form" :key="msgName" :schema="schema" :msg="msgName" :state="form" />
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
        <WireLog :entries="entries" editable class="log" @edit="edit" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.trezor { align-self: stretch; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); padding: 14px 16px; }
.head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; font-size: 12px; }
.head h2 { margin: 0; font: 600 11px/1 var(--mono); letter-spacing: .12em; text-transform: uppercase; color: var(--dim); }
.state { font: 600 10px/1 var(--mono); letter-spacing: .08em; text-transform: uppercase; padding: 4px 7px; border-radius: 4px; background: var(--raise); color: var(--dim); }
.state.on { color: var(--ok); }
.opt { display: inline-flex; align-items: center; gap: 5px; color: var(--dim); }
.pass { width: 140px; }
.grow { flex: 1; }
.go { font: 600 10px/1 var(--mono); letter-spacing: .1em; text-transform: uppercase; padding: 6px 10px; border-radius: 4px; background: var(--accent); color: #000; }
.err { color: var(--bad); font-size: 12px; margin: 8px 0 0; white-space: pre-wrap; }
.cols { display: grid; grid-template-columns: minmax(280px, 1fr) minmax(300px, 1.2fr); gap: 18px; margin-top: 12px; }
@media (max-width: 1300px) { .cols { grid-template-columns: 1fr; } }
.sub { margin: 10px 0 6px; font: 600 10px/1 var(--mono); letter-spacing: .1em; text-transform: uppercase; color: var(--dim); }
.compose .sub:first-child, .history .sub:first-child { margin-top: 0; }
.quick { display: flex; flex-wrap: wrap; gap: 6px; margin: 6px 0; }
.act { padding: 5px 10px; border-radius: 5px; border: 1px solid var(--line); background: var(--raise); font: 12px var(--mono); }
.act:hover { border-color: var(--accent); }
.qform { display: grid; grid-template-columns: 70px 1fr; gap: 6px 10px; align-items: center; font-size: 12px; color: var(--dim); }
.pathrow, .picker { display: flex; gap: 6px; align-items: center; }
.picker { margin-bottom: 10px; }
.st { font-size: 11px; white-space: nowrap; }
input:not([type]), input.mono, select { width: 100%; background: var(--raise); border: 1px solid var(--line); border-radius: 4px; color: var(--fg); padding: 4px 6px; font: 12px var(--mono); }
.presets { width: 92px !important; flex: none; }
.hrow { display: flex; justify-content: space-between; align-items: center; }
.mini { padding: 2px 7px; border-radius: 4px; color: var(--dim); border: 1px solid var(--line); font: 11px var(--mono); }
.answer { display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; margin-bottom: 8px; border-radius: 6px; border: 1px solid #3ccf8e44; background: #3ccf8e0d; font-size: 12px; word-break: break-all; }
.answer.fail { border-color: #ff5c5c55; background: #ff5c5c0d; color: var(--bad); }
.log { max-height: 520px; }
</style>
