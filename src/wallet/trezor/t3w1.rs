//! The Trezor Safe 7 (T3W1): rsemu's STM32U5G9 with TrustZone enabled
//! (`stm32u5g9-tz`), with the board wiring in `machines/trezor-t3w1.board`.
//!
//! Learned black-box from the published images (bootloader 2.1.16, firmware
//! 2.11.1 and 2.13.1, read as data and run here; docs/wallets/trezor.md,
//! *Safe 7*). The Trezor source is GPL-3.0 and is not read (CLAUDE.md).
//!
//! # Flash layout (4 MiB, at the Secure alias)
//!
//! * `0x0C000000`: the secret area, left erased as on the other U5 boards.
//! * `0x0C004000`: our boardloader stand-in ([`direct`]); the core resets
//!   there (SECBOOTADD0). The board-capabilities block at `0x0C00BF00`, the
//!   address bootloader 2.1.16 and firmware 2.11.1 hold as a literal (nine
//!   and eleven times) [?]; the U585 boards keep it just before their
//!   bootloader.
//! * `0x0C01E000`: the bootloader, a `TRZQ` image: header `0x4000` bytes
//!   (its length at +0x1C), vectors after it. 187 pointers of 2.1.16 land
//!   on string starts with that base, at most 4 with any other 8 KiB page.
//! * `0x0C05E000`: the firmware (`TRZV` + `TRZF` + a `TSEC` secure monitor
//!   with its vectors at +0xC00); 211 pointers (Secure alias) and 10 357
//!   (Non-secure alias, `0x0805E000`) of 2.11.1 land on string starts with
//!   that base.
//!
//! # How far it gets
//!
//! With rsemu's nPM1300 on I2C1 (rsemu#239) bootloader 2.1.16 passes its
//! power check and hands over to the firmware after about 1 s, and direct
//! boot enters the firmware's secure monitor (its vectors past the `TSEC`
//! header). The monitor opens the OPTIGA (I2C4) and the TROPIC01 (SPI2,
//! chip select PI0), then starts the Non-secure firmware, which talks to
//! the PMIC, the STWLC32 wireless-power receiver at 0x61 on I2C2, the
//! DRV2624 haptic driver at 0x5A on I2C3 and the touch controller at 0x38
//! on I2C5, sets up the LTDC and its ST7701S DSI panel, and then talks to
//! its BLE co-processor: the nRF52832 application the firmware carries,
//! on the same board (rsemu's `nrf52832-chip`, [`nrf_template`],
//! [`super::ble`]), over SPI1 (the slave of its SPIM0), USART3 and five
//! GPIOs. With the unit's pairing secrets provisioned on both chips and on
//! its TROPIC01 ([`pairing_secret`], [`tropic_object`]), the BLE
//! authentication passes, the TROPIC01 session opens, and every release
//! reaches its home screen on the bootloader it names (2.1.14, 2.1.15 and
//! 2.1.17 taken from the copy a release carries, [`carried_bootloader`]);
//! its menu opens by touch, and it enumerates on USB (OTG_HS, rsemu#270),
//! where it speaks only THP (the host side: [`crate::drive::trezor::thp`]). The earlier loops
//! are gone: the ~150 ms restart loop was the monitor giving up on the OPTIGA (not on I2C4 then), and the ~280 ms one
//! after it a `NOCP` fault, the Non-secure FPU left off (see [`HANDOFF`]).
//!
//! Bring-up knobs (native builds): `WLTEMU_T3W1_BOARD=<file>` reads the
//! board file from there instead of the built-in one, so wiring can be
//! tried without a rebuild; `WLTEMU_I2C=<bus>[:<hex>]` prints the addresses
//! offered on a bus (and answers one, printing what it is told);
//! `WLTEMU_UART=usart3` prints what the firmware sends the BLE part's
//! bootloader; `WLTEMU_SPI=ble-spi` the frames the BLE part answers on
//! SPI1; `WLTEMU_BLE=1` the BLE core's registers and pins,
//! `WLTEMU_BLE_PEEK=<hex>,...` words of its map.
//!
//! # What is not modelled
//!
//! The boardloader (not published: the stand-in leaves only what is listed
//! in [`HANDOFF`]), the touch controller's own part (a FocalTech-class
//! stand-in, its INT on PC3 [?]), the interrupt lines of the haptic driver
//! and the STWLC32 (not identified), a Qi pad, the BLE co-processor's
//! bootloader (a stand-in for its hand-over, [`super::ble`]) and radio's
//! air, NFC: see docs/wallets/trezor.md, *Safe 7*.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use super::board::{Board, Spec};
use super::boot;
use super::direct;
use crate::catalog::Model;
use crate::firmware::trezor::TrezorImage;
use crate::wallet::{EntropyCount, Frame, InputEvent, Wallet};
use crate::{Error, Result};
use purecrypto::cipher::{Aes256, BlockCipher};
use purecrypto::ec::X25519PrivateKey;
use purecrypto::hash::{Digest, HmacSha256, Sha256};

/// The MCU: rsemu's STM32U5G9 with TZEN = 1 (rsemu#229).
const MCU: &str = "stm32u5g9-tz";
/// The TRNGs' device paths, in the catalog's order (the MCU's RNG, the
/// OPTIGA, the TROPIC01, the BLE part's).
const ENTROPY: &[&str] = &["rng", "optiga", "tropic01", "ble.rng"];
/// The wiring.
const FRAGMENT: &str = include_str!("../../../machines/trezor-t3w1.board");
/// The model tag in every header.
const TAG: &[u8; 4] = b"T3W1";

/// The flash array, at its Secure alias: 4 MiB.
const FLASH_BASE: u32 = 0x0c00_0000;
const FLASH_SIZE: usize = 4 << 20;
/// Where a firmware image's vendor header goes.
pub const FIRMWARE_BASE: u32 = 0x0c05_e000;
/// Where a bootloader image's `TRZQ` header goes.
pub const BOOTLOADER_BASE: u32 = 0x0c01_e000;
/// The bootloader's room: up to the firmware.
const BOOTLOADER_MAX: usize = (FIRMWARE_BASE - BOOTLOADER_BASE) as usize;
/// Where our boardloader stand-in goes, past the two-sector secret area.
const STUB_BASE: u32 = FLASH_BASE + 0x4000;
/// The board-capabilities block ([`boot::capabilities`]).
const CAPABILITIES: u32 = 0x0c00_bf00;

/// What our boardloader stand-in leaves: the RNG clocked and running, the
/// FPU on, as on the Safe 5 (`super::t3`) [?]; and the RTC running on the
/// LSE.
///
/// The RTC: bootloader 2.1.16 initialises it (`RTC_ICSR.INIT`, then waits
/// on `INITF` for 1000 ticks) without selecting its clock first, so an
/// earlier stage, or the backup domain kept from an earlier boot, has left
/// `RCC_BDCR` with the LSE on, `RTCSEL` = LSE and `RTCEN` (RM0456 Rev 7
/// §11.8.39); with no RTC clock it fails `INITF`, shows nothing and resets
/// after 3 s, for good. That it is the LSE is the bootloader's own choice:
/// its routine that sets up the RTC clock (run later, from its code)
/// writes `RTCSEL` = 01 [?]. `BDCR` takes writes only with
/// `PWR_DBPR.DBP` (§10.10.12), which needs the PWR clock (`RCC_AHB3ENR`
/// bit 2). The RTC's register clock, `RCC_APB3ENR.RTCAPBEN` (§11.8.30),
/// is left on too: the bootloader sets only its Sleep-mode twin
/// (`APB3SMENR`) before using the RTC, and with it off the RTC reads zero.
///
/// The FPU for the Non-secure state: `NSACR.CP10`/`CP11` (Armv8-M ARM
/// DDI 0553, `NSACR`) [?]. From the image's code: the firmware's secure
/// monitor (2.13.1) writes the Non-secure `CPACR` (through its alias at
/// `0xE002ED88`) first thing at reset (`0x0C073574`), and sets `NSACR` only
/// later, in its main (`0x0C06D73A`); the Non-secure firmware never writes
/// its `CPACR`. A Non-secure `CPACR.CP10` is RAZ/WI while `NSACR.CP10` is
/// clear, so with `NSACR` at its reset value the write is lost and the
/// Non-secure firmware's first FP instruction takes a `NOCP` UsageFault
/// (seen here: the monitor wipes RAM and restarts every ~280 ms). On the
/// device it runs, so a stage before it leaves `NSACR` set.
const HANDOFF: &[direct::Step] = &[
    direct::Step::Word(0x4602_0c8c, 1 << 18),
    direct::Step::Word(0x420c_0800, 1 << 2),
    direct::Step::Word(0xe000_ed88, 0x00f0_0000),
    direct::Step::Word(0xe000_ed8c, 0xc00),
    direct::Step::Word(0x4602_0c94, 1 << 2),
    direct::Step::Word(0x4602_0828, 1),
    direct::Step::Word(0x4602_0cf0, 1),
    direct::Step::Wait(0x4602_0cf0, 1 << 1),
    direct::Step::Word(0x4602_0cf0, (1 << 15) | (1 << 8) | 1),
    direct::Step::Word(0x4602_0ca8, 1 << 21),
];

/// SECBOOTADD0 at the stub, and the board's HSE crystal.
///
/// The HSE: bootloader 2.1.16 runs SYSCLK from PLL1 on the HSE with M = 2,
/// N = 10, R = 1 (`RCC_PLL1CFGR` = `0x0004010F`, `PLL1DIVR` = `0x809`,
/// RM0456 Rev 7 §11.8.6, §11.8.9), not bypassed (`RCC_CR.HSEBYP` clear),
/// and keeps 160 000 cycles a millisecond and 160 a microsecond for its
/// SysTick tick and delays: it expects 160 MHz, the part's maximum, so a
/// 32 MHz crystal [?] (read from the image's code). On the machine's
/// 16 MHz Discovery crystal the core ran at 80 MHz and every timeout took
/// twice as long. Since rsemu 0.0.33 the crystal is the one parameter
/// `hse-hz` (rsemu#238): RCC reads it from the `osc`, and the fixed domains
/// (MSIS, the LTDC and DSI clocks, the flash, PWR, the RNG, USB, SDMMC)
/// stay at their rates when it moves.
const EDITS: &[crate::board::Edit] = &[
    crate::board::Edit {
        find: "  param boot         = 0x0C000000",
        replace: "  param boot         = 0x0C004000",
        why: "SECBOOTADD0 at the boardloader, past the secret area",
    },
    crate::board::Edit {
        find: "  param hse-hz = 16000000",
        replace: "  param hse-hz = 32000000",
        why: "the board's 32 MHz HSE [?]",
    },
    // The lines: what firmware 2.13.1 programs the LTDC for, 520 active
    // lines (`AWCR` = 0x01E70223: AAH 547 less AVBP 27). Its lines are 480
    // pixels (AAW 487 less AHBP 7), the ST7701S's 480 source columns, the
    // MCU file's `lcd-width` already: see [`GLASS`].
    crate::board::Edit {
        find: "  param lcd-height = 800",
        replace: "  param lcd-height = 520",
        why: "the Safe 7's 520-line glass",
    },
];

/// The glass: 380 x 520 (Trezor's published specification), in the
/// middle of the 480 columns the panel drives. Black-box, the registers
/// firmware 2.13.1 leaves programmed (read with `WLTEMU_PEEK`): the LTDC's
/// active width is 480 (`BPCR` = 0x0007001B, `AWCR` = 0x01E70223) and its
/// layer 1 a window of 380 pixels from column 50 (`L1WHPCR` = 0x01B5003A:
/// 58 - 8 to 437 - 7; `L1CFBLR` = 0x0C0005F3, 380 pixels of 32 bits), so
/// the picture it draws is centred, (480 - 380) / 2 = 50. Which 380 of the
/// ST7701S's columns the module bonds to its glass is not documented [?];
/// the firmware's window says the middle ones. The bootloader's screens
/// take the same window.
const GLASS: (u32, u32) = (50, 380);

/// rsemu's nRF52832 chip template, the Safe 7's BLE part (`instance ble`
/// in the board file), as rsemu ships it. Its ROM table at `0xF0000000`
/// (rsemu-dev-nrf52 0.2.6, rsemu#265) answers the PID0 read of Nordic's
/// MDK errata checks in the application's start-up (`0x34E8A`, from the
/// image's code).
fn nrf_template() -> Result<alloc::string::String> {
    let cat = crate::emu::catalog().map_err(super::board::rs)?;
    let text = cat.template("nrf52832-chip").ok_or(Error::Unimplemented(
        "rsemu's nrf52832 chip template is not compiled in",
    ))?;
    Ok(alloc::string::String::from(text))
}

/// How the board was started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Boot {
    /// A stock bootloader runs behind our boardloader stand-in.
    Stock {
        /// Its version, from its header.
        version: [u8; 3],
    },
    /// Direct boot: no bootloader, our stub enters the firmware.
    Direct,
}

/// A Safe 7 bootloader image: `TRZQ`, the model tag at +4, its version at
/// +12, its header length at +0x1C (the files `data.trezor.io/bootloader/
/// t3w1/` serves, and the copy a firmware carries).
pub fn bootloader(bytes: &[u8]) -> Option<(u32, [u8; 3])> {
    if !bytes.starts_with(b"TRZQ") || bytes.len() > BOOTLOADER_MAX {
        return None;
    }
    if bytes.get(4..8)? != TAG {
        return None;
    }
    let hdr = u32::from_le_bytes(bytes.get(0x1c..0x20)?.try_into().ok()?);
    let v = bytes.get(12..15)?;
    ((hdr as usize) < bytes.len()).then_some((hdr, [v[0], v[1], v[2]]))
}

/// The bootloader a Safe 7 firmware image carries, as it is: a `TRZQ`
/// image with the model's tag ([`bootloader`]), its length its header's
/// (+0x1C) plus its code's (+0x24). 2.11.1 carries the published 2.1.16
/// byte for byte (at `0x1E9050`), 2.13.1 the unpublished 2.1.17 (at
/// `0x2024E4`); the magic also occurs in their code as a constant, which
/// the header check passes over. `None` when there is none.
pub fn carried_bootloader(image: &[u8]) -> Option<Vec<u8>> {
    let mut from = 0;
    while let Some(at) = image
        .get(from..)?
        .windows(8)
        .position(|w| w[..4] == *b"TRZQ" && w[4..] == *TAG)
    {
        let at = from + at;
        let hdr = image.get(at + 0x1c..at + 0x20)?;
        let code = image.get(at + 0x24..at + 0x28)?;
        let len = u32::from_le_bytes(hdr.try_into().ok()?) as usize
            + u32::from_le_bytes(code.try_into().ok()?) as usize;
        if let Some(b) = image.get(at..at.saturating_add(len))
            && len <= BOOTLOADER_MAX
            && bootloader(b).is_some()
        {
            return Some(b.to_vec());
        }
        from = at + 1;
    }
    None
}

/// Where the first code of a firmware image starts, relative to its vendor
/// header: past the `TRZV`/`TRZF` headers, and past the secure monitor's
/// `TSEC` header (`0x400` bytes, its vectors after it) when there is one,
/// as in every Safe 7 image (docs/wallets/trezor.md, *Safe 7*).
fn secure_vectors(bytes: &[u8], img: &TrezorImage) -> u32 {
    let at = img.code_offset as usize;
    if bytes.get(at..at + 4) == Some(b"TSEC") {
        img.code_offset + 0x400
    } else {
        img.code_offset
    }
}

/// The BLE pairing secret of the emulated device: 32 bytes minted from its
/// seed (never a real unit's), as a factory's prodtest mints one per unit
/// and gives it to both chips.
pub fn pairing_secret(seed: u64) -> [u8; 32] {
    minted(b"wltemu trezor-t3w1 BLE pairing secret", seed)
}

/// What the BLE part keeps for the pairing secret `secret`: the key the
/// U5's check derives from it. From the image's code (2.13.1's secure
/// monitor): the verifier (`0x0C064990`) reads the secret (its backup
/// record 1, [`pairing_record`]), derives a key with HMAC-SHA-256 over the
/// 5-byte label `00 06 00 00 00` (`0x0C0646E0`: usage 6, big-endian, then
/// zeros; the HMAC at `0x0C07E4E4`), and compares the first 32 bytes of the
/// part's answer with HMAC-SHA-256 of the challenge under that key. The
/// application (`0x1E9EA`, command 6) answers HMAC-SHA-256 of the
/// challenge under the 32 bytes of its `prodtest/pairing_secret` setting,
/// as they are: so that setting holds the derived key.
pub fn ble_pairing_key(secret: &[u8; 32]) -> [u8; 32] {
    derive(secret, 6)
}

/// The emulated unit's record-0 secret: 32 bytes minted from its seed
/// (never a real unit's), as a factory mints one per unit.
///
/// What the firmware does with it, from the image's code (2.13.1's secure
/// monitor; the Trezor source is GPL-3.0 and is not read): the TROPIC01
/// session code (`0x0C068A0C`) takes its X25519 private key for pairing
/// slot 2 from `0x0C064944`, which derives it from record 0 with the
/// monitor's KDF (`0x0C0646E0`, [`derive`], usage 4), and for slot 1 from
/// `0x0C0648F8`, from record 1 (the BLE pairing secret, [`pairing_secret`])
/// with usage 3; both then clamped as RFC 7748 §5 says (`byte0 &= 0xF8`,
/// `byte31 = (byte31 & 0x7F) | 0x40`). Slot 0 uses a constant key in the
/// image (`0x0C088021`). It tries slot 2 first, then slot 1 (`0x0C0694E4`).
pub fn tropic_secret(seed: u64) -> [u8; 32] {
    minted(b"wltemu trezor-t3w1 secret record 0", seed)
}

/// The TROPIC01's static X25519 private key (`ST_PRIV`, TROPIC01 datasheet
/// Rev. A.11 Table 5), minted from the seed and given to rsemu's part as
/// its `st-priv`, so that the board knows `ST_PUB` and can put it in the
/// secret area's record 2: the firmware reads `ST_PUB` from there
/// (`0x0C0648C4`, record 2, 32 bytes) and hands it to the handshake
/// (`0x0C06AB60`), as a factory pairs a unit's MCU with its TROPIC01.
pub fn tropic_st_priv(seed: u64) -> [u8; 32] {
    minted(b"wltemu trezor-t3w1 TROPIC01 ST_PRIV", seed)
}

fn minted(label: &[u8], seed: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(label);
    h.update(&seed.to_le_bytes());
    let d = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_ref());
    out
}

/// The monitor's KDF (`0x0C0646E0`, from the image's code), for the
/// arguments its callers here pass: HMAC-SHA-256 keyed with the record's 32
/// bytes over the 5-byte label `00 usage 00 00 00` (the usage and a second
/// 16-bit argument big-endian, then a zero byte; two more bytes when a
/// third argument is non-zero, which no caller here passes).
pub fn derive(secret: &[u8; 32], usage: u8) -> [u8; 32] {
    let d = HmacSha256::new(secret)
        .chain(&[0, usage, 0, 0, 0])
        .finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_ref());
    out
}

/// The X25519 public key (`SHiPUB`) the TROPIC01's pairing slot must hold
/// for the firmware's slot key derived from `secret` with `usage` (slot 2:
/// record 0, usage 4; slot 1: record 1, usage 3; see [`tropic_secret`]).
pub fn tropic_pairing_pub(secret: &[u8; 32], usage: u8) -> [u8; 32] {
    let mut k = derive(secret, usage);
    k[0] &= 0xf8;
    k[31] = (k[31] & 0x7f) | 0x40;
    X25519PrivateKey::from_bytes(k).public_key()
}

/// The `tropic.tropic01` object with this unit's keys: its `ST_PRIV`, and
/// the public keys of the firmware's pairing slots 1 and 2 (as Trezor's
/// factory writes them [?]: which slots a shipped part holds, and whether
/// slot 0's factory key is invalidated, is not established). Slot 0 is
/// left blank. Its CHIP_ID and R-Config are the board's media
/// `tropic-chip-id` ([`tropic_chip_id`]) and `tropic-r-config`
/// ([`tropic_r_config`]).
fn tropic_object(seed: u64) -> alloc::string::String {
    let hex = |b: &[u8; 32]| -> alloc::string::String {
        b.iter().map(|x| alloc::format!("{x:02x}")).collect()
    };
    alloc::format!(
        "object tropic01 \"tropic.tropic01\" {{ seed = seed, st-priv = \"{}\", pairing-key-1 = \"{}\", pairing-key-2 = \"{}\", chip-id = \"tropic-chip-id\", r-config = \"tropic-r-config\" }}",
        hex(&tropic_st_priv(seed)),
        hex(&tropic_pairing_pub(&pairing_secret(seed), 3)),
        hex(&tropic_pairing_pub(&tropic_secret(seed), 4)),
    )
}

/// The batch the emulated TROPIC01 says it comes from: CHIP_ID bytes
/// 96-100 (`BATCH_ID`, ODU_TR01 User API Table 7).
///
/// From the image's code (2.12.2 – 2.13.1's secure monitor; 2.13.1
/// `0x0C068E84`): the monitor reads the CHIP_ID (`Get_Info_Req`) and picks
/// the TROPIC01 configuration it expects by comparing these five bytes with
/// a table of four batches (2.13.1 `0x0C088360`); a part from none of them
/// fails the configuration check (`main.c`:136). This is the table's first
/// entry. Which batch a given unit's part is from is not known [?].
const TROPIC_BATCH: [u8; 5] = [0x19, 0x07, 0x11, 0x11, 0x07];

/// The emulated TROPIC01's CHIP_ID object (ODU_TR01 User API Table 7, 128
/// bytes), as rsemu's part synthesises one (version 1.0.0.0, silicon
/// revision `ACAB`, the QFN32 package, part number `TR01-C2P-T101`) with a
/// serial number minted from the seed and the batch [`TROPIC_BATCH`].
pub fn tropic_chip_id(seed: u64) -> Vec<u8> {
    let mut id = vec![0u8; 128];
    id[0..4].copy_from_slice(&[1, 0, 0, 0]);
    id[28..32].copy_from_slice(b"ACAB");
    id[32..34].copy_from_slice(&[0x80, 0xAA]);
    id[42..46].copy_from_slice(&[0, 1, 0, 0]);
    id[52..68].copy_from_slice(&minted(b"wltemu trezor-t3w1 TROPIC01 serial", seed)[..16]);
    id[68..84].copy_from_slice(b"TR01-C2P-T101\0\0\0");
    id[96..101].copy_from_slice(&TROPIC_BATCH);
    id
}

/// The emulated TROPIC01's R-Config as a provisioned unit's part holds it:
/// the factory state (all ones, DS Rev. A.11 §7.2.2) but for
/// `CFG_START_UP` bit 3, `MAINTENANCE_ENA`, clear.
///
/// From the image's code (2.13.1's secure monitor): at every start the
/// monitor reads `R_Config` address 0 (`0x0C069818`, `0x0C06AFC8`) and
/// takes `MAINTENANCE_ENA` set as a TROPIC01 firmware update left in
/// progress, which it then tries to resume (`0x0C069AB4`); it sets the bit
/// itself before an update (`0x0C069B9C`). A part fresh from the fab has it
/// set, so a factory that ran the firmware's own provisioning leaves it
/// clear. The rest of the configuration the firmware checks against its
/// own tables and writes itself (`0x0C0692BC`); which values a shipped
/// part holds before that is not known [?].
pub fn tropic_r_config() -> Vec<u8> {
    (!(1u32 << 3)).to_le_bytes().to_vec()
}

/// The secret area's records, in the first 8 KiB page of flash
/// (`0x0C000000`), as bootloader 2.1.17 reads them (from the image's code,
/// its `secret.c`): a header whose first four bytes are `TRZS`
/// (`0x0C035D10`), then records 0, 1 and 2 at offsets `0x10`, `0x830` and
/// `0x850`, 32 bytes each (tables at `0x0C04C83C` and `0x0C04C830`), a
/// record present when not all its bytes are `0x00`/`0xFF` (`0x0C035CC8`).
/// The boot hardware key is at `0x2000` (generated there on first boot
/// when absent, `0x0C035FEC`). At every start the bootloader clears the
/// TAMP backup registers' records and copies each present record, as it
/// is, into them (`0x0C035F20`): record 1 into `BKP16R`-`BKP23R` (past the
/// boot hardware key's eight words and record 0's). The pairing secret is
/// record 1: the firmware's monitor reads it back from there (`0x0C064578`,
/// `0x0C0645CC`).
const SECRET_MAGIC: &[u8; 4] = b"TRZS";
/// Record 0: the unit's first secret, from which the firmware derives the
/// key it opens TROPIC01 sessions with on pairing slot 2 ([`tropic_secret`]).
const SECRET_RECORD: u32 = FLASH_BASE + 0x10;
const PAIRING_RECORD: u32 = FLASH_BASE + 0x830;
/// Record 2: the TROPIC01's static public key, `ST_PUB` ([`tropic_st_priv`]).
const TROPIC_PUB_RECORD: u32 = FLASH_BASE + 0x850;

/// The pairing secret as record 1 holds it, as words in memory order:
/// wrapped under the DHUK.
///
/// From the image's code (2.13.1's secure monitor, `0x0C064BE8`): the
/// record is read word by word into memory and decrypted with ST's HAL
/// CRYP on the SAES (`0x520C0C00`): AES-256 (`KEYSIZE`), ECB, no data swap
/// (`DATATYPE` 0), the key `KEYSEL` = DHUK (`0x10000000`, the first entry
/// of its key-select table `0x0C08830C`, the one record reads use), in the
/// normal key mode. With no swap each 32-bit word enters the block most
/// significant byte first (RM0456 §50.4.11), so in byte terms the engine
/// decrypts the record with every 4-byte group reversed.
///
/// The DHUK is rsemu's `st.saes`'s (rsemu-dev-stm32 0.3, `Saes::dhuk`):
/// SHA-256 of `"rsemu st.saes DHUK"`, the RHUK (SHA-256 of `"rsemu st.saes
/// RHUK"` and the board seed, little-endian) and the context: Secure,
/// privileged (the monitor's SMC handler), `KMOD` 0, `KEYSEL` 1, `CHMOD` 0
/// (ECB), `KSHAREID` 0, 256 bits. Nothing wrapped by a real part unwraps
/// here; this one is wrapped for the emulated part, as a factory wraps a
/// unit's for that unit's DHUK.
pub fn pairing_record(seed: u64, secret: &[u8; 32]) -> [u32; 8] {
    let rhuk = {
        let mut h = Sha256::new();
        h.update(b"rsemu st.saes RHUK");
        h.update(&seed.to_le_bytes());
        h.finalize()
    };
    let mut h = Sha256::new();
    h.update(b"rsemu st.saes DHUK");
    h.update(rhuk.as_ref());
    h.update(&[1, 1, 0, 1, 0, 0, 1]);
    let dhuk = h.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(dhuk.as_ref());
    let aes = Aes256::new(&key);
    let mut out = [0u32; 8];
    for (b, block) in secret.chunks(16).enumerate() {
        // Each word as the engine takes it: its bytes most significant
        // first, the word loaded little-endian from memory.
        let mut state = [0u8; 16];
        for w in 0..4 {
            let word = u32::from_le_bytes(block[w * 4..w * 4 + 4].try_into().unwrap_or([0; 4]));
            state[w * 4..w * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        aes.encrypt_block(&mut state);
        for w in 0..4 {
            out[b * 4 + w] =
                u32::from_be_bytes(state[w * 4..w * 4 + 4].try_into().unwrap_or([0; 4]));
        }
    }
    out
}

fn flash_image(
    bytes: &[u8],
    bootloader_image: Option<&[u8]>,
    vectors: u32,
    seed: u64,
) -> Result<Vec<u8>> {
    let mut flash = vec![0xFFu8; FLASH_SIZE];
    boot::place(&mut flash, FLASH_BASE, FIRMWARE_BASE, bytes)?;
    if let Some(bl) = bootloader_image {
        boot::place(&mut flash, FLASH_BASE, BOOTLOADER_BASE, bl)?;
    }
    // FAULTMASK set at the jump, as the real chain hands over (from the
    // image's code: bootloader 2.1.16's jump at `0x0C024C68` runs `cpsid
    // f`, and its reset handler (`0x0C0331EE`) and the secure monitors'
    // of 2.11.1 (`0x0C0717D6`) and 2.13.1 (`0x0C07369E`) end their RAM
    // set-up with `cpsie f`).
    let stub = direct::image_masked(STUB_BASE, vectors, HANDOFF);
    debug_assert!(stub.len() <= (CAPABILITIES - STUB_BASE) as usize);
    boot::place(&mut flash, FLASH_BASE, STUB_BASE, &stub)?;
    boot::place(
        &mut flash,
        FLASH_BASE,
        CAPABILITIES,
        &boot::capabilities(TAG),
    )?;
    // The secret area as the factory leaves it: its header, and the unit's
    // pairing secret, wrapped, as record 1 ([`PAIRING_RECORD`]). Only a
    // stock bootloader copies records into the backup registers; on direct
    // boot nothing does and the BLE check fails.
    boot::place(&mut flash, FLASH_BASE, FLASH_BASE, SECRET_MAGIC)?;
    // Record 2, its TROPIC01's `ST_PUB`, wrapped the same way
    // ([`tropic_st_priv`]).
    //
    // STOP-GAP (rsemu#272): record 0 ([`tropic_secret`]) is withheld. With
    // it present the monitor's main (`0x0C05EF64`, from the image's code)
    // treats the unit as provisioned: it resumes a TROPIC01 firmware update
    // if one is pending (`0x0C069AB4`), checks the TROPIC01's configuration
    // against its own tables (`0x0C0696C0`, `0x0C0692BC`), and opens its
    // sessions on pairing slot 2 (record 0's key). Both checks pass here
    // (rsemu#268 is fixed; [`tropic_chip_id`], [`tropic_r_config`]), and
    // the Non-secure firmware starts. At about 4.9 s it then calls the
    // monitor's TROPIC01-update service (`0x0C069B00`): rsemu's part
    // reports firmware 1.0.0 and cannot be updated (`GEN_ERR` in
    // maintenance mode), so after "Please wait..." the MCU restarts with
    // the update marked in progress and halts on "Failed to restore FW
    // update in progress" (`main.c`:134). Without record 0 the monitor skips
    // all of it and opens its sessions on slot 1 (record 1's key).
    let st_pub = X25519PrivateKey::from_bytes(tropic_st_priv(seed)).public_key();
    let _ = SECRET_RECORD;
    for (at, data) in [
        (PAIRING_RECORD, pairing_secret(seed)),
        (TROPIC_PUB_RECORD, st_pub),
    ] {
        let record: Vec<u8> = pairing_record(seed, &data)
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect();
        boot::place(&mut flash, FLASH_BASE, at, &record)?;
    }
    Ok(flash)
}

/// Build a Safe 7. `bootloader`: `None` or an empty slice boots directly;
/// otherwise a `TRZQ` bootloader file.
pub(crate) fn open(
    model: &'static Model,
    bytes: &[u8],
    img: &TrezorImage,
    bootloader_image: Option<&[u8]>,
    seed: Option<u64>,
    engine: crate::wallet::Engine,
) -> Result<Box<dyn Wallet>> {
    // The board's seed, the machine's `seed` parameter (1 when none is
    // given): the pairing secret is minted from it.
    let unit = seed.unwrap_or(1);
    let (flash, how) = match bootloader_image {
        Some(bl) if !bl.is_empty() => {
            let (hdr, version) =
                bootloader(bl).ok_or(Error::BadImage("not a Safe 7 bootloader (TRZQ, T3W1)"))?;
            let flash = flash_image(bytes, Some(bl), BOOTLOADER_BASE + hdr, unit)?;
            (flash, Boot::Stock { version })
        }
        _ => (
            flash_image(
                bytes,
                None,
                FIRMWARE_BASE + secure_vectors(bytes, img),
                unit,
            )?,
            Boot::Direct,
        ),
    };
    #[cfg(feature = "std")]
    let bring_up = std::env::var("WLTEMU_T3W1_BOARD")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok());
    #[cfg(feature = "std")]
    let fragment = bring_up.as_deref().unwrap_or(FRAGMENT);
    #[cfg(not(feature = "std"))]
    let fragment = FRAGMENT;
    // The TROPIC01 with this unit's keys ([`tropic_object`]).
    let plain = "object tropic01 \"tropic.tropic01\" { seed = seed }";
    if fragment.matches(plain).count() != 1 {
        return Err(Error::Emulator(alloc::string::String::from(
            "the Safe 7 board no longer declares its TROPIC01 as the provisioning expects",
        )));
    }
    let fragment = fragment.replacen(plain, &tropic_object(unit), 1);
    // The BLE part's flash: the application this firmware carries in slot
    // 0 (an up-to-date device), behind the stand-in for its bootloader's
    // hand-over, and the key derived from the unit's pairing secret in its
    // settings, as the factory leaves them (`super::ble`). A firmware that
    // carries none leaves it erased.
    let key = ble_pairing_key(&pairing_secret(unit));
    let ble_flash = match super::ble::carried_image(bytes) {
        Some((at, len, _, _)) => super::ble::flash(
            &bytes[at..at + len],
            &[("prodtest/pairing_secret", &key[..])],
        )?,
        None => vec![0xff; super::ble::FLASH_SIZE],
    };
    let mut board = Board::build(Spec {
        name: model.id,
        mcu: MCU,
        edits: EDITS,
        fragment: &fragment,
        prelude: &nrf_template()?,
        media: vec![
            ("firmware", flash),
            ("ble-fw", ble_flash),
            ("tropic-chip-id", tropic_chip_id(unit)),
            ("tropic-r-config", tropic_r_config()),
        ],
        entropy: ENTROPY,
        touch: Some("touch"),
        usb: Some("usb"),
        seed,
        engine,
        optiga: Some("i2c4"),
        buttons: true,
    })?;
    board.set_glass(GLASS.0, GLASS.1)?;
    Ok(Box::new(Safe7 { model, board, how }))
}

/// A running Safe 7.
#[derive(Debug)]
pub struct Safe7 {
    model: &'static Model,
    board: Board,
    how: Boot,
}

impl Wallet for Safe7 {
    fn model(&self) -> &'static Model {
        self.model
    }

    fn run_for(&mut self, ns: u64) -> Result<()> {
        self.board.run_for(ns)
    }

    fn frame(&self) -> Frame<'_> {
        self.board.frame()
    }

    fn input(&mut self, ev: InputEvent) {
        match ev {
            InputEvent::Touch { x, y, down } => self.board.touch(x, y, down),
            // The one button, the board file's keypad `power`.
            InputEvent::Button { index: 0, down } => self.board.press("power", down),
            _ => {}
        }
    }

    fn entropy(&self) -> Vec<EntropyCount> {
        self.board.entropy()
    }

    fn diag(&self) -> alloc::string::String {
        let how = match &self.how {
            Boot::Stock { version: [a, b, c] } => {
                alloc::format!("boot=stock-bootloader-{a}.{b}.{c}")
            }
            Boot::Direct => alloc::string::String::from("boot=direct (lower fidelity)"),
        };
        alloc::format!("{} {how}", self.board.diag())
    }

    fn usb_take(&mut self) -> Box<[u8]> {
        self.board.usb_take()
    }

    fn usb_send(&mut self, data: &[u8]) {
        self.board.usb_send(data);
    }

    fn usb_ready(&self) -> bool {
        self.board.usb_ready()
    }

    fn save_board(&self) -> Result<Vec<u8>> {
        self.board.save(self.model.id)
    }

    fn power_cycle(&mut self) -> Result<()> {
        self.board.power_cycle();
        Ok(())
    }

    fn load_board(&mut self, bytes: &[u8]) -> Result<()> {
        self.board.load(self.model.id, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tropic01_holds_the_public_halves_of_the_firmwares_slot_keys() {
        let line = tropic_object(1);
        // Slot 1: X25519 of record 1's key, usage 3, clamped (RFC 7748 §5).
        let mut k = derive(&pairing_secret(1), 3);
        k[0] &= 0xf8;
        k[31] = (k[31] & 0x7f) | 0x40;
        let public = X25519PrivateKey::from_bytes(k).public_key();
        let hex: alloc::string::String = public.iter().map(|b| alloc::format!("{b:02x}")).collect();
        assert!(line.contains(&alloc::format!("pairing-key-1 = \"{hex}\"")));
        // Another seed, other keys.
        assert_ne!(tropic_object(2), line);
        assert_eq!(
            ble_pairing_key(&pairing_secret(1)),
            derive(&pairing_secret(1), 6)
        );
    }

    #[test]
    fn a_bootloader_is_a_trzq_image_for_the_t3w1() {
        let mut bl = vec![0u8; 0x4100];
        bl[..4].copy_from_slice(b"TRZQ");
        bl[4..8].copy_from_slice(b"T3W1");
        bl[12..15].copy_from_slice(&[2, 1, 16]);
        bl[0x1c..0x20].copy_from_slice(&0x4000u32.to_le_bytes());
        assert_eq!(bootloader(&bl), Some((0x4000, [2, 1, 16])));
        bl[4..8].copy_from_slice(b"T3T1");
        assert_eq!(bootloader(&bl), None);
    }

    #[test]
    fn the_layout_leaves_the_secret_area_as_the_factory_does() {
        let flash = flash_image(&[0u8; 0x1000], None, FIRMWARE_BASE + 0x800, 1).unwrap();
        assert_eq!(flash.len(), 4 << 20);
        // The secret area: erased but for its header, record 1 (the BLE
        // pairing secret) and record 2 (the TROPIC01's ST_PUB); record 0
        // withheld (STOP-GAP, rsemu#272).
        assert_eq!(&flash[..4], b"TRZS");
        assert!(flash[4..0x830].iter().all(|&b| b == 0xff));
        assert!(flash[0x830..0x850].iter().any(|&b| b != 0xff));
        assert!(flash[0x850..0x870].iter().any(|&b| b != 0xff));
        assert!(flash[0x870..0x4000].iter().all(|&b| b == 0xff));
        let stub = (STUB_BASE - FLASH_BASE) as usize;
        assert_eq!(&flash[stub + 4..stub + 8], &0x0c00_4009u32.to_le_bytes());
        let caps = (CAPABILITIES - FLASH_BASE) as usize;
        assert_eq!(&flash[caps..caps + 10], b"TRZC\x02\x04T3W1");
        assert_eq!(flash[(FIRMWARE_BASE - FLASH_BASE) as usize], 0);
    }
}
