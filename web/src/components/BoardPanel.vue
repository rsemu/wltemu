<script setup>
import { computed, onMounted, ref } from "vue";
import { capabilities } from "../capabilities.js";

// What a person does to the board itself rather than through its keys or
// a host: unplug it and plug it in again (`Wallet::power_cycle`; what a
// Coldcard's "Replug" or a BitBox02's restart asks for), pull its USB power
// on a board that can run from its battery (`Wallet::external_power`), tap
// a phone on its NFC antenna (`Wallet::nfc_tap`). And what cannot be done
// here, and why (capabilities.js `notes`). The same calls in the tab and
// over the local server.

const props = defineProps({ model: Object, backend: Object, live: Boolean });
const emit = defineEmits(["log"]);

const caps = computed(() => capabilities(props.model));
const busy = ref(false);
const usbPower = ref(true);
// A control the board answered "not modelled" to is greyed out, with why.
const refused = ref({});

async function guard(what, fn) {
  busy.value = true;
  try {
    await fn();
  } catch (e) {
    if (/^not implemented/i.test(e.message)) refused.value = { ...refused.value, [what]: e.message };
    emit("log", `${what}: ${e.message}`, "warn");
  } finally {
    busy.value = false;
  }
}

const replug = () =>
  guard("replug", async () => {
    await props.backend.powerCycle();
    emit("log", "board: unplugged and plugged in again");
  });

const power = () =>
  guard("usb power", async () => {
    const on = !usbPower.value;
    await props.backend.externalPower(on);
    usbPower.value = on;
    emit("log", on ? "board: USB power plugged in" : "board: USB power pulled (on its battery)");
  });

// The smartcard slot (the Specter Shield's): whether a card is in, asked of
// the board when the wallet opens.
const card = ref(null);
onMounted(async () => {
  if (!props.live || !caps.value.smartcard) return;
  try {
    card.value = (await props.backend.smartcard()).inserted;
  } catch (e) {
    refused.value = { ...refused.value, smartcard: e.message };
  }
});
const smartcard = () =>
  guard("smartcard", async () => {
    const r = await props.backend.smartcard(!card.value);
    card.value = r.inserted;
    emit("log", r.inserted ? "board: the smartcard pushed into its slot" : "board: the smartcard pulled out of its slot");
  });

function text(hex) {
  const b = (hex.match(/../g) ?? []).map((h) => parseInt(h, 16));
  return b.map((c) => (c >= 0x20 && c < 0x7f ? String.fromCharCode(c) : "·")).join("");
}

const tap = () =>
  guard("nfc", async () => {
    const r = await props.backend.nfcTap();
    const hex = r?.hex ?? "";
    emit("log", hex ? `nfc: the phone read ${hex.length / 2} bytes: ${text(hex).replace(/·+/g, "·").slice(0, 160)}` : "nfc: the tag did not answer (its RF side is off)");
  });
</script>

<template>
  <section v-if="live || caps.notes.length" class="host board">
    <header class="head">
      <h2>board</h2>
      <template v-if="live">
        <button class="act replug" :disabled="busy || !!refused.replug" :title="refused.replug ?? 'unplug and plug in again: a power-on reset that keeps flash, secure elements and cards'" @click="replug">replug</button>
        <button v-if="caps.battery" class="act usbpower" :disabled="busy || !!refused['usb power']" :title="refused['usb power'] ?? 'pull or plug the USB cable\'s power (the data link stays)'" @click="power">{{ usbPower ? "pull usb power" : "plug usb power" }}</button>
        <button v-if="caps.smartcard" class="act smartcard" :disabled="busy || card === null || !!refused.smartcard" :title="refused.smartcard ?? 'push the smartcard into its slot, or pull it out (it keeps what it stored)'" @click="smartcard">{{ card ? "pull smartcard" : "insert smartcard" }}</button>
        <span v-if="caps.smartcard && card !== null" class="state" :class="{ on: card }">{{ card ? "smartcard in" : "no smartcard" }}</span>
        <button v-if="caps.nfc" class="act nfc" :disabled="busy || !!refused.nfc" :title="refused.nfc ?? 'a phone taps the NFC antenna and reads the tag'" @click="tap">nfc tap</button>
      </template>
    </header>
    <ul v-if="caps.notes.length" class="notes">
      <li v-for="(n, i) in caps.notes" :key="i" class="note">{{ n }}</li>
    </ul>
  </section>
</template>

<style scoped src="./host-panel.css"></style>
<style scoped>
.notes { list-style: none; margin: 0; padding: 0; }
.notes .note { margin-top: 8px; }
</style>
