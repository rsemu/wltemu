//! Blockstream Jade (docs/wallets/jade.md).
//!
//! Jade (`Blockstream/Jade`, MIT) is an ESP-IDF application on an ESP32
//! (v1.0, v1.1) or an ESP32-S3 (Plus, Core). A board here is rsemu's machine
//! for the SoC, which rsemu describes wired as the Jade board itself
//! (`esp32`: the v1.1, its ST7789, AXP192, camera and jog switch;
//! `esp32s3`: the Plus, its ST7789, camera, SGM7220 and buttons), with the
//! changes another Jade board needs made to its text (`machines/jade-*.board`
//! explains each).
//!
//! **Boot.** Blockstream publishes the app only, zlib-compressed. The flash
//! is laid out as Jade's partition table defines it
//! ([`crate::firmware::jade::flash`]): the table (0x9000 on the ESP32,
//! 0x8000 on the S3), the app in slot `ota_0`, the rest erased. With no second-stage bootloader in the flash,
//! rsemu's boot stand-in maps and starts the app in `ota_0` directly, as
//! ESP-IDF's bootloader would (rsemu's `esp32.boot`).
//!
//! **The host link.** On v1.0 and v1.1 the USB socket reaches UART0 through
//! a CP2104 bridge, and Jade speaks its CBOR RPC on UART0; the bridge is
//! not modelled (a byte pipe in its place), so [`Wallet::usb_send`] and
//! [`Wallet::usb_take`] are UART0's bytes. On the Plus and Core they are the
//! bytes of the CDC-ACM function Jade's TinyUSB presents on the S3's OTG
//! port, which the board's USB host enumerates.
//!
//! **Stop-gaps** for what rsemu does not do yet, each named where it is
//! made: the padding segment at address 0 (rsemu#279, the board files), the
//! RTC registers the bootloader leaves ([`handoff`], rsemu#280), whole
//! FIFO loads on UART0 ([`fill`], rsemu#282), the v1.0's wheel turned
//! in quadrature here (rsemu#283), the ESP32 flash's dual and quad reads
//! re-aligned ([`esp32fix`], rsemu#287), the S3's DMA-AES and DMA-SHA
//! (`esp32fix::s3dma`, rsemu#317, #318), and on a production board the
//! eFuses a provisioned unit has ([`provision`], rsemu#288, #293), a
//! Plus's or Core's factory attestation ([`attest_partition`]), an S3 ROM
//! function (`esp32fix::rom`, rsemu#316) and the flash-encryption block
//! (rsemu#289, #319: `machines/jade-*-production.board`).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::emu::capture;
use rsemu_core::Captured;
use rsemu_core::clock::GlobalTime;
use rsemu_core::host::chardev::{CharPort, ports};
use rsemu_core::host::display::{PixelFormat, Scanout, Surface};
use rsemu_core::machine::{BuildOptions, Machine};
use rsemu_cpu_xtensa::Cpu;
use rsemu_dev_display::lcd::panel_display::PanelScanout;
use rsemu_dev_esp32::boot::Boot;
use rsemu_dev_periph::camera::scene::{self, Scene};
use rsemu_dev_periph::keypad::{DEFAULT_KEYPAD_PORT, Keys, keys};

use super::esp32fix;
use super::{CameraImage, EntropyCount, Frame, InputEvent, Wallet};
use crate::board::Edit;
use crate::catalog::{Input, Model};
use crate::drive::jade::Cbor;
use crate::firmware::Image;
use crate::firmware::jade::{self as fw, Chip, JadeImage};
use crate::wallet::usb::{FRAME_NS, UsbHost};
use crate::{Error, Result};

/// The scene the board's camera looks at (rsemu's `camera.sensor` default).
const CAMERA: &str = "camera";

/// One Jade board.
struct BoardSpec {
    /// The `BOARD_TYPE` its firmware reports (`JADE_V1.1`).
    board_type: &'static str,
    /// The SoC.
    chip: Chip,
    /// rsemu's machine for the SoC.
    machine: &'static str,
    /// The flash size, bytes.
    flash: usize,
    /// The catalog's button labels and the names rsemu's keypad gives them.
    keys: &'static [(&'static str, &'static str)],
    /// The board fragment (`machines/jade-*.board`): spliced in before the
    /// machine's closing brace.
    fragment: &'static str,
    /// Changes to the machine's own statements.
    edits: &'static [Edit],
    /// The board has a camera.
    camera: bool,
    /// The host link: the character port the CBOR RPC runs on (UART0,
    /// `console`), or `usb`: the OTG port, where Jade's TinyUSB presents a
    /// CDC-ACM serial function.
    link: &'static str,
    /// The host link is a UART that needs [`fill`] (rsemu#282).
    fifo_stopgap: bool,
}

/// rsemu's `esp32` as it is: the v1.1 board.
const V1_1: BoardSpec = BoardSpec {
    board_type: "JADE_V1.1",
    chip: Chip::Esp32,
    machine: "esp32",
    flash: 4 << 20,
    keys: &[
        ("left", "left"),
        ("right", "right"),
        ("wheel", "press"),
        ("front", "key1"),
    ],
    fragment: include_str!("../../machines/jade-v1-1.board"),
    edits: &[esp32fix::FLASH_EDIT],
    camera: true,
    link: "console",
    fifo_stopgap: true,
};

/// rsemu's `esp32s3` as it is: the Plus.
const PLUS: BoardSpec = BoardSpec {
    board_type: "JADE_V2",
    chip: Chip::Esp32S3,
    machine: "esp32s3",
    flash: 8 << 20,
    keys: &[("left", "left"), ("right", "right"), ("front", "press")],
    fragment: include_str!("../../machines/jade-plus.board"),
    edits: &[
        esp32fix::s3dma::EDITS[0],
        esp32fix::s3dma::EDITS[1],
        esp32fix::s3dma::EDITS[2],
        esp32fix::s3sens::EDIT,
    ],
    camera: true,
    link: "usb",
    fifo_stopgap: false,
};

/// rsemu's `esp32` rewired as the v1.0: the panel's D/C on GPIO 12, the
/// wheel's contacts on 37 and 38, its push on 33, the front button on 21
/// (machines/jade-v1.board).
const V1_0: BoardSpec = BoardSpec {
    board_type: "JADE",
    chip: Chip::Esp32,
    machine: "esp32",
    flash: 4 << 20,
    keys: &[("wheel", "wheel-push"), ("front", "front")],
    fragment: include_str!("../../machines/jade-v1.board"),
    edits: &[
        esp32fix::FLASH_EDIT,
        Edit {
            find: "  wire gpio.out13 -> tft.dc\n",
            replace: "  wire gpio.out12 -> tft.dc\n",
            why: "the v1.0's panel D/C is GPIO 12",
        },
        Edit {
            find: "    layout = \"left,right,press,key1\"\n",
            replace: "    layout = \"wheel-a,wheel-b,wheel-push,front\"\n",
            why: "the v1.0's inputs: a wheel and the front button",
        },
        Edit {
            find: "  wire buttons.col1 -> gpio.in39 { pull = \"up\" }   # wheel: forward\n",
            replace: "  wire buttons.col1 -> gpio.in38 { pull = \"up\" }   # wheel: contact B\n",
            why: "the v1.0's wheel contact B is GPIO 38",
        },
        Edit {
            find: "  wire buttons.col2 -> gpio.in38 { pull = \"up\" }   # wheel push\n",
            replace: "  wire buttons.col2 -> gpio.in33 { pull = \"up\" }   # wheel push\n",
            why: "the v1.0's wheel push is GPIO 33",
        },
        Edit {
            find: "  wire buttons.col3 -> gpio.in33 { pull = \"up\" }   # front button\n",
            replace: "  wire buttons.col3 -> gpio.in21 { pull = \"up\" }   # front button\n",
            why: "the v1.0's front button is GPIO 21",
        },
    ],
    camera: true,
    link: "console",
    fifo_stopgap: true,
};

/// A detent of the v1.0's wheel, as its two contacts close and open
/// (`wheel-a`, `wheel-b`, pulled up, closed to ground): one full quadrature
/// cycle, B leading A one way and A leading B the other (Panasonic
/// EVQWKA001; the full-step table of Jade's `esp32-rotary-encoder`
/// component reads it), each change `WHEEL_STEP_NS` after the last.
const WHEEL_FORWARD: [(&str, bool); 4] = [
    ("wheel-a", true),
    ("wheel-b", true),
    ("wheel-a", false),
    ("wheel-b", false),
];
const WHEEL_BACK: [(&str, bool); 4] = [
    ("wheel-b", true),
    ("wheel-a", true),
    ("wheel-b", false),
    ("wheel-a", false),
];
/// 2 ms between contact changes: a detent in 6 ms, as a finger turns it.
const WHEEL_STEP_NS: u64 = 2_000_000;

/// rsemu's `esp32s3` without the camera: the Core.
const CORE: BoardSpec = BoardSpec {
    board_type: "JADE_V2C",
    chip: Chip::Esp32S3,
    machine: "esp32s3",
    flash: 8 << 20,
    keys: &[("left", "left"), ("right", "right"), ("front", "press")],
    fragment: include_str!("../../machines/jade-core.board"),
    edits: &[
        Edit {
            find: "  object camsensor \"camera.sensor\" { model = camera, bus = \"i2c1\", port = \"dvp0\" }\n",
            replace: "",
            why: "the Jade Core has no camera",
        },
        esp32fix::s3dma::EDITS[0],
        esp32fix::s3dma::EDITS[1],
        esp32fix::s3dma::EDITS[2],
        esp32fix::s3sens::EDIT,
    ],
    camera: false,
    link: "usb",
    fifo_stopgap: false,
};

fn spec(model: &Model) -> Result<&'static BoardSpec> {
    match model.internal {
        "jade" => Ok(&V1_0),
        "jade1.1" => Ok(&V1_1),
        "jade2.0" => Ok(&PLUS),
        "jade2.0c" => Ok(&CORE),
        _ => Err(Error::Unimplemented("this Jade board")),
    }
}

pub(crate) fn open(
    model: &'static Model,
    image: Image,
    seed: Option<u64>,
) -> Result<Box<dyn Wallet>> {
    let Image::Jade(img) = image else {
        return Err(Error::WrongModel);
    };
    Ok(Box::new(Jade::build(model, &img, seed)?))
}

/// [`crate::wallet::open`] for a Jade, keeping the concrete type.
pub fn open_board(id: &str, bytes: &[u8]) -> Result<Jade> {
    let model = crate::catalog::model(id).ok_or(Error::UnknownModel)?;
    let Image::Jade(img) = crate::firmware::identify(bytes)? else {
        return Err(Error::WrongModel);
    };
    Jade::build(model, &img, None)
}

/// Stop-gap for the second-stage bootloader the flash does not have: the
/// RTC registers ESP-IDF's bootloader leaves for the app.
///
/// `rtc_clk_init`, which the bootloader runs, records the crystal and the
/// APB frequency in RTC_CNTL's retention registers (`RTC_XTAL_FREQ_REG` is
/// STORE4, `RTC_APB_FREQ_REG` STORE5; each value as its low half-word
/// repeated in the high one, the APB frequency in units of 4096 Hz). The app
/// does not run it again and reads them back: with them blank, Jade's
/// `esp_timer` start-up asserts (`timer_ll_set_lact_clock_prescale`,
/// `divider>=2`) and the panic handler overflows its stack. rsemu's boot
/// stand-in boots the app directly and leaves them blank (rsemu#280;
/// docs/wallets/jade.md), so the board writes what the bootloader would: a
/// 40 MHz crystal (X1 in the v1.0 BoM, "CRYSTAL,40Mhz") and the 80 MHz APB.
/// The registers' addresses are the ESP32 TRM's RTC_CNTL register summary
/// (0x3FF4_80B0, 0x3FF4_80B4); the encoding is ESP-IDF's `rtc_clk.c`
/// (Apache-2.0), read as data. The S3 app needs none of it.
fn handoff(machine: &Machine, chip: Chip) -> Result<()> {
    use rsemu_core::space::MemAttrs;
    use rsemu_core::value::Width;
    let rtc: u64 = match chip {
        Chip::Esp32 => 0x3ff4_8000,
        Chip::Esp32S3 => return Ok(()),
    };
    let reg = |v: u32| u64::from((v & 0xffff) | (v << 16));
    let mem = machine
        .space("mem")
        .ok_or(Error::Unimplemented("the machine has no `mem` space"))?;
    for (off, v) in [(0xb0, reg(40)), (0xb4, reg(80_000_000 >> 12))] {
        mem.write(rtc + off, Width::U32, v, MemAttrs::DEFAULT)
            .map_err(|e| Error::Emulator(alloc::format!("RTC_CNTL {off:#x}: {e}")))?;
    }
    Ok(())
}

/// The ESP32 production board's addition (a signed image only).
const ESP32_PRODUCTION: &str = include_str!("../../machines/jade-esp32-production.board");

/// The ESP32-S3 production board's addition (a signed image only).
const S3_PRODUCTION: &str = include_str!("../../machines/jade-s3-production.board");

/// The S3 production board's XTS-AES block stand-in, up to its `STATE`
/// register (+0x58): ones, then `STATE` = 3, "released"
/// (machines/jade-s3-production.board).
fn xts_image() -> Vec<u8> {
    let mut b = alloc::vec![0xff; 0x5c];
    b[0x58..0x5c].copy_from_slice(&3u32.to_le_bytes());
    b
}

/// The eFuses of a provisioned production Jade v1.0 / v1.1 beyond the
/// flash-encryption and secure-boot keys rsemu mints (its `flash-encryption`
/// and `secure-boot` parameters): what ESP-IDF's bootloader burns on the
/// first boot of a release-mode, Secure Boot V2 unit
/// (`bootloader_support`: `esp_flash_encryption_enable_secure_features`,
/// `esp_flash_encryption_set_release_mode`,
/// `esp_secure_boot_enable_secure_features`; ESP-IDF v5.5, Apache-2.0,
/// read as data), as BLOCK0 words 0 and 6 (bit positions from ESP-IDF's
/// `efuse/esp32/esp_efuse_table.csv`).
///
/// Word 0: `WR_DIS` bit 0 (`EFUSE_RD_DISABLE`) and bit 3 (`DIS_CACHE`),
/// `FLASH_CRYPT_CNT` at its maximum, 0x7F (bits 20-26: release mode; seven
/// bits set, an odd count, so encryption stays on), `UART_DOWNLOAD_DIS`
/// (bit 27). Word 6: `CONSOLE_DEBUG_DISABLE` (bit 2), `JTAG_DISABLE` (6),
/// `DISABLE_DL_ENCRYPT` (7), `DISABLE_DL_DECRYPT` (8), `DISABLE_DL_CACHE` (9).
const ESP32_PRODUCTION_FUSES: [(usize, u32); 2] = [
    (0, (1 << 0) | (1 << 3) | (0x7f << 20) | (1 << 27)),
    (6, (1 << 2) | (1 << 6) | (1 << 7) | (1 << 8) | (1 << 9)),
];

/// The eFuses of a provisioned production Jade Plus / Core beyond the
/// flash-encryption and secure-boot keys rsemu mints (its `flash-encryption`
/// and `secure-boot` parameters: `KEY0` an XTS-AES-128 key, read-protected,
/// `KEY1` the secure-boot digest, `SPI_BOOT_CRYPT_CNT` 1, `SECURE_BOOT_EN`):
/// what ESP-IDF's bootloader burns on the first boot of a release-mode,
/// Secure Boot V2 S3 (`bootloader_support`:
/// `esp32s3/flash_encryption_secure_features.c`,
/// `esp32s3/secure_boot_secure_features.c`,
/// `esp_flash_encryption_set_release_mode`; `esp_efuse_write_key` for the
/// two keys), and what the app's own start-up would burn otherwise
/// (`efuse/src/esp_efuse_startup.c`, `init_efuse`:
/// `esp_flash_encryption_init_checks`, `esp_secure_boot_init_checks`'s
/// `secure_boot_v2_check`, `esp_efuse_disable_rom_download_mode`,
/// `esp_efuse_set_rom_log_scheme`), under Jade's production configuration
/// (`configs/production/sdkconfig_jade_v2_prod.defaults`, `_v2c_`: release
/// flash encryption, `SECURE_DISABLE_ROM_DL_MODE`, `BOOT_ROM_LOG_ALWAYS_OFF`,
/// JTAG not allowed). ESP-IDF v5.5, Apache-2.0, read as data; bit positions
/// from `efuse/esp32s3/esp_efuse_table.csv`, as BLOCK0 words 0-4.
///
/// Word 0 (`WR_DIS`): bit 2 (`DIS_ICACHE` and the download-mode and JTAG
/// bits that share it), 8 and 9 (`KEY_PURPOSE_0`, `_1`), 23 and 24
/// (`BLOCK_KEY0`, `_1`). Word 1: `DIS_DOWNLOAD_ICACHE` (bit 42),
/// `DIS_DOWNLOAD_DCACHE` (43), `SOFT_DIS_JTAG` all three (48-50),
/// `DIS_PAD_JTAG` (51), `DIS_DOWNLOAD_MANUAL_ENCRYPT` (52). Word 2:
/// `SPI_BOOT_CRYPT_CNT` at its maximum, 7 (82-84: release mode),
/// `SECURE_BOOT_KEY_REVOKE1` and `_2` (86, 87: the unused digest slots).
/// Word 3: `DIS_USB_JTAG` (118). Word 4: `DIS_DOWNLOAD_MODE` (128),
/// `DIS_DIRECT_BOOT` (129), `UART_PRINT_CONTROL` 3, "Disable" (134-135).
///
/// And Jade's own factory provisioning, its attestation (*Attestation* in
/// docs/wallets/jade.md; Jade's `main/attestation/attestation.c`,
/// `attestation_initialise`): `KEY5` holds an HMAC key with purpose 7,
/// `HMAC_DOWN_DIGITAL_SIGNATURE` (word 3 bits 12-15: `KEY_PURPOSE_5`, bits
/// 108-111), read- and write-protected (`RD_DIS` bit 5, word 1; `WR_DIS`
/// bits 13 and 28, `KEY_PURPOSE_5` and `BLOCK_KEY5`), and then
/// `WR_DIS.RD_DIS` (word 0 bit 0), the bit secure boot's first boot leaves
/// for Jade to burn last (`SECURE_BOOT_V2_ALLOW_EFUSE_RD_DIS`).
const S3_PRODUCTION_FUSES: [(usize, u32); 5] = [
    (
        0,
        (1 << 0) | (1 << 2) | (1 << 8) | (1 << 9) | (1 << 13) | (1 << 23) | (1 << 24) | (1 << 28),
    ),
    (
        1,
        (1 << 5) | (1 << 10) | (1 << 11) | (7 << 16) | (1 << 19) | (1 << 20),
    ),
    (2, (7 << 18) | (1 << 22) | (1 << 23)),
    (3, (7 << 12) | (1 << 22)),
    (4, (1 << 0) | (1 << 1) | (3 << 6)),
];

/// Where the S3 boards' `attest` partition is (Jade's `partitionss3.csv`;
/// `firmware::jade`'s table).
const S3_ATTEST_PARTITION: usize = 0x7f_f000;

/// The S3's `KEY5` (BLOCK9): where a provisioned Jade Plus / Core keeps its
/// attestation HMAC key (`JADE_ATTEST_EFUSE`).
const S3_ATTEST_KEY_BLOCK: u32 = 9;

/// The machine's default seed (rsemu's `esp32s3.machine`, `param seed = 1`):
/// what the minted values derive from when the board is given none.
const DEFAULT_SEED: u64 = 1;

/// The attestation HMAC key a provisioned unit burnt into `KEY5`, minted
/// from the machine seed (CLAUDE.md: per-device secrets are minted).
fn attest_hmac_key(seed: u64) -> [u8; 32] {
    let mut k = [0u8; 32];
    rsemu_core::rand::Stream::new(rsemu_core::rand::derive_seed(
        seed,
        "wltemu.jade/attest-hmac",
    ))
    .fill(&mut k);
    k
}

/// Stop-gap: the `attest` partition (0x7FF000, 4 KiB) of a Jade Plus / Core
/// that left the factory, as Jade's `save_attestation_data` writes it: a
/// version byte (1), then its `attestation_data_t` (2952 bytes: the
/// DS-encrypted RSA-4096 key as `esp_ds_data_t` — `rsa_length`
/// `ESP_DS_RSA_4096` = 127, a 16-byte IV, 1584 bytes of `c`, ESP-IDF
/// `esp_ds.h` —, the key's public PEM in 832 bytes, Blockstream's signature
/// over it in 512, the two lengths as `u16`), then the SHA-256 of the
/// struct. At boot Jade checks the version, the hash, the PEM's terminator,
/// `rsa_length` and a non-zero signature length (`load_attestation_data`),
/// and its GUI draws nothing until it does (`gui.c`,
/// `gui_awaiting_attestation_data`).
///
/// Everything in it is minted from the seed: the encrypted key, a
/// placeholder PEM and signature. Blockstream's signature cannot be minted
/// and the S3's Digital Signature peripheral is not modelled, so
/// `sign_attestation` gives nothing a verifier accepts (docs/wallets/jade.md,
/// *Production images*).
fn attest_partition(seed: u64) -> Vec<u8> {
    const STRUCT: usize = 1604 + 832 + 512 + 2 + 2;
    let mut rng = rsemu_core::rand::Stream::new(rsemu_core::rand::derive_seed(
        seed,
        "wltemu.jade/attest-data",
    ));
    let mut d = alloc::vec![0u8; STRUCT];
    // esp_ds_data_t: rsa_length, iv, c.
    d[..4].copy_from_slice(&127u32.to_le_bytes());
    rng.fill(&mut d[4..1604]);
    // The public key's PEM, NUL-terminated: a placeholder of the right
    // shape (800 bytes is a 4096-bit key's), its body minted.
    let mut body = [0u8; 540];
    rng.fill(&mut body);
    let mut pem = String::from("-----BEGIN PUBLIC KEY-----\n");
    let b64 = crate::drive::jade::base64(&body);
    for line in b64.as_bytes().chunks(64) {
        pem.push_str(core::str::from_utf8(line).unwrap_or(""));
        pem.push('\n');
    }
    pem.push_str("-----END PUBLIC KEY-----\n");
    let pem = &pem.as_bytes()[..pem.len().min(831)];
    d[1604..1604 + pem.len()].copy_from_slice(pem);
    // The external signature, 512 bytes.
    rng.fill(&mut d[2436..2948]);
    d[2948..2950].copy_from_slice(&(pem.len() as u16).to_le_bytes());
    d[2950..2952].copy_from_slice(&512u16.to_le_bytes());
    let mut out = alloc::vec![1u8];
    out.extend_from_slice(&d);
    out.extend_from_slice(&purecrypto::hash::sha256(&d));
    out
}

/// Stop-gap: burn the eFuses of a provisioned production unit
/// ([`ESP32_PRODUCTION_FUSES`], [`S3_PRODUCTION_FUSES`]) before the firmware
/// starts, so it finds a provisioned unit and burns nothing itself.
///
/// The app's own start-up would burn the missing bits (ESP-IDF's
/// `init_efuse`), and fails. On the ESP32: rsemu's eFuse controller has the
/// two `EFUSE_CONF` opcodes the wrong way round (ESP-IDF
/// `soc/esp32/include/soc/efuse_defs.h`: `EFUSE_WRITE_OP_CODE` 0x5A5A,
/// `EFUSE_READ_OP_CODE` 0x5AA5; the ESP32 TRM's eFuse Controller chapter,
/// *Programming* and *Software Reading*), so a burn changes nothing,
/// ESP-IDF's check of the written data fails, `init_efuse` returns
/// `ESP_FAIL` and start-up aborts before the scheduler runs (rsemu#288). On
/// the S3, ESP-IDF's eFuse HAL programs through the ROM's
/// `ets_efuse_clear_program_registers` and `ets_efuse_rs_calculate`, which
/// rsemu's ROM model lacks (rsemu#293): the first burn stops the app.
/// docs/wallets/jade.md, *Production images*.
///
/// The burn goes through the controller as firmware would: the write
/// registers (the ESP32's BLOCK0 ones at 0x3FF5_A01C; the S3's `PGM_DATA0`
/// at 0x6000_7000, `BLK_NUM` 0 in `EFUSE_CMD`), then the program command
/// under both opcodes, then the read command under both, so it holds
/// whichever way rsemu reads them. A program only ever sets bits.
fn provision(machine: &Machine, chip: Chip, seed: u64) -> Result<()> {
    use rsemu_core::space::MemAttrs;
    use rsemu_core::value::Width;
    let (efuse, wdata0, conf, cmd, fuses): (u64, u64, u64, u64, &[(usize, u32)]) = match chip {
        Chip::Esp32 => (0x3ff5_a000, 0x1c, 0xfc, 0x104, &ESP32_PRODUCTION_FUSES),
        Chip::Esp32S3 => (0x6000_7000, 0x00, 0x1cc, 0x1d4, &S3_PRODUCTION_FUSES),
    };
    let mem = machine
        .space("mem")
        .ok_or(Error::Unimplemented("the machine has no `mem` space"))?;
    let w = |off: u64, v: u32| {
        mem.write(efuse + off, Width::U32, u64::from(v), MemAttrs::DEFAULT)
            .map_err(|e| Error::Emulator(alloc::format!("eFuse {off:#x}: {e}")))
    };
    if chip == Chip::Esp32S3 {
        // The attestation HMAC key into KEY5 first (`BLK_NUM` 9), as Jade's
        // `esp_efuse_write_key` burns it before protecting it.
        for (i, word) in attest_hmac_key(seed).as_chunks::<4>().0.iter().enumerate() {
            w(wdata0 + 4 * i as u64, u32::from_le_bytes(*word))?;
        }
        for op in [0x5aa5, 0x5a5a] {
            w(conf, op)?;
            w(cmd, 2 | (S3_ATTEST_KEY_BLOCK << 2))?;
        }
        for i in 0..8 {
            w(wdata0 + 4 * i, 0)?;
        }
    }
    for &(word, bits) in fuses {
        w(wdata0 + 4 * word as u64, bits)?;
    }
    for op in [0x5aa5, 0x5a5a] {
        w(conf, op)?;
        w(cmd, 2)?;
    }
    for &(word, _) in fuses {
        w(wdata0 + 4 * word as u64, 0)?;
    }
    for op in [0x5a5a, 0x5aa5] {
        w(conf, op)?;
        w(cmd, 1)?;
    }
    Ok(())
}

/// `glass` (W x H, RGBA) turned a quarter to the left into `out` (H x W):
/// the glass's right column becomes the top row.
fn rotate_left(glass: &Surface, out: &mut Vec<u8>) {
    let (w, h) = (glass.width() as usize, glass.height() as usize);
    let src = glass.pixels();
    out.resize(w * h * 4, 0);
    for y in 0..h {
        for x in 0..w {
            // Glass (x, y) lands at (y, w - 1 - x) of the H-wide picture.
            let (nx, ny) = (y, w - 1 - x);
            let d = (ny * h + nx) * 4;
            let s = (y * w + x) * 4;
            out[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
}

/// The UART FIFO's depth (ESP32 TRM v5.9 §13.3.3: 128 bytes).
const FIFO: usize = 128;

/// Stop-gap for rsemu#282 (rsemu's UART does not keep `MEM_RX_STATUS`, so
/// ESP-IDF's driver reads a whole 128-byte FIFO load whenever any byte is
/// in it, and the zeros past the request break the next one): `burst`
/// filled to a whole number of FIFO loads with `ping` requests (Jade
/// answers them at once, `main/wire.c`), whose replies [`is_filler_reply`]
/// recognises and the board drops. A request of `{"id": "p", "method":
/// "ping", "params": h'..'}` is 26 bytes and more, so a load whose last
/// part is shorter takes one more load.
fn fill(burst: &mut Vec<u8>) {
    let mut room = burst.len().next_multiple_of(FIFO) - burst.len();
    if room > 0 && room < 26 {
        room += FIFO;
    }
    while room > 0 {
        // A filler of at most 282 bytes (255 bytes of params), at least 26.
        let take = if room > 282 {
            (room - 26).min(256)
        } else {
            room
        };
        let n = filler(take);
        debug_assert_eq!(n.len(), take);
        burst.extend_from_slice(&n);
        room -= take;
    }
}

/// A `ping` request exactly `len` (26 to 282) bytes long.
fn filler(len: usize) -> Vec<u8> {
    let make = |id: &str, n: usize| {
        Cbor::Map(alloc::vec![
            (Cbor::Text("id".into()), Cbor::Text(id.into())),
            (Cbor::Text("method".into()), Cbor::Text("ping".into())),
            (Cbor::Text("params".into()), Cbor::Bytes(alloc::vec![0; n])),
        ])
        .encode()
    };
    // 25 bytes and a one-byte length header up to 23 bytes of params, a
    // two-byte one from 24: 26..=48, then 51..=282; 49 and 50 by a longer id.
    for id in ["p", "pp", "ppp"] {
        let base = make(id, 0).len();
        for n in [len.saturating_sub(base), len.saturating_sub(base + 1)] {
            let e = make(id, n);
            if e.len() == len {
                return e;
            }
        }
    }
    make("p", 0)
}

/// Whether a reply answers a [`filler`].
fn is_filler_reply(item: &Cbor) -> bool {
    matches!(item.get("id"), Some(Cbor::Text(t)) if t.bytes().all(|b| b == b'p'))
}

/// The save state's board section (`Wallet::save_board`).
const STATE_TAG: &str = "jade/1";

fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

/// A running Jade.
pub struct Jade {
    model: &'static Model,
    board: &'static BoardSpec,
    machine: Machine,
    cores: Vec<Arc<Cpu>>,
    boot: Arc<Boot>,
    panel: PanelScanout,
    surface: Surface,
    /// The picture as the user sees it: the glass turned a quarter to the
    /// left (Jade drives the panel in landscape: `CONFIG_DCS_ADDRESS_MODE_
    /// SWAP_XY_SELECTED` and `MIRROR_X`, `main/Kconfig.projbuild`), RGBA.
    screen: Vec<u8>,
    seen: u64,
    generation: u64,
    keys: Arc<Keys>,
    scene: Option<Arc<Scene>>,
    link: Option<Arc<CharPort>>,
    /// The USB host on a board whose link is its OTG port.
    usb: Option<UsbHost>,
    /// UART0 when it is not the host link (the Plus and Core): what the
    /// firmware printed there lately (a panic's report), for [`Wallet::diag`].
    console: Option<Arc<CharPort>>,
    log: Vec<u8>,
    /// The v1.0 wheel's contact changes still to come: (virtual ns, key,
    /// closed).
    wheel: alloc::collections::VecDeque<(u64, &'static str, bool)>,
    /// What came from the device and the host has not taken.
    rx: Vec<u8>,
    /// Host bytes not yet a whole request (the FIFO stop-gap, [`fill`]).
    tx: Vec<u8>,
    /// Device bytes not yet a whole reply (the FIFO stop-gap).
    from_device: Vec<u8>,
}

impl core::fmt::Debug for Jade {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Jade")
            .field("model", &self.model.id)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl Jade {
    fn build(model: &'static Model, img: &JadeImage, seed: Option<u64>) -> Result<Jade> {
        let board = spec(model)?;
        if img.chip != board.chip {
            return Err(Error::WrongModel);
        }
        if img.board.is_some_and(|b| b != board.board_type) {
            return Err(Error::WrongModel);
        }
        let mut flash = fw::flash(img, board.flash)?;
        let seed_or_default = seed.unwrap_or(DEFAULT_SEED);
        // A production Plus / Core left the factory attested (attest_partition).
        if img.signed && board.chip == Chip::Esp32S3 {
            let rec = attest_partition(seed_or_default);
            let at = S3_ATTEST_PARTITION;
            flash
                .get_mut(at..at + rec.len())
                .ok_or(Error::Unimplemented(
                    "a flash too small for the attestation partition",
                ))?
                .copy_from_slice(&rec);
        }

        let cat = crate::emu::catalog().map_err(rs)?;
        let entry = cat.machine(board.machine).ok_or(Error::Unimplemented(
            "rsemu was built without the ESP32 machines",
        ))?;
        // A release image runs on a production board: each adds its
        // flash-encryption block's stand-in (machines/jade-esp32-production.board,
        // machines/jade-s3-production.board).
        let fragment = match (img.signed, board.chip) {
            (true, Chip::Esp32) => alloc::format!("{}{}", board.fragment, ESP32_PRODUCTION),
            (true, Chip::Esp32S3) => alloc::format!("{}{}", board.fragment, S3_PRODUCTION),
            (false, _) => String::from(board.fragment),
        };
        let source = crate::board::compose_with(entry.source, board.edits, model.id, &fragment)?;

        let captured: Arc<Captured<Cpu>> = Arc::new(Captured::new());
        let kept = Arc::clone(&captured);
        let mut registry = cat.registry().clone();
        let mut classes = cat.classes().clone();
        let mut bindings = cat.bindings().clone();
        // The ESP32 flash's read-address stop-gap (rsemu#287), which
        // `esp32fix::FLASH_EDIT` places on the ESP32 boards.
        esp32fix::install(&mut registry, &mut classes, &mut bindings).map_err(rs)?;
        // The S3's DMA-AES and DMA-SHA (rsemu#317, #318), which
        // `esp32fix::s3dma::EDITS` places on the S3 boards.
        let dma_shims: Arc<Captured<esp32fix::s3dma::Shim>> = Arc::new(Captured::new());
        esp32fix::s3dma::install(&mut registry, &mut classes, &mut bindings, &dma_shims)
            .map_err(rs)?;
        // The S3's SENS, its ADC conversions completing (rsemu#320).
        esp32fix::s3sens::install(&mut registry, &mut classes, &mut bindings).map_err(rs)?;
        bindings.replace("cpu.xtensa", move |props| {
            let cpu = Arc::new(Cpu::from_props(props)?);
            kept.push(&cpu);
            Ok(cpu)
        });
        let boot_slot: Arc<Captured<Boot>> = Arc::new(Captured::new());
        let kept = Arc::clone(&boot_slot);
        bindings.replace("esp32.boot", move |props| {
            let b = Arc::new(Boot::new(props)?);
            kept.push(&b);
            Ok(b)
        });
        let mut options = BuildOptions::new()
            .with_classes(classes)
            .with_bindings(bindings)
            .with_includes(cat.includes());
        options.realize.media.insert("flash", flash);
        if img.signed && board.chip == Chip::Esp32S3 {
            options.realize.media.insert("xts", xts_image());
        }
        let params = &mut options.resolve.params;
        params.push((
            String::from("app-offset"),
            alloc::format!("{:#x}", fw::app_offset(board.chip)),
        ));
        // A release image is built for a production Jade, whose eFuses
        // enable flash encryption and secure boot: its startup checks that
        // they are (ESP-IDF's `esp_flash_encryption_init_checks`). rsemu
        // burns them as data; the flash stays plaintext, as the encrypted
        // flash reads through the cache (docs/wallets/jade.md).
        if img.signed {
            params.push((String::from("flash-encryption"), String::from("true")));
            params.push((String::from("secure-boot"), String::from("true")));
        }
        // The machine seed: the eFuses' MAC and the RNG's stream derive
        // from it (rsemu's `seed` parameter).
        if let Some(s) = seed {
            params.push((String::from("seed"), alloc::format!("{s}")));
        }
        capture::install(&mut options).map_err(rs)?;
        let keys = keys::open(&options.realize.hosts, DEFAULT_KEYPAD_PORT).map_err(rs)?;
        let scene = if board.camera {
            Some(scene::open(&options.realize.hosts, CAMERA).map_err(rs)?)
        } else {
            None
        };
        let (link, usb) = if board.link == "usb" {
            let bus = rsemu_bus::usb::buses::open(&options.realize.hosts, "usb", 1).map_err(rs)?;
            // The CDC data interface (class 0x0A, CDC 1.2 §4.5): its bulk
            // endpoints carry the serial bytes.
            (None, Some(UsbHost::with_class(bus, 0x0A)))
        } else {
            (
                Some(ports::open(&options.realize.hosts, board.link).map_err(rs)?),
                None,
            )
        };
        // UART0, where a board's link is elsewhere: what the firmware
        // prints there (a panic's report).
        let console = if board.link == "console" {
            None
        } else {
            Some(ports::open(&options.realize.hosts, "console").map_err(rs)?)
        };

        let machine =
            rsemu_core::machine::build(model.id, &source, &registry, &options).map_err(rs)?;
        handoff(&machine, board.chip)?;
        for shim in dma_shims.all() {
            if !shim.attach(&machine, shim.target()) {
                return Err(Error::Unimplemented("the S3 machine lacks its AES or SHA"));
            }
        }
        let cores = captured.all();
        // The S3 ROM functions rsemu's model lacks (esp32fix::rom::S3).
        if board.chip == Chip::Esp32S3 {
            esp32fix::rom::install(&cores, esp32fix::rom::S3).map_err(rs)?;
        }
        if img.signed {
            provision(&machine, board.chip, seed_or_default)?;
        }
        let boot = boot_slot
            .all()
            .pop()
            .ok_or(Error::Unimplemented("the machine has no boot stand-in"))?;
        let panel = capture::take(&options.realize.hosts)
            .ok_or(Error::Unimplemented("the board has no panel"))?;
        let info = panel.info();
        let surface = Surface::new(PixelFormat::RGBA8888, info.width, info.height);
        let mut j = Jade {
            model,
            board,
            machine,
            cores,
            boot,
            panel,
            surface,
            screen: Vec::new(),
            seen: u64::MAX,
            generation: 0,
            keys,
            scene,
            link,
            usb,
            console,
            log: Vec::new(),
            wheel: Default::default(),
            rx: Vec::new(),
            tx: Vec::new(),
            from_device: Vec::new(),
        };
        j.refresh();
        Ok(j)
    }

    fn refresh(&mut self) {
        let now = self.panel.frame_counter();
        if now != self.seen {
            self.seen = now;
            self.panel.capture(&mut self.surface);
            rotate_left(&self.surface, &mut self.screen);
            self.generation += 1;
        }
        if let Some(c) = &self.console {
            c.drain_into(&mut self.log);
            if self.log.len() > 4096 {
                let cut = self.log.len() - 4096;
                self.log.drain(..cut);
            }
        }
        if let Some(u) = &mut self.usb {
            self.rx.append(&mut u.received);
        } else if let Some(link) = &self.link
            && self.board.fifo_stopgap
        {
            link.drain_into(&mut self.from_device);
            // Whole replies, the fillers' dropped.
            while let Ok(Some((item, n))) = Cbor::decode(&self.from_device) {
                if !is_filler_reply(&item) {
                    self.rx.extend_from_slice(&self.from_device[..n]);
                }
                self.from_device.drain(..n);
            }
        } else if let Some(link) = &self.link {
            link.drain_into(&mut self.rx);
        }
    }

    /// Core `n` (0 the PRO CPU, 1 the APP CPU), for a debugger: its
    /// registers, and single steps outside the scheduler (bring-up only:
    /// time does not pass for the rest of the board).
    pub fn core(&self, n: usize) -> Option<&Arc<Cpu>> {
        self.cores.get(n)
    }

    /// What the firmware printed on UART0 lately, on a board whose host
    /// link is elsewhere (empty on the v1 boards, where UART0 is the link).
    pub fn console(&self) -> &[u8] {
        &self.log
    }

    /// A debugger's read of a 32-bit word of the SoC's address space (no
    /// side effects). `None` where nothing answers.
    pub fn peek32(&self, addr: u64) -> Option<u32> {
        use rsemu_core::space::MemAttrs;
        use rsemu_core::value::Width;
        let mem = self.machine.space("mem")?;
        mem.read(addr, Width::U32, MemAttrs::DEBUG)
            .ok()
            .map(|v| v as u32)
    }
}

impl Wallet for Jade {
    fn model(&self) -> &'static Model {
        self.model
    }

    fn run_for(&mut self, ns: u64) -> Result<()> {
        // The wheel's contact changes fall where they are due.
        let end = self.machine.now().as_nanos() + ns;
        while let Some(&(at, key, closed)) = self.wheel.front() {
            if at > end {
                break;
            }
            let now = self.machine.now().as_nanos();
            if at > now {
                self.machine
                    .run_for(GlobalTime::from_nanos(at - now))
                    .map_err(rs)?;
            }
            self.keys.press(key, closed);
            self.wheel.pop_front();
        }
        let mut now = self.machine.now().as_nanos();
        if let Some(u) = &mut self.usb {
            // The host's 1 ms frames (USB 2.0 §8.4.3.1).
            while now < end {
                let step = (end - now).min(FRAME_NS);
                self.machine
                    .run_for(GlobalTime::from_nanos(step))
                    .map_err(rs)?;
                u.frame();
                now += step;
            }
            self.refresh();
            return Ok(());
        }
        let r = self
            .machine
            .run_for(GlobalTime::from_nanos(end.saturating_sub(now)))
            .map_err(rs);
        self.refresh();
        r
    }

    fn usb_ready(&self) -> bool {
        self.usb.as_ref().is_none_or(UsbHost::ready)
    }

    fn usb_configuration(&self) -> Vec<u8> {
        self.usb
            .as_ref()
            .map(|u| u.configuration().to_vec())
            .unwrap_or_default()
    }

    fn frame(&self) -> Frame<'_> {
        Frame {
            width: self.surface.height() as u16,
            height: self.surface.width() as u16,
            rgba: &self.screen,
            generation: self.generation,
        }
    }

    fn input(&mut self, ev: InputEvent) {
        let InputEvent::Button { index, down } = ev else {
            return;
        };
        let labels = match self.model.input.first() {
            Some(Input::Buttons(l)) => *l,
            _ => return,
        };
        let Some(name) = labels.get(usize::from(index)) else {
            return;
        };
        // The v1.0's wheel: a press turns it a detent.
        let turn = match *name {
            "wheel-right" => Some(&WHEEL_FORWARD),
            "wheel-left" => Some(&WHEEL_BACK),
            _ => None,
        };
        if let Some(seq) = turn {
            if down {
                let start = self
                    .wheel
                    .back()
                    .map_or(self.machine.now().as_nanos(), |w| w.0);
                for (i, &(key, closed)) in seq.iter().enumerate() {
                    self.wheel
                        .push_back((start + (i as u64 + 1) * WHEEL_STEP_NS, key, closed));
                }
            }
            return;
        }
        if let Some((_, key)) = self.board.keys.iter().find(|(l, _)| l == name) {
            self.keys.press(key, down);
        }
    }

    fn camera(&mut self, image: Option<CameraImage>) -> Result<()> {
        match &self.scene {
            Some(s) => {
                s.show(image.map(CameraImage::into_rsemu));
                Ok(())
            }
            None => Err(Error::Unimplemented("a camera on this board")),
        }
    }

    fn diag(&self) -> String {
        let mut s = String::new();
        for (i, c) in self.cores.iter().enumerate() {
            // EXCCAUSE, EPC1, EXCVADDR and DEPC (Xtensa ISA RM, Table 5-1
            // special register numbers 232, 177, 238, 192).
            let sr = |n| c.sr(n).unwrap_or(0);
            s += &alloc::format!(
                "cpu{i} pc={:#010x} a0={:#010x} sp={:#010x} exccause={} epc1={:#010x} excvaddr={:#010x} depc={:#010x} {}",
                c.pc(),
                c.a(0),
                c.a(1),
                sr(232),
                sr(177),
                sr(238),
                sr(192),
                if c.is_waiting() { "waiti " } else { "" }
            );
        }
        let tail = self.log.rsplit(|&b| b == b'\n').find(|l| !l.is_empty());
        if let Some(line) = tail {
            s += &alloc::format!("console: {:?} ", String::from_utf8_lossy(line));
        }
        if let Some(link) = &self.link {
            let waiting = link.pending_input();
            if waiting > 0 {
                s += &alloc::format!("link: {waiting} bytes not read yet ");
            }
        }
        if let Some(u) = &self.usb {
            s += &u.describe();
        }
        if let Some(e) = self.boot.last_error() {
            s += &alloc::format!("boot: {e} ");
        }
        for d in self.boot.rom_diagnostics().iter().rev().take(3) {
            s += &alloc::format!("rom: {d} ");
        }
        s
    }

    fn entropy(&self) -> Vec<EntropyCount> {
        // rsemu's `esp32.rng` exports no meter yet.
        self.model
            .entropy_sources()
            .map(|_| EntropyCount::default())
            .collect()
    }

    fn usb_take(&mut self) -> Box<[u8]> {
        core::mem::take(&mut self.rx).into_boxed_slice()
    }

    fn usb_send(&mut self, data: &[u8]) {
        if let Some(u) = &mut self.usb {
            for chunk in data.chunks(64) {
                u.outgoing.push(chunk.to_vec());
            }
            return;
        }
        let Some(link) = &self.link else {
            return;
        };
        if !self.board.fifo_stopgap {
            link.feed(data);
            return;
        }
        // Whole requests, each burst filled to whole FIFO loads.
        self.tx.extend_from_slice(data);
        let mut whole = 0;
        while let Ok(Some((_, n))) = Cbor::decode(&self.tx[whole..]) {
            whole += n;
        }
        if whole == 0 && self.tx.len() < 4096 {
            return;
        }
        let whole = if whole == 0 { self.tx.len() } else { whole };
        let mut burst: Vec<u8> = self.tx.drain(..whole).collect();
        fill(&mut burst);
        link.feed(&burst);
    }

    /// The machine: both cores, RAM, the flash with what the firmware
    /// wrote (NVS), the panel, the camera, the keys.
    fn save_board(&self) -> Result<Vec<u8>> {
        crate::wallet::state::board_section(STATE_TAG, &self.machine, |w| match &self.usb {
            Some(u) => u.save(w),
            None => Ok(()),
        })
    }

    fn load_board(&mut self, bytes: &[u8]) -> Result<()> {
        let usb = &mut self.usb;
        crate::wallet::state::load_board_section(
            STATE_TAG,
            bytes,
            &mut self.machine,
            |r| match usb {
                Some(u) => u.load(r),
                None => Ok(()),
            },
        )?;
        self.seen = u64::MAX;
        self.refresh();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fillers_fill_whole_fifo_loads() {
        for len in 1..600 {
            let mut b = alloc::vec![0xa0; len];
            fill(&mut b);
            assert_eq!(b.len() % FIFO, 0, "{len}");
            let mut at = len;
            while at < b.len() {
                let (item, n) = Cbor::decode(&b[at..]).unwrap().unwrap();
                assert!(item.get("method").is_some());
                at += n;
            }
        }
        for len in 26..=282 {
            assert_eq!(filler(len).len(), len);
        }
    }
}
