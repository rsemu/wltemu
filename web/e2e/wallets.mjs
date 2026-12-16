// Every wallet the catalog runs, from the page (web/README.md, "Web UI: what
// each wallet needs and where it is"):
//
//   panels  one test per family: each model opened on an image (synthetic
//           where e2e/fixtures.mjs has one, else a cached published one),
//           and the page offers what the wallet needs: every key of its
//           face, its lens (camera or QR scanner), its microSD card panel,
//           its host panel, the board's controls (replug, NFC, USB power,
//           the smartcard), and the note that says what cannot be done.
//           The expectations are written out here, not derived from the
//           page's own capabilities.js, so a catalog or wiring change that
//           drops a control fails.
//   smoke   per family with a cached image: open it, reach its first
//           screen, use one control (a key, a touch, the board's replug),
//           and see the screen answer. Long ones (minutes on the tab's
//           interpreter) want --slow.
//
// run.mjs passes its helpers in: `({ file, cached, skip, assert, fx, SLOW })`.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const CACHE = () => process.env.WLTEMU_FW_CACHE ?? join(homedir(), ".cache/wltemu/fw");

/** The newest cached file in `sub` whose name matches `re` (by version order), or null. */
function newest(sub, re) {
  const dir = join(CACHE(), "files", sub);
  if (!existsSync(dir)) return null;
  const v = (n) => (n.match(/\d+/g) ?? []).map(Number);
  const cmp = (a, b) => {
    const [x, y] = [v(a), v(b)];
    for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) - (y[i] ?? 0);
    return 0;
  };
  const hits = readdirSync(dir).filter((n) => re.test(n) && !n.endsWith(".sha256")).sort(cmp);
  return hits.length ? join(dir, hits[hits.length - 1]) : null;
}

const KEYPAD = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "x", "0", "ok"];
const PASSPORT_KEYS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "up", "down", "left", "right", "back", "select", "fn", "power"];
const TREZOR = "trezor";

// What each model must get. `img`: ["synthetic", name, bytes()] or
// ["cached", () => path] or ["version", ...] (KeepKey: a listed version, its
// boot code fetched). `keys`: data-key labels on the face; `both`: the two-
// button chord; `stick`: a joystick; `keyboard`; `touch`. `lens`: "camera",
// "scanner", "unmodelled" or null. `card`: true, false or a note's words.
// `hosts`: the host panels' classes. `board`: extra board controls.
// `note`: words the board panel's note must say.
function families(fx) {
  const syn = (name, bytes) => ["synthetic", name, bytes];
  const cache = (f) => ["cached", f];
  const krux = cache(() => newest("krux", /^krux-v.*\.zip$/));
  const k = (keys, touch = false) => ({ img: krux, keys, touch, lens: "camera", card: false, hosts: [], note: "TF slot is not modelled" });
  return {
    coldcard: {
      "coldcard-mk2": { img: syn("mk3-release.dfu", fx.mk3Release()), keys: KEYPAD, lens: null, card: true, hosts: ["ckcc"], note: "needs a Mk2 bootloader" },
      "coldcard-mk3": { img: syn("mk3-release.dfu", fx.mk3Release()), keys: KEYPAD, lens: null, card: true, hosts: ["ckcc"], note: "factory-fresh" },
      "coldcard-mk4": { img: syn("mk4-factory.dfu", fx.mk4Factory()), keys: KEYPAD, lens: null, card: true, hosts: ["ckcc"], board: ["nfc"] },
      "coldcard-mk5": { img: syn("mk4-factory.dfu", fx.mk4Factory()), keys: KEYPAD, lens: null, card: true, hosts: ["ckcc"], board: ["nfc"] },
      "coldcard-q1": { img: syn("mk4-factory.dfu", fx.mk4Factory()), keyboard: true, lens: "scanner", card: true, slots: 2, hosts: ["ckcc"], board: ["nfc", "usbpower"], note: "pull usb power" },
    },
    trezor: {
      "trezor-t1b1": { img: syn("synthetic-t1b1.bin", fx.trzf()), keys: ["left", "right"], both: true, lens: null, card: false, hosts: [TREZOR], note: "new wallet" },
      "trezor-t2t1": { img: cache(() => newest("trezor", /^trezor-t2t1-[\d.]+\.bin$/)), touch: true, lens: null, card: "SD protect", hosts: [TREZOR], note: "swipe" },
      "trezor-t2b1": { img: cache(() => newest("trezor", /^trezor-t2b1-[\d.]+\.bin$/)), keys: ["left", "right"], both: true, lens: null, card: false, hosts: [TREZOR] },
      "trezor-t3b1": { img: cache(() => newest("trezor", /^trezor-t3b1-[\d.]+\.bin$/)), keys: ["left", "right"], both: true, lens: null, card: false, hosts: [TREZOR] },
      "trezor-t3t1": { img: cache(() => newest("trezor", /^trezor-t3t1-[\d.]+\.bin$/)), touch: true, lens: null, card: "not modelled", hosts: [TREZOR] },
      "trezor-t3w1": { img: cache(() => newest("trezor", /^trezor-t3w1-[\d.]+\.bin$/)), touch: true, keys: ["power"], lens: null, card: false, hosts: [TREZOR], thp: true, note: "THP" },
    },
    onekey: {
      "onekey-classic": { img: syn("synthetic-t1b1.bin", fx.trzf()), keys: ["up", "down", "back", "ok"], lens: null, card: false, hosts: [TREZOR] },
      "onekey-classic1s": { img: cache(() => newest("onekey", /^classic1s\..*\.bin$/)), keys: ["up", "down", "back", "ok"], lens: null, card: false, hosts: [TREZOR] },
      "onekey-classic1s-pure": { img: cache(() => newest("onekey", /^classic1s\..*\.bin$/)), keys: ["up", "down", "back", "ok"], lens: null, card: false, hosts: [TREZOR] },
      "onekey-touch": { img: syn("synthetic-touch.bin", fx.oktf()), touch: true, lens: null, card: false, hosts: [TREZOR], factory: true, note: "onekey factory" },
      "onekey-pro": { img: cache(() => newest("onekey", /^pro\.[\d.]+-Stable-[^_]*\.signed\.bin$/)), touch: true, lens: "unmodelled", card: false, hosts: [TREZOR], factory: true },
    },
    passport: {
      "passport-founders": { img: syn("synthetic-passport.bin", fx.passport()), keys: PASSPORT_KEYS, lens: "camera", card: true, hosts: [], note: "Security Check" },
      "passport-batch2": { img: cache(() => newest("passport", /^v[\d.]+-passport\.bin$/)), keys: PASSPORT_KEYS, lens: "camera", card: true, hosts: [], note: "Security Check" },
    },
    krux: {
      "krux-m5stickv": k(["a", "b", "power"]),
      "krux-amigo": k(["a", "b", "c"], true),
      "krux-dock": k(["a", "cw", "ccw"]),
      "krux-cube": k(["a", "b", "c"]),
      "krux-yahboom": k(["b", "c"], true),
      "krux-wonder-mv": k(["a", "b"], true),
      "krux-wonder-k": k(["a", "b"], true),
      "krux-tzt": k(["a", "b", "c", "x"], true),
      "krux-embed-fire": k(["b"], true),
    },
    seedsigner: {
      seedsigner: { img: cache(() => newest("seedsigner", /^seedsigner_os\.[\d.]+\.pi0\.img$/)), keys: ["key1", "key2", "key3"], stick: true, lens: "camera", card: "SeedSigner OS", hosts: [], note: "rsemu#285" },
    },
    bitbox: {
      bitbox02: { img: syn("synthetic-bitbox02.bin", fx.bitbox02()), touch: true, lens: null, card: true, hosts: ["bitbox"], note: "two-finger" },
      "bitbox02-optiga": { img: syn("synthetic-bitbox02.bin", fx.bitbox02()), touch: true, lens: null, card: true, hosts: ["bitbox"] },
      "bitbox02-nova": { img: syn("synthetic-bitbox02.bin", fx.bitbox02()), touch: true, lens: null, card: "not modelled", hosts: ["bitbox"] },
    },
    specter: {
      "specter-diy": { img: syn("synthetic-specter.bin", fx.specter()), touch: true, lens: "scanner", card: true, hosts: [], note: "replug" },
      "specter-shield": { img: syn("synthetic-specter.bin", fx.specter()), touch: true, lens: "scanner", card: true, hosts: [], board: ["smartcard"] },
      "specter-shield-lite": { img: syn("synthetic-specter.bin", fx.specter()), touch: true, lens: "scanner", card: true, hosts: [], board: ["smartcard"] },
    },
    keepkey: {
      "keepkey-k1-14": { img: ["version", "7.14.2"], keys: ["confirm"], lens: null, card: false, hosts: ["keepkey", TREZOR], note: "hold button" },
    },
    jade: {
      "jade-v1": { img: syn("synthetic-jade-v1.bin", fx.jadeApp(0, "JADE")), keys: ["wheel-left", "wheel-right", "wheel", "front"], lens: "camera", card: false, hosts: ["jade"], note: "Temporary Signer" },
      "jade-v1-1": { img: syn("synthetic-jade.bin", fx.jadeApp()), keys: ["left", "right", "wheel", "front"], lens: "camera", card: false, hosts: ["jade"], note: "PIN server" },
      "jade-plus": { img: syn("synthetic-jade-plus.bin", fx.jadeApp(9, "JADE_V2")), keys: ["left", "right", "front"], lens: "camera", card: false, hosts: ["jade"] },
      "jade-core": { img: cache(() => newest("jadedev/jade2.0cdev", /noradio.*_fw\.bin$/)), keys: ["left", "right", "front"], lens: null, card: false, hosts: ["jade"] },
    },
    lnbits: {
      "lnbits-tdisplay": { img: syn("synthetic-bowser.zip", fx.lnbitsRelease()), keys: ["accept", "cancel"], lens: null, card: false, hosts: ["lnbits"], note: "pair within 10 s" },
    },
    cardware: {
      cardware: { img: syn("synthetic-cardware.bin", fx.cardware()), keys: ["back", "ok", "up", "down"], lens: "camera", card: false, hosts: [], note: "rsemu#313" },
    },
  };
}

const HOSTS = ["trezor", "bitbox", "keepkey", "jade", "lnbits", "ckcc"];

/** The KeepKey's listed version answered from the cache in the tab (as run.mjs's KeepKey test does). */
async function keepkeyRoutes(t, version) {
  const fw = join(CACHE(), "files", "keepkey", `keepkey-${version}.bin`);
  const boot = ["keepkey-bootstrap-bl2.1.4.bin", "keepkey-bootloader-2.1.4.bin", "keepkey-variant-keepkey.bin"].map((f) => join(CACHE(), "files", "keepkey", f));
  const list = join(CACHE(), "lists", "github-keepkey-keepkey-firmware.json");
  if (![fw, list, ...boot].every(existsSync)) return false;
  if (t.mode === "wasm") {
    await t.p.route(["https://api.github.com/repos/keepkey/keepkey-firmware/*", "https://gh-release.tibane.net/keepkey/*", "https://raw.githubusercontent.com/keepkey/keepkey-diy/*"], (url) => {
      if (url.includes("api.github.com")) return { body: readFileSync(list), type: "application/json" };
      if (url.includes(`/v${version}/`)) return { body: readFileSync(fw) };
      const f = url.endsWith("/bootstrap.bin") ? boot[0] : url.endsWith("/bootloader.bin") ? boot[1] : url.endsWith("/variant.keepkey.bin") ? boot[2] : null;
      return f ? { body: readFileSync(f) } : { status: 404, body: Buffer.alloc(0) };
    });
  }
  return true;
}

/** Open `id` on its image; resolves false when the image is not cached. */
async function boot(t, h, id, img) {
  if (img[0] === "version") {
    if (!(await keepkeyRoutes(t, img[1]))) return false;
    await t.open(`?model=${id}&version=${img[1]}`);
    await t.until(`__t.log().some((l) => /: running /.test(l))`, `${id} to boot`, 180_000);
    return true;
  }
  const path = img[0] === "synthetic" ? h.file(img[1], img[2]) : img[1]();
  if (!path) return false;
  await t.open(`?model=${id}`);
  await t.firmware(path);
  await t.until(`__t.log().some((l) => /: running /.test(l)) || document.querySelectorAll(".console .line.error").length > 0`, `${id} to boot`, 180_000);
  const err = await t.eval(`[...document.querySelectorAll(".console .line.error")].map((l) => l.textContent).join(" | ")`);
  h.assert(!err, `${id}: ${err}`);
  return true;
}

/** Check the page offers what `e` says for `id`. */
async function check(t, h, id, e) {
  const q = (js) => t.eval(js);
  const where = (what) => `${id}: ${what}`;
  // The face: every key, by its label.
  for (const k of e.keys ?? []) h.assert(await q(`!!document.querySelector('.device [data-key="${k}"]')`), where(`the face's "${k}" key`));
  if (e.keys) {
    const n = await q(`document.querySelectorAll(".device [data-key]").length`);
    const want = e.keys.length + (e.stick ? 5 : 0);
    h.assert(n === want, where(`${want} keys on the face, not ${n}`));
  }
  h.assert((await q(`!!__t.byText(".device .key", "both")`)) === !!e.both, where(e.both ? "the both-buttons chord" : "no both-buttons chord"));
  if (e.stick) for (const k of ["up", "down", "left", "right", "press"]) h.assert(await q(`!!document.querySelector('.device .stick [data-key="${k}"]')`), where(`the joystick's ${k}`));
  if (e.keyboard) h.assert(await q(`document.querySelectorAll(".device .keyboard .key").length > 40`), where("the keyboard"));
  h.assert((await q(`!!document.querySelector(".device .hint")?.textContent.includes("touch panel")`)) === !!e.touch, where(e.touch ? "the touch panel" : "no touch panel"));
  // The lens.
  const lens = await q(`document.querySelector(".lens .unmodelled") ? "unmodelled" : document.querySelector(".lens")?.dataset.kind ?? null`);
  h.assert(lens === e.lens, where(`lens ${e.lens}, not ${lens}`));
  // The card panel: the slot's controls, or a note saying why there are none.
  const card = await q(`document.querySelector(".host.card .note")?.textContent ?? (document.querySelector(".host.card .quick") ? true : false)`);
  if (typeof e.card === "string") h.assert(typeof card === "string" && card.includes(e.card), where(`the card panel's note "${e.card}", not ${card}`));
  else h.assert(card === e.card, where(`card panel ${e.card}, not ${card}`));
  if (e.slots) await t.until(`document.querySelectorAll(".host.card select.net option").length === ${e.slots}`, where(`${e.slots} card slots`));
  // The host panels, and no other.
  for (const c of HOSTS) {
    const on = await q(`!!document.querySelector(".stage .${c}")`);
    h.assert(on === e.hosts.includes(c), where(`${c} panel ${e.hosts.includes(c) ? "missing" : "where none belongs"}`));
  }
  if (e.thp !== undefined || e.hosts.includes("trezor")) {
    const thp = await q(`!!document.querySelector(".trezor input.thp")?.checked`);
    h.assert(thp === !!e.thp, where(`THP ${e.thp ? "on" : "off"} by default`));
  }
  h.assert((await q(`!!document.querySelector(".trezor button.factory")`)) === !!e.factory, where(e.factory ? "the onekey factory button" : "no onekey factory button"));
  // The board panel.
  h.assert(await q(`!!document.querySelector(".board button.replug")`), where("replug"));
  for (const b of ["nfc", "usbpower", "smartcard"]) {
    const on = await q(`!!document.querySelector(".board button.${b}")`);
    h.assert(on === (e.board ?? []).includes(b), where(`board control ${b} ${on ? "where none belongs" : "missing"}`));
  }
  // Replug: done, or refused by a board that does not model it, and then
  // greyed out saying why.
  const before = await q(`__t.log().length`);
  await t.click(".board button.replug");
  await t.until(`__t.log().length > ${before} && (__t.logHas("board: unplugged and plugged in again") || __t.logHas("replug: not implemented"))`, where("replug done or refused"));
  if (await q(`__t.logHas("replug: not implemented")`)) await t.until(`document.querySelector(".board button.replug").disabled`, where("replug greyed out"));
  // The smartcard: in from power-on, pulled out, pushed back in.
  if ((e.board ?? []).includes("smartcard")) {
    const st = `document.querySelector(".board .state")?.textContent`;
    await t.until(`${st} === "smartcard in"`, where("the smartcard in"));
    await t.click(".board button.smartcard");
    await t.until(`${st} === "no smartcard"`, where("the smartcard out"));
    await t.click(".board button.smartcard");
    await t.until(`${st} === "smartcard in"`, where("the smartcard back in"));
  }
  if (e.note) h.assert(await q(`__t.all(".board .note").some((n) => n.textContent.includes(${JSON.stringify(e.note)}))`), where(`a note saying "${e.note}"`));
}

export function panelTests(h) {
  const tests = [];
  for (const [family, models] of Object.entries(families(h.fx))) {
    tests.push([
      `wallets: ${family}: the right panels and controls (${Object.keys(models).join(", ")})`,
      async (t) => {
        const missing = [];
        for (const [id, e] of Object.entries(models)) {
          if (!(await boot(t, h, id, e.img))) {
            missing.push(id);
            continue;
          }
          await check(t, h, id, e);
        }
        if (missing.length === Object.keys(models).length) h.skip(`no image for ${missing.join(", ")} (cached published images: \`wltemu fw fetch\`)`);
        if (missing.length) console.log(`          (no cached image: ${missing.join(", ")} not checked)`);
        await t.noErrors();
      },
    ]);
  }
  return tests;
}

// -- smoke: a real image to its first screen, and one control -----------------

// The screen's hash, or null while it is one colour (not drawn yet).
const SCREEN = `(() => { const c = document.querySelector(".device canvas"); const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let h = 0, lit = false; for (let i = 0; i < d.length; i += 4) { h = (h * 31 + d[i] + d[i + 1] * 7 + d[i + 2] * 13) | 0; if (!lit && (d[i] !== d[0] || d[i + 1] !== d[1] || d[i + 2] !== d[2])) lit = true; } return lit ? h : null; })()`;

// How fast virtual time goes against the wall clock (the page's ×speed):
// waits and holds below are in the device's time, as a scenario's are.
const SPEED = `Math.max(0.02, parseFloat(document.querySelector(".stage-head .speed")?.textContent.slice(1)) || 0.02)`;
const wall = async (t, virtualMs) => virtualMs / (await t.eval(SPEED));

/** Let `virtualMs` of the device's time pass (a boot logo shown for long). */
async function elapse(t, virtualMs, ms) {
  const t0 = Date.now();
  let done = 0;
  let last = Date.now();
  while (done < virtualMs) {
    await new Promise((r) => setTimeout(r, 250));
    const now = Date.now();
    done += (now - last) * (await t.eval(SPEED));
    last = now;
    if (now - t0 > ms) throw new Error(`timed out (${ms / 1000} s) waiting for ${virtualMs / 1000} s of the device's time`);
  }
}

/**
 * Wait until the screen is drawn and shows nothing new for `quiet` ms of
 * the device's time: the hashes it went through meanwhile (one for a still
 * screen, a few for an animated one, the BitBox02's "Tap this side").
 */
async function settled(t, what, ms, quiet = 3000) {
  const t0 = Date.now();
  let seen = new Set();
  let since = Date.now();
  for (;;) {
    const s = await t.eval(SCREEN);
    const quietWall = await wall(t, quiet);
    if (s === null) {
      seen = new Set();
      since = Date.now();
    } else if (!seen.has(s)) {
      seen.add(s);
      since = Date.now();
    } else if (Date.now() - since >= quietWall) return [...seen];
    // An animation that never repeats is no screen to wait on: start again.
    if (seen.size > 64) seen = new Set();
    if (Date.now() - t0 > ms) throw new Error(`timed out (${ms / 1000} s) waiting for ${what}`);
    await new Promise((r) => setTimeout(r, 100));
  }
}

// A key held `hold` ms of the device's time.
// (At least 300 ms of the wall clock: the page's speed is an average, and
// the device may run slower than it while the key is down.)
const press = async (t, key, hold = 150) => {
  hold = Math.max(300, Math.round(await wall(t, hold)));
  return t.eval(`(() => { const b = document.querySelector('.device [data-key="${key}"]'); if (!b) throw new Error("no key ${key}"); b.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })); setTimeout(() => b.dispatchEvent(new PointerEvent("pointerup", { bubbles: true })), ${hold}); return true; })()`);
};

/** A finger at display pixel (x, y), held `hold` ms of the device's time; with `to`, dragged there first. */
const touch = async (t, x, y, hold = 150, to = null) => {
  hold = Math.round(await wall(t, hold));
  return t.eval(`(() => {
    const c = document.querySelector(".device canvas");
    const r = c.getBoundingClientRect();
    const at = (x, y) => ({ bubbles: true, clientX: r.left + (x + 0.5) * r.width / c.width, clientY: r.top + (y + 0.5) * r.height / c.height });
    c.dispatchEvent(new PointerEvent("pointerdown", at(${x}, ${y})));
    const to = ${JSON.stringify(to)};
    if (to) for (let k = 1; k <= 8; k++) setTimeout(() => c.dispatchEvent(new PointerEvent("pointermove", at(${x} + (to[0] - ${x}) * k / 8, ${y} + (to[1] - ${y}) * k / 8))), k * ${hold} / 10);
    setTimeout(() => c.dispatchEvent(new PointerEvent("pointerup", at(...(to ?? [${x}, ${y}])))), ${hold});
    return true;
  })()`);
};

/**
 * Do `act` until the screen settles on another one: none of the hashes it
 * then goes through is one of `from`'s (a firmware may drop a press while
 * busy, as on the device; an animated screen keeps changing by itself, so
 * a change alone says nothing). At most `tries` times.
 */
async function answers(t, from, act, what, ms = 160_000, tries = 4) {
  for (let i = 0; i < tries; i++) {
    await act();
    const now = await settled(t, what, ms / tries, 1500);
    if (!now.some((h) => from.includes(h))) return;
  }
  throw new Error(`${what}: the screen did not move on`);
}

export function smokeTests(h) {
  const { cached, skip, SLOW } = h;
  // [name, model, image, {slowTab, slow, first, act}] — `first`: how long to
  // wait for the first screen; `act`: the control used, and what it is.
  const S = [
    ["Coldcard Mk3 4.2.0: the factory screen, ok", "coldcard-mk3", () => cached("coinkite", "2026-07-31T1248-v4.2.0-coldcard.dfu"), { first: 180_000, act: (t) => press(t, "ok"), what: "the next test screen" }],
    ["Trezor Safe 7 2.13.1 (a listed version, on the bootloader it carries): the home screen, a touch", "trezor-t3w1", () => cached("trezor", "trezor-t3w1-2.13.1.bin"), { slowTab: true, trezor: "2.13.1", boot: 4_000, first: 300_000, act: (t) => touch(t, 190, 475, 100), what: "the menu" }],
    ["OneKey Classic 1S: the language screen, ok", "onekey-classic1s", () => newest("onekey", /^classic1s\..*\.bin$/), { slowTab: true, boot: 15_000, first: 300_000, act: (t) => press(t, "ok"), what: "the next screen" }],
    ["Passport (Founder's Edition) 2.4.0: Welcome, select", "passport-founders", () => cached("passport", "v2.4.0-founders-passport.bin"), { first: 120_000, act: (t) => press(t, "select"), what: "the next screen" }],
    ["Krux on the M5StickV: the disclaimer, a", "krux-m5stickv", () => newest("krux", /^krux-v.*\.zip$/), { slow: true, first: 600_000, act: (t) => press(t, "a"), what: "the next screen" }],
    ["SeedSigner 0.8.8: Home, right", "seedsigner", () => newest("seedsigner", /^seedsigner_os\.0\.8\.8\.pi0\.img$/), { slow: true, first: 900_000, act: (t) => press(t, "right"), what: "another tile" }],
    ["BitBox02 9.29.0: the orientation screen, a tap on the lower slider", "bitbox02", () => cached("bitbox02", "firmware-bitbox02-btconly.v9.29.0.signed.bin"), { first: 120_000, act: (t) => touch(t, 64, 60), what: "the next screen" }],
    ["Specter DIY 1.10.5: read protection, replug from the board panel", "specter-diy", () => cached("specter", "initial_firmware_v1.10.5.bin"), { slowTab: true, first: 60_000, act: (t) => t.click(".board button.replug"), what: "the firmware past its bootloader", ms: 300_000 }],
    ["Jade v1.1 (development) 1.0.42: the first screen, right", "jade-v1-1", () => cached("jadedev/jade1.1dev", "1.0.42_noradio_1036288_fw.bin"), { slowTab: true, first: 180_000, act: (t) => press(t, "right"), what: "the next menu entry" }],
    ["Bowser 0.8.3 on the T-Display: the hash screen, accept", "lnbits-tdisplay", () => cached("lnbits", "Bowser-Wallet-v0.8.3-lilygo_tdisplay.zip"), { slowTab: true, first: 120_000, act: (t) => press(t, "accept"), what: "the pairing screen" }],
    ["Cardware 1.0.0 ($WLTEMU_CARDWARE_BIN): the entropy choice, down", "cardware", () => (process.env.WLTEMU_CARDWARE_BIN && existsSync(process.env.WLTEMU_CARDWARE_BIN) ? process.env.WLTEMU_CARDWARE_BIN : cached("cardware", "cardware-v1.0.0.bin")), { slowTab: true, first: 180_000, act: (t) => press(t, "down"), what: "the selection to move" }],
  ];
  return S.map(([name, id, image, o]) => [
    `smoke: ${name} (cached image${o.slow ? "; --slow" : o.slowTab ? "; the tab with --slow" : ""})`,
    async (t) => {
      const img = image();
      if (!img) skip(`no cached image for ${id}`);
      if (o.slow && !SLOW) skip("minutes on either backend; run with --slow");
      if (o.slowTab && t.mode === "wasm" && !SLOW) skip("minutes on the tab's interpreter; run with --slow");
      if (o.trezor) {
        // A listed Trezor release: it boots on the bootloader it names
        // (`bootloader auto`); in the tab Trezor's data tree is answered
        // from the cache, over the server its cache serves it.
        const slug = id.replace(/^trezor-/, "");
        const manifest = join(CACHE(), "lists", `trezor-${slug}.json`);
        if (!existsSync(manifest)) skip(`no cached Trezor list for ${slug}`);
        const files = join(CACHE(), "files", "trezor");
        if (t.mode === "wasm") {
          await t.p.route(["https://raw.githubusercontent.com/trezor/data/*", "https://media.githubusercontent.com/media/trezor/data/*", "https://data.trezor.io/*"], (url) => {
            if (url.endsWith(`/firmware/${slug}/releases.json`)) return { body: readFileSync(manifest), type: "application/json" };
            const f = join(files, url.split("/").pop());
            return existsSync(f) ? { body: readFileSync(f) } : { status: 404, body: Buffer.alloc(0) };
          });
        }
        await t.open(`?model=${id}&version=${o.trezor}`);
      } else {
        await t.open(`?model=${id}`);
        await t.firmware(img);
      }
      await t.until(`__t.log().some((l) => /: running /.test(l))`, "it to boot", 180_000);
      if (o.boot) await elapse(t, o.boot, o.first);
      const first = await settled(t, "the first screen", o.first, o.quiet);
      await answers(t, first, () => o.act(t), o.what, o.ms ?? 160_000);
      await t.noErrors();
    },
  ]);
}
