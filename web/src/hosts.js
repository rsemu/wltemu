// What the Jade, LNbits and Coldcard host panels share (src/drive/panel.rs):
// a session on the running wallet, driven through the backend's `jade`,
// `lnbits` or `ckcc` calls, and its history, pushed by a local server or
// polled in the tab. History entries are the Trezor panel's (`index, dir,
// atNs, name, auto, fields`), so WireLog shows them.

export class PanelHost {
  #b;
  #kind;
  #next = 0;
  #off = null;
  #poll = 0;

  /** `kind`: "jade", "lnbits" or "ckcc". */
  constructor(backend, kind, { onEntries, onState }) {
    this.#b = backend;
    this.#kind = kind;
    this.onEntries = onEntries;
    this.onState = onState;
    if (backend.kind === "server") {
      this.#off = backend.on(kind, (m) => {
        this.onState(m);
        this.#take(m);
      });
    }
  }

  /** `name`: `Start`, `Send`, ... (the server's call is `<kind><name>`). */
  call(name, args = {}) {
    return this.#b[this.#kind](`${this.#kind}${name}`, args);
  }

  /** A session (ckcc: a new one), and its history from the start. */
  async start(args = {}) {
    const h = await this.call("Start", args);
    this.onState(h);
    await this.reload();
  }

  async stop() {
    this.#stopPolling();
    this.onState(await this.call("Stop"));
  }

  /** A call that queues something (`Send`, `Pair`, `Psbt`); its answer. */
  async act(name, args = {}) {
    const r = await this.call(name, args);
    if (this.#b.kind !== "server") await this.refresh();
    return r;
  }

  /** Everything from the start. */
  async reload() {
    this.#next = 0;
    const h = await this.call("History", { from: 0 });
    this.onState(h);
    this.onEntries(h.entries ?? [], true);
    this.#next = h.next ?? 0;
    if (h.session) this.#startPolling();
    return h;
  }

  async refresh() {
    try {
      const h = await this.call("History", { from: this.#next });
      this.onState(h);
      if (!h.session) this.#stopPolling();
      else this.#take(h);
    } catch {
      this.#stopPolling();
    }
  }

  #take(h) {
    if (!h.entries?.length) return;
    const fresh = h.entries.filter((e) => e.index >= this.#next);
    this.#next = h.next;
    if (fresh.length) this.onEntries(fresh, false);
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

/** A field of a history entry (`a.b` into sub-messages). */
export function field(entry, path) {
  let fields = entry?.fields;
  let f = null;
  for (const n of path.split(".")) {
    f = fields?.find((x) => x.name === n);
    if (!f) return undefined;
    fields = f.value;
  }
  return f.value;
}

/** The last entry from the device that is not the session's own. */
export function lastIn(entries, pred = () => true) {
  for (let i = entries.length - 1; i >= 0; i--) {
    const e = entries[i];
    if (e.dir === "in" && !e.auto && pred(e)) return e;
  }
  return null;
}

export const hexBytes = (h) => new Uint8Array((h.match(/../g) ?? []).map((x) => parseInt(x, 16)));
export const toHex = (b) => [...b].map((x) => x.toString(16).padStart(2, "0")).join("");

export function toBase64(bytes) {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

export function fromBase64(text) {
  const s = atob(text.replace(/\s+/g, ""));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

/**
 * A PSBT file's bytes as Base64: binary (`psbt\xff`), or text that is
 * already Base64 or hex.
 */
export function psbtBase64(bytes) {
  if (bytes[0] === 0x70 && bytes[1] === 0x73 && bytes[2] === 0x62 && bytes[3] === 0x74 && bytes[4] === 0xff) return toBase64(bytes);
  const t = new TextDecoder().decode(bytes).trim();
  if (/^(70736274ff)[0-9a-f]*$/i.test(t)) return toBase64(hexBytes(t));
  return t.replace(/\s+/g, "");
}

/** Offer `bytes` as a download named `name`. */
export function download(name, bytes, type = "application/octet-stream") {
  const url = URL.createObjectURL(new Blob([bytes], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

/** A BIP-32 path's purpose (`m/84'/0'/0'/0/0` -> 84), or null. */
export function purpose(path) {
  const m = /^m\/(\d+)['hH]/.exec(path.trim());
  return m ? Number(m[1]) : null;
}

/** The account path of a path: its first three levels. */
export const accountOf = (path) => path.trim().split("/").slice(0, 4).join("/");

/** The paths the panels offer, with what they are. */
export const BTC_PATHS = [
  ["m/84'/0'/0'/0/0", "native segwit (BIP-84)"],
  ["m/49'/0'/0'/0/0", "nested segwit (BIP-49)"],
  ["m/44'/0'/0'/0/0", "legacy (BIP-44)"],
  ["m/86'/0'/0'/0/0", "taproot (BIP-86)"],
  ["m/84'/1'/0'/0/0", "testnet native segwit"],
];

export const ABANDON = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
