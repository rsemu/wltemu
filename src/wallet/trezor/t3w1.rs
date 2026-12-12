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
//! # How far it gets (rsemu 0.0.33)
//!
//! With rsemu's nPM1300 on I2C1 (rsemu#239) bootloader 2.1.16 passes its
//! power check and hands over to the firmware after about 1 s, and direct
//! boot enters the firmware's secure monitor (its vectors past the `TSEC`
//! header). The monitor opens the OPTIGA (I2C4) and the TROPIC01 (SPI2,
//! chip select PI0), then starts the Non-secure firmware, which talks to
//! the PMIC, a wireless-charging receiver at 0x61 on I2C2, the haptic
//! driver at 0x5A on I2C3 and the touch controller at 0x38 on I2C5, sets up
//! the LTDC and sends its DSI panel an ST7701S-class init sequence, and
//! then talks to its BLE co-processor: the nRF52832 application the
//! firmware carries, run beside it on its own machine ([`super::ble`]),
//! over SPI1 (a slave, [`super::spi_slave`], a stop-gap) and five GPIOs,
//! its bootloader a protocol-level stand-in on USART3. They exchange
//! version, hash and state; then the firmware stops on "Bluetooth
//! authentication failed" (on 2.1.16, 2.13.1 asks its monitor for a plain
//! reboot instead), and bootloader 2.1.17, the one 2.13.1 carries
//! ([`carried_bootloader`]), draws its red error screen. USB stays off.
//! The earlier loops are gone:
//! the ~150 ms restart loop was the monitor giving up on the OPTIGA (not on
//! I2C4 then), and the ~280 ms one after it a `NOCP` fault, the Non-secure
//! FPU left off (see [`HANDOFF`]).
//!
//! Bring-up knobs (native builds): `WLTEMU_T3W1_BOARD=<file>` reads the
//! board file from there instead of the built-in one, so wiring can be
//! tried without a rebuild; `WLTEMU_I2C=<bus>[:<hex>]` prints the addresses
//! offered on a bus (and answers one, printing what it is told);
//! `WLTEMU_DSI=1` prints the packets an `orise.otm8009a` named as the DSI
//! panel is sent (`super::tap`); `WLTEMU_UART=usart3` prints what the
//! firmware sends the BLE part (an MCUmgr SMP image-state read, every
//! second or so, unanswered).
//!
//! # What is not modelled
//!
//! The boardloader (not published: the stand-in leaves only what is listed
//! in [`HANDOFF`]), the DSI panel (an ST7701S-class controller: rsemu#248;
//! the picture is the LTDC's scan-out), the touch controller's own part (a
//! FocalTech-class stand-in, its INT on PG15 [?]), the haptic driver
//! (rsemu#249), the STWLC32 wireless-charging receiver (rsemu#250), the BLE
//! co-processor's bootloader (a stand-in) and radio's air, NFC, and I2C5/I2C6 as rsemu's own (stop-gap in the board
//! file, rsemu#247): see docs/wallets/trezor.md, *Safe 7*.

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

/// The MCU: rsemu's STM32U5G9 with TZEN = 1 (rsemu#229).
const MCU: &str = "stm32u5g9-tz";
/// The TRNGs' device paths, in the catalog's order (the MCU's RNG, the
/// OPTIGA, the TROPIC01, the BLE part); only the RNG exists on the board yet.
const ENTROPY: &[&str] = &["rng", "optiga", "tropic01", "ble"];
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
    // The glass: 380 x 520 (Trezor's published specification), and what
    // firmware 2.13.1 programs the LTDC for: layer 1 380 pixels of 32 bits
    // a line (`L1CFBLR` = 0x0C0005F3), 520 lines (`L1CFBLNR` = 0x208).
    crate::board::Edit {
        find: "  param lcd-width  = 480",
        replace: "  param lcd-width  = 380",
        why: "the Safe 7's 380-pixel-wide glass",
    },
    crate::board::Edit {
        find: "  param lcd-height = 800",
        replace: "  param lcd-height = 520",
        why: "the Safe 7's 520-line glass",
    },
];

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

fn flash_image(bytes: &[u8], bootloader_image: Option<&[u8]>, vectors: u32) -> Result<Vec<u8>> {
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
    let (flash, how) = match bootloader_image {
        Some(bl) if !bl.is_empty() => {
            let (hdr, version) =
                bootloader(bl).ok_or(Error::BadImage("not a Safe 7 bootloader (TRZQ, T3W1)"))?;
            let flash = flash_image(bytes, Some(bl), BOOTLOADER_BASE + hdr)?;
            (flash, Boot::Stock { version })
        }
        _ => (
            flash_image(bytes, None, FIRMWARE_BASE + secure_vectors(bytes, img))?,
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
    // The BLE part holds the application this firmware carries (an
    // up-to-date device; `super::ble`).
    let carried = super::ble::carried_image(bytes);
    let (ble_version, ble_hash) = carried
        .as_ref()
        .map(|(_, _, v, h)| {
            (
                v.clone(),
                h.iter().map(|b| alloc::format!("{b:02x}")).collect(),
            )
        })
        .unwrap_or_else(|| {
            (
                alloc::string::String::from("0.0.0"),
                alloc::string::String::new(),
            )
        });
    let fragment = fragment
        .replace("@BLE_VERSION@", &ble_version)
        .replace("@BLE_HASH@", &ble_hash);
    let fragment = fragment.as_str();
    let board = Board::build(Spec {
        name: model.id,
        mcu: MCU,
        edits: EDITS,
        fragment,
        media: vec![("firmware", flash)],
        entropy: ENTROPY,
        touch: Some("touch"),
        usb: Some("usb"),
        seed,
        engine,
        optiga: Some("i2c4"),
        buttons: true,
    })?;
    let mut board = board;
    // The BLE part's application, the one this firmware carries, on its
    // own nRF52 (`super::ble`).
    if let Some((at, len, _, _)) = carried {
        board.attach_radio(super::ble::Radio::build(
            &bytes[at..at + len],
            seed,
            engine,
        )?)?;
    }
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
    fn the_layout_leaves_the_secret_area_erased() {
        let flash = flash_image(&[0u8; 0x1000], None, FIRMWARE_BASE + 0x800).unwrap();
        assert_eq!(flash.len(), 4 << 20);
        assert!(flash[..0x4000].iter().all(|&b| b == 0xff));
        let stub = (STUB_BASE - FLASH_BASE) as usize;
        assert_eq!(&flash[stub + 4..stub + 8], &0x0c00_4009u32.to_le_bytes());
        let caps = (CAPABILITIES - FLASH_BASE) as usize;
        assert_eq!(&flash[caps..caps + 10], b"TRZC\x02\x04T3W1");
        assert_eq!(flash[(FIRMWARE_BASE - FLASH_BASE) as usize], 0);
    }
}
