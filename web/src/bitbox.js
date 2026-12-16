// The BitBox02's host protocol, from the page's side: a *host*, the session
// on the running wallet (src/drive/bitbox/live.rs), over either backend,
// as trezor.js is for the Trezor wire protocol.
//
//   server  `bitbox*` calls, new history and state pushed as {push: "bitbox"}
//   wasm    `wltemu_bitbox`, history polled (the tab runs the emulator, so a
//           poll after a run slice sees everything)
//
// docs/automation.md, "The BitBox02 host panel", is the protocol.

/** One line for a history entry: what the result says, or "". */
export function bitboxGist(e) {
  const f = (n) => e.fields.find((x) => x.name === n)?.value;
  const sub = (n, m) => f(n)?.find?.((x) => x.name === m)?.value;
  switch (e.name) {
    case "info":
      return e.dir === "in" ? [f("version"), ["BitBox02", "BitBox02", "Nova"][f("platform")] ?? `platform ${f("platform")}`, f("initialized") ? "initialized" : "not initialized", f("unlocked") ? "unlocked" : "locked"].join(" · ") : "";
    case "paired":
      return `${f("code")} · ${f("confirmed") ? (f("known") ? "known host" : "confirmed on the device") : "NOT confirmed"}`;
    case "device_info":
      return [f("name"), f("version"), f("initialized") ? "initialized" : "not initialized", f("securechip_model")].filter(Boolean).join(" · ");
    case "pub":
      return f("pub") ?? "";
    case "fingerprint":
      return f("fingerprint") ?? "";
    case "signed":
      return f("tx") ?? "";
    case "btc":
      return sub("sign_message", "signature") ?? "";
    case "error":
      return [f("code"), f("message")].filter((x) => x !== undefined).join(" · ");
    case "failed":
      return f("why") ?? "";
    case "u2f_init":
      return e.dir === "in" ? `channel ${f("cid")} · v${f("major")}.${f("minor")}.${f("build")}` : "";
    case "u2f_register":
      return e.dir === "in" ? `key handle ${String(f("key_handle")).slice(0, 16)}… · attestation ${f("attestation")}` : f("app_id") ?? "";
    case "u2f_authenticate":
      return e.dir === "in" ? `counter ${f("counter")} · signature ${f("signature")}${f("user_present") ? " · user present" : ""}` : f("app_id") ?? "";
    case "request": {
      const r = e.fields[0];
      return r ? r.name : "";
    }
    default:
      return "";
  }
}

/**
 * A BitBox02 host session on the backend's running wallet. `onEntries(list,
 * reset)` gets new history entries as they come; `onState({session, paired,
 * code, busy, fingers, card})` the session's state.
 */
export class BitboxHost {
  #b;
  #next = 0;
  #off = null;
  #poll = 0;

  constructor(backend, { onEntries, onState }) {
    this.#b = backend;
    this.onEntries = onEntries;
    this.onState = onState;
    if (backend.kind === "server") {
      this.#off = backend.on("bitbox", (m) => {
        this.onState(m);
        this.#take(m);
      });
    }
  }

  async schema() {
    return this.#b.bitbox("bitboxSchema");
  }

  /** Attach the session (and the slider taps) to the wallet. */
  async start() {
    const h = await this.#b.bitbox("bitboxStart");
    this.#next = 0;
    this.onState(h);
    this.#take(h, true);
    this.#startPolling();
  }

  async stop() {
    this.#stopPolling();
    this.onState(await this.#b.bitbox("bitboxStop"));
  }

  /** Any call of src/drive/bitbox/live.rs by its short name (`pair`, `request`, `type`, ...). */
  async call(name, args = {}) {
    const r = await this.#b.bitbox(`bitbox${name.charAt(0).toUpperCase()}${name.slice(1)}`, args);
    if (this.#b.kind !== "server") await this.refresh();
    return r;
  }

  /** Everything from the start (to resync). */
  async reload() {
    this.#next = 0;
    const h = await this.#b.bitbox("bitboxHistory", { from: 0 });
    this.onState(h);
    if (h.session) {
      this.#take(h, true);
      this.#startPolling();
    }
    return h;
  }

  async refresh() {
    try {
      const h = await this.#b.bitbox("bitboxHistory", { from: this.#next });
      this.onState(h);
      if (!h.session) this.#stopPolling();
      else this.#take(h);
    } catch {
      this.#stopPolling();
    }
  }

  #take(h, reset = false) {
    if (!h.entries) return;
    const fresh = h.entries.filter((e) => e.index >= this.#next);
    if (h.next !== undefined) this.#next = Math.max(this.#next, h.next);
    if (fresh.length || reset) this.onEntries(fresh, reset);
  }

  // The tab has no pushes: read the history ten times a second.
  #startPolling() {
    if (this.#b.kind !== "server" && !this.#poll) this.#poll = setInterval(() => this.refresh(), 100);
  }

  #stopPolling() {
    clearInterval(this.#poll);
    this.#poll = 0;
  }

  dispose() {
    this.#stopPolling();
    this.#off?.();
  }
}
