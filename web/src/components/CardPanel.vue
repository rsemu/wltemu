<script setup>
import { computed, onMounted, ref } from "vue";
import { download } from "../hosts.js";

// The microSD card in the wallet's slot (src/drive/card.rs): put a file on
// it (a PSBT to sign from the card), take off what the device wrote (the
// signed PSBT, a backup), insert or eject a whole image. The same calls in
// the tab and over the local server; every change goes in as a person would
// make it: the card out, written, pushed back in.

// `note`: the catalog lists a slot the board does not model (capabilities.js):
// the panel says so and offers nothing. A board that answers it has no slot
// gets the same treatment, with its own words.
const props = defineProps({ backend: Object, note: { type: String, default: "" } });
const emit = defineEmits(["log"]);

const status = ref(null);
const slot = ref(0);
const error = ref("");
const busy = ref(false);

async function guard(fn) {
  error.value = "";
  busy.value = true;
  try {
    return await fn();
  } catch (e) {
    error.value = e.message;
  } finally {
    busy.value = false;
  }
}

const call = (name, args = {}, bytes) => props.backend.card(name, { slot: slot.value, ...args }, bytes);
const refresh = () => guard(async () => (status.value = await call("cardStatus")));
onMounted(() => !props.note && refresh());
const none = computed(() => props.note || (status.value && status.value.slots === 0 ? "this board models no card slot" : ""));

const card = () => status.value?.cards?.[slot.value] ?? null;

const blank = () => guard(async () => {
  status.value = await call("cardBlank");
  emit("log", "card: a blank 32 MiB card is in");
});
const eject = () => guard(async () => {
  status.value = await call("cardEject");
  emit("log", "card: out");
});
async function pick(ev, what) {
  const f = ev.target.files?.[0];
  ev.target.value = "";
  if (!f) return;
  const bytes = new Uint8Array(await f.arrayBuffer());
  await guard(async () => {
    if (what === "image") {
      status.value = await call("cardInsert", {}, bytes);
      emit("log", `card: ${f.name} is in`);
    } else {
      status.value = await call("cardPut", { name: f.name }, bytes);
      emit("log", `card: ${f.name} (${bytes.length.toLocaleString()} bytes) is on the card, and it is in`);
    }
  });
}
const get = (name) => guard(async () => {
  const r = await call("cardGet", { name });
  download(r.name, r.bytes);
  emit("log", `card: ${r.name} (${r.bytes.length.toLocaleString()} bytes) taken off`);
});
const remove = (name) => guard(async () => (status.value = await call("cardRemove", { name })));
const image = () => guard(async () => {
  const r = await call("cardImage");
  download(r.name, r.bytes);
});
</script>

<template>
  <section v-if="none" class="host card">
    <header class="head"><h2>microsd card</h2></header>
    <p class="note">{{ none }}</p>
  </section>
  <section v-else class="host card">
    <header class="head">
      <h2>microsd card</h2>
      <select v-if="status && status.slots > 1" v-model.number="slot" class="net">
        <option v-for="i in status.slots" :key="i" :value="i - 1">slot {{ i - 1 }}</option>
      </select>
      <span class="state" :class="{ on: card()?.inserted }">{{ card()?.inserted ? "card in" : "slot empty" }}</span>
      <span class="grow"></span>
      <button class="mini refresh" :disabled="busy" title="read the card again (after the device wrote to it)" @click="refresh">refresh</button>
    </header>
    <p v-if="error" class="err mono">{{ error }}</p>
    <div class="quick">
      <label class="act file put" :class="{ dis: busy }" title="put a file in the card's root directory (a blank card first if the slot is empty)">put file…<input type="file" @change="pick($event, 'file')" /></label>
      <button class="act blank" :disabled="busy" @click="blank">blank card</button>
      <label class="act file" title="a whole card image (as dd reads one)">insert image…<input type="file" @change="pick($event, 'image')" /></label>
      <button class="act" :disabled="busy || !card()?.inserted" @click="eject">eject</button>
      <button class="act" :disabled="busy || !card()?.inserted" @click="image">download image</button>
    </div>
    <p v-if="card()?.error" class="err mono">{{ card().error }}</p>
    <ul v-if="card()?.files" class="files">
      <li v-if="!card().files.length" class="dim">no files</li>
      <li v-for="f in card().files" :key="f.name" :data-name="f.name">
        <span class="mono n">{{ f.name }}{{ f.dir ? "/" : "" }}</span>
        <span class="dim mono">{{ f.dir ? "" : f.len.toLocaleString() + " B" }}</span>
        <span class="grow"></span>
        <button v-if="!f.dir" class="mini get" :disabled="busy" @click="get(f.name)">download</button>
        <button v-if="!f.dir" class="mini del" :disabled="busy" @click="remove(f.name)">remove</button>
      </li>
    </ul>
  </section>
</template>

<style scoped src="./host-panel.css"></style>
<style scoped>
.files { list-style: none; margin: 8px 0 0; padding: 0; border: 1px solid var(--line); border-radius: 6px; font-size: 12px; }
.files li { display: flex; gap: 10px; align-items: center; padding: 5px 10px; border-bottom: 1px solid #1a1e26; }
.files li:last-child { border-bottom: 0; }
</style>
