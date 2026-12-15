//! Every wallet model wltemu knows about, as data.
//!
//! This table is the single place a model is described: the CLI lists it, the
//! web UI renders its picker and device face from it (through
//! [`crate::wasm`]), and the firmware fetchers use [`Model::firmware`] to find
//! images. Adding a model starts here.
//!
//! Hardware facts carry a confidence marker in their text, the same convention
//! as `../coldcard/hw-reference`: a trailing `[?]` means *not yet confirmed
//! against a datasheet, BOM or board*, and must be resolved before the device
//! model that depends on it is written. Unmarked entries are confirmed.

/// Who makes the wallet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vendor {
    /// Coinkite (Coldcard).
    Coinkite,
    /// SatoshiLabs (Trezor).
    SatoshiLabs,
    /// OneKey.
    OneKey,
    /// Foundation Devices (Passport).
    Foundation,
    /// Krux (selfcustody), on third-party K210 boards.
    Krux,
    /// BitBox Swiss, formerly Shift Crypto (BitBox02).
    BitBox,
    /// Crypto Advance (Specter DIY).
    CryptoAdvance,
    /// KeepKey (ShapeShift, now KeepKey LLC).
    KeepKey,
    /// Ledger (Nano S).
    Ledger,
    /// Blockstream (Jade).
    Blockstream,
    /// SeedSigner, built from off-the-shelf Raspberry Pi parts.
    SeedSigner,
    /// LNbits (the "Bowser" hardware wallet), on off-the-shelf ESP32 boards.
    Lnbits,
    /// Cardware Wallet.
    Cardware,
}

impl Vendor {
    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Vendor::Coinkite => "Coinkite",
            Vendor::SatoshiLabs => "SatoshiLabs",
            Vendor::OneKey => "OneKey",
            Vendor::Foundation => "Foundation Devices",
            Vendor::Krux => "Krux",
            Vendor::BitBox => "BitBox Swiss",
            Vendor::CryptoAdvance => "Crypto Advance",
            Vendor::KeepKey => "KeepKey",
            Vendor::Ledger => "Ledger",
            Vendor::Blockstream => "Blockstream",
            Vendor::SeedSigner => "SeedSigner",
            Vendor::Lnbits => "LNbits",
            Vendor::Cardware => "Cardware",
        }
    }

    /// Stable lowercase id.
    pub const fn id(self) -> &'static str {
        match self {
            Vendor::Coinkite => "coinkite",
            Vendor::SatoshiLabs => "satoshilabs",
            Vendor::OneKey => "onekey",
            Vendor::Foundation => "foundation",
            Vendor::Krux => "krux",
            Vendor::BitBox => "bitbox",
            Vendor::CryptoAdvance => "cryptoadvance",
            Vendor::KeepKey => "keepkey",
            Vendor::Ledger => "ledger",
            Vendor::Blockstream => "blockstream",
            Vendor::SeedSigner => "seedsigner",
            Vendor::Lnbits => "lnbits",
            Vendor::Cardware => "cardware",
        }
    }
}

/// One chip on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chip {
    /// Part number, as on the BOM.
    pub part: &'static str,
    /// What the chip does on this board.
    pub role: &'static str,
    /// The chip has a true random number generator the firmware can draw on
    /// (an MCU's RNG peripheral, a secure element's TRNG). Every such chip
    /// gets an entropy indicator in the UI ([`Model::entropy_sources`]).
    pub trng: bool,
}

/// How the panel stores a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 1 bit per pixel (OLED).
    Mono,
    /// 16-bit RGB565 (TFT/LCD).
    Rgb565,
    /// 4 bits of grey per pixel (SSD1322 OLED).
    Gray4,
}

impl PixelFormat {
    /// Stable lowercase id.
    pub const fn id(self) -> &'static str {
        match self {
            PixelFormat::Mono => "mono",
            PixelFormat::Rgb565 => "rgb565",
            PixelFormat::Gray4 => "gray4",
        }
    }
}

/// The screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    /// Controller part.
    pub controller: &'static str,
    /// Width in pixels, as the user sees it.
    pub width: u16,
    /// Height in pixels, as the user sees it.
    pub height: u16,
    /// Pixel format.
    pub format: PixelFormat,
}

/// How the user talks to the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Discrete push buttons, with their labels in panel order.
    Buttons(&'static [&'static str]),
    /// A membrane keypad, with its key labels in row-major order.
    Keypad(&'static [&'static str]),
    /// A full QWERTY keyboard (Coldcard Q1).
    Keyboard,
    /// A capacitive touch panel over the display; the string is the controller.
    Touch(&'static str),
}

/// Where firmware images for this model come from (docs/firmware.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareSource {
    /// <https://github.com/TibaneLabs/coldcard-firmware-archive>: `dir` is the
    /// archive directory, `tag` the board tag a file name must carry
    /// (empty: the untagged Mk2/Mk3 builds).
    ColdcardArchive {
        /// Archive directory (`mk`, `q1`, `edge-mk`, `edge-q1`).
        dir: &'static str,
        /// Board tag in the file name (`mk4`, `q1`, or empty).
        tag: &'static str,
    },
    /// `https://data.trezor.io/firmware/<slug>/releases.json`.
    TrezorData {
        /// The internal model slug (`t1b1`, `t2t1`, ...).
        slug: &'static str,
    },
    /// GitHub releases of `repo`, assets whose name starts with `prefix`.
    /// GitHub's file host sends no CORS header, so the browser downloads
    /// through the `gh-release.tibane.net` proxy, and checks every file
    /// against the SHA-256 GitHub's API lists for it (docs/firmware.md).
    GithubReleases {
        /// What the firmware is called in the UI (`CatCard`, `OneKey`).
        label: &'static str,
        /// `owner/name`.
        repo: &'static str,
        /// Asset name prefix (`classic1s.`, `catcard-mk3-`, ...).
        prefix: &'static str,
    },
    /// The GitHub releases of `keepkey/keepkey-firmware`: the firmware
    /// asset of each `v*` tag, whatever it was named that year
    /// (`firmware.keepkey.bin`, `keepkey_main.bin`, `keepkey.bin`). Only
    /// the 2026 releases carry a GitHub digest; the rest are listed
    /// **unverified**, as Trezor's are (docs/firmware.md, *KeepKey*).
    KeepKeyReleases {
        /// `owner/name`.
        repo: &'static str,
    },
    /// Blockstream's firmware server,
    /// `https://jadefw.blockstream.com/bin/<board>/index.json`: each image
    /// with the SHA-256 of the file as published (`cmphash`, of the
    /// zlib-compressed image) and of the image inflated (`fwhash`).
    JadeFw {
        /// The board directory (`jade`, `jade1.1`, `jade2.0`, `jade2.0c`;
        /// with `dev` appended, the builds for a board without secure boot,
        /// signed with Blockstream's development keys).
        board: &'static str,
    },
}

/// How far the emulation of a model has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// Described here; no board yet.
    Planned,
    /// The board builds and the bootloader runs.
    Boots,
    /// The vendor firmware reaches its UI and can be driven.
    Runs,
    /// Every published firmware version passes the regression suite.
    Verified,
}

impl Status {
    /// Stable lowercase id.
    pub const fn id(self) -> &'static str {
        match self {
            Status::Planned => "planned",
            Status::Boots => "boots",
            Status::Runs => "runs",
            Status::Verified => "verified",
        }
    }
}

/// One wallet model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// Stable id: `<family>-<internal name>`.
    pub id: &'static str,
    /// Maker.
    pub vendor: Vendor,
    /// Marketing name.
    pub name: &'static str,
    /// The vendor's internal name for the hardware (`mk4`, `T2T1`, ...).
    pub internal: &'static str,
    /// Year of release.
    pub year: u16,
    /// The application MCU.
    pub mcu: Chip,
    /// Secure elements and other security chips, possibly none.
    pub secure: &'static [Chip],
    /// Every other chip the emulation has to model.
    pub other: &'static [Chip],
    /// The screen.
    pub display: Display,
    /// The input devices.
    pub input: &'static [Input],
    /// Where firmware comes from: the vendor's own first, then other
    /// firmware for the same hardware (CatCard on the Coldcard boards).
    pub firmware: &'static [FirmwareSource],
    /// Emulation status.
    pub status: Status,
}

/// CatCard (`TibaneLabs/catcard`), our own MIT firmware for Coldcard
/// hardware: `catcard-{board}[-bitcoin][-games]-{version}.dfu`.
const fn catcard(prefix: &'static str) -> FirmwareSource {
    FirmwareSource::GithubReleases {
        label: "CatCard",
        repo: "TibaneLabs/catcard",
        prefix,
    }
}

const COLDCARD_KEYPAD: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8", "9", "x", "0", "ok"];
const ATECC608: Chip = Chip {
    part: "ATECC608A",
    role: "SE1: PIN attempt counter, pairing secret, key slots",
    trng: true,
};
// The Mk2's SE1 (hw-reference secure-elements.md, "ATECC508A key-slot map").
const ATECC508: Chip = Chip {
    part: "ATECC508A",
    role: "SE1: PIN attempt counter, pairing secret, key slots",
    trng: true,
};
// Mk4 and Q1: ATECC608B; Mk5: 608B or 608C by BOM (hw-reference
// secure-elements.md). The Mk5 board fits the 608B; rsemu has the 608C too
// since 0.0.25, which a Mk5 variant could fit.
const ATECC608B: Chip = Chip {
    part: "ATECC608B",
    role: "SE1: PIN attempt counter, pairing secret, key slots",
    trng: true,
};
const DS28C36B: Chip = Chip {
    part: "DS28C36B",
    role: "SE2: trick-PIN slots, second half of the seed key",
    trng: true,
};
const SSD1306: Display = Display {
    controller: "SSD1306",
    width: 128,
    height: 64,
    format: PixelFormat::Mono,
};

/// The K210 every Krux board is built on.
const K210: Chip = Chip {
    part: "Kendryte K210",
    role: "dual RV64GC @ 400 MHz, 8 MiB SRAM, KPU",
    trng: false,
};
const K210_NOR: Chip = Chip {
    part: "16 MiB SPI NOR",
    role: "Kboot, MaixPy, the filesystem, on SPI3",
    trng: false,
};
/// Krux's releases: one zip carries every board's kboot package.
const KRUX_RELEASES: &[FirmwareSource] = &[FirmwareSource::GithubReleases {
    label: "Krux",
    repo: "selfcustody/krux",
    prefix: "krux-v*.zip",
}];

/// The catalog, in the order the UI lists it.
pub static MODELS: &[Model] = &[
    // ---- Coinkite Coldcard ------------------------------------------------
    // Sources: ../coldcard/hw-reference/platform.md (BOM-confirmed MCUs), gpio.md,
    // display.md, secure-elements.md. The Mk2 follows the Mk3, which is the
    // UI's default.
    Model {
        id: "coldcard-mk3",
        vendor: Vendor::Coinkite,
        name: "Coldcard Mk3",
        internal: "mk3",
        year: 2019,
        mcu: Chip {
            part: "STM32L496RGT6",
            role: "Cortex-M4F @ 80 MHz, 1 MiB flash, 320 KiB SRAM",
            trng: true,
        },
        secure: &[ATECC608],
        other: &[
            // Macronix MX25L8006E, 8 Mbit (hw-reference storage.md, from the
            // BOM; its datasheet in hw-reference/datasheets).
            Chip {
                part: "MX25L8006E SPI NOR flash",
                role: "settings, PSBT scratch and firmware staging",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "removable storage on SDMMC1",
                trng: false,
            },
        ],
        display: SSD1306,
        input: &[Input::Keypad(COLDCARD_KEYPAD)],
        firmware: &[
            FirmwareSource::ColdcardArchive { dir: "mk", tag: "" },
            catcard("catcard-mk3-"),
        ],
        status: Status::Runs,
    },
    // The Mk2: the Mk3 board on an older MCU with the ATECC508A
    // (generations-mk2-q-mk5.md, "Mk2 — the 508A generation", inferred
    // there). The MCU is the Mk1's STM32L475RG by that document's account of
    // the Mk1 board file and its "~128 KB RAM, non-L496" for the Mk2 [?]; no
    // Mk2 BOM is in the clean-room material. Its releases are the untagged
    // ones, whose header's `hw_compat` names it (firmware-signing.md: 0x06 =
    // mk2|mk3, 0x00 = any): every fetchable one, 3.0.6 to 4.2.0.
    Model {
        id: "coldcard-mk2",
        vendor: Vendor::Coinkite,
        name: "Coldcard Mk2",
        internal: "mk2",
        // Between the Mk1 (2018) and the Mk3 (2019) [?].
        year: 2018,
        mcu: Chip {
            part: "STM32L475RG",
            role: "Cortex-M4F, 1 MiB flash, 128 KiB SRAM; the part [?]",
            trng: true,
        },
        secure: &[ATECC508],
        other: &[
            // The Mk3's part [?]: SPI NOR is on every board up to the Mk3
            // (gpio.md, storage.md); the Mk1's is on the same SPI2 pins.
            Chip {
                part: "MX25L8006E SPI NOR flash",
                role: "settings, PSBT scratch and firmware staging; the part [?]",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "removable storage on SDMMC1",
                trng: false,
            },
        ],
        display: SSD1306,
        input: &[Input::Keypad(COLDCARD_KEYPAD)],
        firmware: &[FirmwareSource::ColdcardArchive { dir: "mk", tag: "" }],
        // The board builds and the releases' bootloader runs, but it is the
        // Mk3's, and stops at `#fwf` on the 508A: no fetchable image carries
        // a Mk2's own (docs/wallets/coldcard.md, "Mk2").
        status: Status::Boots,
    },
    Model {
        id: "coldcard-mk4",
        vendor: Vendor::Coinkite,
        name: "Coldcard Mk4",
        internal: "mk4",
        year: 2022,
        mcu: Chip {
            part: "STM32L4S5VIT6",
            role: "Cortex-M4F @ 120 MHz, 2 MiB flash, 640 KiB SRAM",
            trng: true,
        },
        secure: &[ATECC608B, DS28C36B],
        other: &[
            Chip {
                part: "ESP-PSRAM64H, 8 MiB QSPI PSRAM",
                role: "on OCTOSPI1, settings and PSBT staging",
                trng: false,
            },
            Chip {
                part: "ST25DV64KC",
                role: "NFC tag on I2C",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "removable storage on SDMMC1",
                trng: false,
            },
        ],
        display: SSD1306,
        input: &[Input::Keypad(COLDCARD_KEYPAD)],
        firmware: &[
            FirmwareSource::ColdcardArchive {
                dir: "mk",
                tag: "mk4",
            },
            catcard("catcard-mk4-mk5-"),
        ],
        status: Status::Runs,
    },
    Model {
        id: "coldcard-mk5",
        vendor: Vendor::Coinkite,
        name: "Coldcard Mk5",
        internal: "mk5",
        year: 2025,
        mcu: Chip {
            part: "STM32L4S5VIT6",
            role: "Cortex-M4F @ 120 MHz; the Mk4 board, STRAP_MK5 (PE0) low",
            trng: true,
        },
        secure: &[ATECC608B, DS28C36B],
        other: &[
            Chip {
                part: "ESP-PSRAM64H, 8 MiB QSPI PSRAM",
                role: "on OCTOSPI1",
                trng: false,
            },
            Chip {
                part: "ST25DV64KC",
                role: "NFC tag on I2C",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "removable storage on SDMMC1",
                trng: false,
            },
        ],
        display: SSD1306,
        input: &[Input::Keypad(COLDCARD_KEYPAD)],
        firmware: &[
            FirmwareSource::ColdcardArchive {
                dir: "mk",
                tag: "mk4",
            },
            catcard("catcard-mk4-mk5-"),
        ],
        status: Status::Runs,
    },
    Model {
        id: "coldcard-q1",
        vendor: Vendor::Coinkite,
        name: "Coldcard Q",
        internal: "q1",
        year: 2024,
        mcu: Chip {
            part: "STM32L4S5VIT6",
            role: "Cortex-M4F @ 120 MHz, 2 MiB flash, 640 KiB SRAM",
            trng: true,
        },
        secure: &[ATECC608B, DS28C36B],
        other: &[
            Chip {
                part: "STM32C011F4",
                role: "display GPU co-processor on I2C",
                trng: false,
            },
            Chip {
                // Part number unknown (hw-reference qr.md §10): modelled at
                // the level of its serial protocol (wallet/coldcard/qr.rs).
                part: "QR scanner module (part unknown)",
                role: "decoded-barcode reader on USART2; protocol-level model",
                trng: false,
            },
            Chip {
                part: "ESP-PSRAM64H, 8 MiB QSPI PSRAM",
                role: "on OCTOSPI1",
                trng: false,
            },
            Chip {
                part: "ST25DV64KC",
                role: "NFC tag on I2C",
                trng: false,
            },
            Chip {
                part: "microSD x2",
                role: "removable storage",
                trng: false,
            },
            Chip {
                part: "battery / power path",
                role: "AAA cells or USB; level sense on ADC",
                trng: false,
            },
        ],
        display: Display {
            controller: "ST7789",
            width: 320,
            height: 240,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Keyboard],
        firmware: &[
            FirmwareSource::ColdcardArchive {
                dir: "q1",
                tag: "q1",
            },
            catcard("catcard-q1-"),
        ],
        status: Status::Runs,
    },
    // ---- SatoshiLabs Trezor -----------------------------------------------
    // Every hardware fact below is pending a datasheet/teardown source in
    // docs/wallets/trezor.md; the internal names and firmware slugs are
    // confirmed against data.trezor.io.
    Model {
        id: "trezor-t1b1",
        vendor: Vendor::SatoshiLabs,
        name: "Trezor Model One",
        internal: "T1B1",
        year: 2014,
        // 1 MiB of flash in use and the 120 MHz PLL setup are observed
        // (docs/wallets/trezor.md); the marking (RET6, later RGT6) is from a
        // third-party dev-kit page, not yet confirmed by a board photo.
        mcu: Chip {
            part: "STM32F205RET6/RGT6 [?]",
            role: "Cortex-M3 @ 120 MHz",
            trng: true,
        },
        secure: &[],
        other: &[],
        // The SSD1306 command set over 4-wire SPI: observed (every stock
        // bootloader and firmware drives rsemu's SSD1306 model correctly).
        display: Display {
            controller: "SSD1306",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        // Left on PC5, right on PC2 (docs/wallets/trezor.md).
        input: &[Input::Buttons(&["left", "right"])],
        firmware: &[FirmwareSource::TrezorData { slug: "t1b1" }],
        status: Status::Runs,
    },
    Model {
        id: "trezor-t2t1",
        vendor: Vendor::SatoshiLabs,
        name: "Trezor Model T",
        internal: "T2T1",
        year: 2018,
        mcu: Chip {
            part: "STM32F427VI [?]",
            role: "Cortex-M4F @ 168 MHz",
            trng: true,
        },
        secure: &[],
        other: &[Chip {
            part: "microSD",
            role: "SD protect",
            trng: false,
        }],
        display: Display {
            controller: "ST7789V [?]",
            width: 240,
            height: 240,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Touch("FT6206 [?]")],
        firmware: &[FirmwareSource::TrezorData { slug: "t2t1" }],
        status: Status::Runs,
    },
    Model {
        id: "trezor-t2b1",
        vendor: Vendor::SatoshiLabs,
        name: "Trezor Safe 3 (rev. A)",
        internal: "T2B1",
        year: 2023,
        // An F42x/F43x (CCM RAM, SPI4, OTG HS, 180 MHz programmed): the
        // images run on rsemu's STM32F427 with the Model T's flash layout;
        // the exact part is not read off a board (docs/wallets/trezor.md).
        mcu: Chip {
            part: "STM32F427 [?]",
            role: "Cortex-M4F @ 180 MHz",
            trng: true,
        },
        // Addressed at 0x30 on I2C2 (observed); the part is not confirmed.
        secure: &[Chip {
            part: "OPTIGA Trust M [?]",
            role: "PIN-gated secret, attestation",
            trng: true,
        }],
        other: &[],
        // On SPI4, the SSD1306 command set (observed).
        display: Display {
            controller: "SSD1306-class OLED [?]",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Buttons(&["left", "right"])],
        firmware: &[FirmwareSource::TrezorData { slug: "t2b1" }],
        // On its stock bootloader the firmware reaches its UI and USB, and
        // the native scenarios run (docs/wallets/trezor.md).
        status: Status::Runs,
    },
    Model {
        id: "trezor-t3b1",
        vendor: Vendor::SatoshiLabs,
        name: "Trezor Safe 3 (rev. B)",
        internal: "T3B1",
        year: 2024,
        // An STM32U5 with the crypto blocks (the images use HASH and SAES,
        // which the U575 lacks), TrustZone on, 2 MiB of flash in use; the
        // exact part is not read off a board (docs/wallets/trezor.md).
        mcu: Chip {
            part: "STM32U585 [?]",
            role: "Cortex-M33 with TrustZone @ 160 MHz",
            trng: true,
        },
        // Addressed at 0x30 on I2C1 (observed); the part is not confirmed.
        secure: &[Chip {
            part: "OPTIGA Trust M [?]",
            role: "PIN-gated secret, attestation",
            trng: true,
        }],
        other: &[],
        // On SPI1, written a 128-byte page at a time (observed).
        display: Display {
            controller: "SSD1306-class OLED [?]",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Buttons(&["left", "right"])],
        firmware: &[FirmwareSource::TrezorData { slug: "t3b1" }],
        // On its stock bootloader the firmware reaches its UI and USB, and
        // the native scenarios run (docs/wallets/trezor.md).
        status: Status::Runs,
    },
    Model {
        id: "trezor-t3t1",
        vendor: Vendor::SatoshiLabs,
        name: "Trezor Safe 5",
        internal: "T3T1",
        year: 2024,
        // As the Safe 3 rev. B's (docs/wallets/trezor.md).
        mcu: Chip {
            part: "STM32U585 [?]",
            role: "Cortex-M33 with TrustZone @ 160 MHz",
            trng: true,
        },
        // Addressed at 0x30 on I2C3 (observed); the part is not confirmed.
        secure: &[Chip {
            part: "OPTIGA Trust M [?]",
            role: "PIN-gated secret, attestation",
            trng: true,
        }],
        other: &[
            // I2C2 is set up for a part not yet seen (docs/wallets/trezor.md).
            Chip {
                part: "haptic driver [?]",
                role: "vibration feedback",
                trng: false,
            },
            // The firmware handles SDMMC1's interrupt; no slot is confirmed.
            Chip {
                part: "microSD [?]",
                role: "SD protect",
                trng: false,
            },
        ],
        // On the FSMC like the Model T's; the firmware's set-up is an
        // ST7789's (observed), the part is not confirmed.
        display: Display {
            controller: "ST7789V-class [?]",
            width: 240,
            height: 240,
            format: PixelFormat::Rgb565,
        },
        // Addressed at 0x38 on I2C1, as the Model T's (observed).
        input: &[Input::Touch("FT6x06-class [?]")],
        firmware: &[FirmwareSource::TrezorData { slug: "t3t1" }],
        // On its stock bootloader the firmware reaches its UI and USB, and
        // the native scenarios run (docs/wallets/trezor.md).
        status: Status::Runs,
    },
    Model {
        id: "trezor-t3w1",
        vendor: Vendor::SatoshiLabs,
        name: "Trezor Safe 7",
        internal: "T3W1",
        year: 2025,
        // A 4 MiB STM32U5 with SRAM5, the LTDC, DSI, GFXMMU and JPEG: the
        // images' stacks and addresses (docs/wallets/trezor.md, *Safe 7*).
        mcu: Chip {
            part: "STM32U5G9-class [?]",
            role: "Cortex-M33 with TrustZone",
            trng: true,
        },
        secure: &[
            Chip {
                part: "OPTIGA Trust M [?]",
                role: "PIN-gated secret, attestation",
                trng: true,
            },
            Chip {
                part: "TROPIC01 [?]",
                role: "open-architecture secure element",
                trng: true,
            },
        ],
        other: &[
            // Its application runs, the one the firmware carries, on
            // rsemu's nRF52832 on the U5's board; its bootloader (MCUboot,
            // not published) is a stand-in for its hand-over
            // (src/wallet/trezor/ble.rs).
            Chip {
                part: "nRF52832 [?]",
                role: "Bluetooth LE co-processor",
                trng: true,
            },
            Chip {
                part: "battery / charger [?]",
                role: "Li-ion with wireless charging",
                trng: false,
            },
        ],
        display: Display {
            // From the DSI init sequence firmware 2.13.1 sends (its
            // Command2 bank selects, LNESET = 520 lines).
            controller: "ST7701S-class TFT on MIPI DSI [?]",
            width: 380,
            height: 520,
            format: PixelFormat::Rgb565,
        },
        // The power button on PE5 (from the bootloader's code); the touch
        // controller answers FocalTech's registers at 0x38 on I2C5.
        input: &[
            Input::Touch("FocalTech-class capacitive [?]"),
            Input::Buttons(&["power"]),
        ],
        firmware: &[FirmwareSource::TrezorData { slug: "t3w1" }],
        // Every published release on the bootloader it names reaches its
        // home screen, with the BLE part authenticated and the TROPIC01's
        // session open, and its device menu is driven by touch
        // (scenarios/trezor-t3w1/first-screen.wlt), and suspends and wakes
        // through its bootloader (suspend.wlt). It enumerates on USB, but
        // speaks only the Trezor Host Protocol (THP), which wltemu's host
        // does not yet, so no wire-protocol scenario runs
        // (docs/wallets/trezor.md, *Safe 7: round 10*).
        status: Status::Runs,
    },
    // ---- OneKey ------------------------------------------------------------
    // Open-source firmware under Trezor's licences: the repos' LICENSE.md is
    // Trezor's monorepo text (GPL-3.0 for `core`, `storage` and the rest,
    // LGPL-3.0 for `legacy`; docs/wallets/onekey.md, *Licence*), so the
    // source is off limits like Trezor's (CLAUDE.md). The
    // MCUs are established black-box from the images (vector-table length,
    // initial stack, link address, code size; docs/wallets/onekey.md) and by
    // running them; the rest is pending a source. The release repos and asset
    // prefixes are confirmed. The secure element runs its own vendor-encrypted
    // application (`thd89_app_*.enc`), so it is modelled at its protocol.
    Model {
        id: "onekey-classic1s",
        vendor: Vendor::OneKey,
        name: "OneKey Classic 1S",
        internal: "classic1s",
        year: 2023,
        mcu: Chip {
            part: "STM32F427 (F42x/F43x-class)",
            role: "Cortex-M4F",
            trng: true,
        },
        // The SE's application (OneKey's, encrypted) cannot run: `onekey.thd89`
        // is a protocol-level stand-in for it (src/wallet/onekey/se1s.rs):
        // its ECDH session, the encrypted and MAC'd envelope, and the wallet
        // commands the application uses (storage, PIN, mnemonic, BIP-32
        // derivation, signing), with keys the emulator mints.
        secure: &[Chip {
            part: "THD89 [?] (application: protocol-level stand-in)",
            role: "secure element: seed, PIN, derivation and signing",
            trng: true,
        }],
        other: &[Chip {
            part: "BLE module [?]",
            role: "Bluetooth LE",
            trng: false,
        }],
        display: Display {
            controller: "SSD1306-compatible [?]",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Buttons(&["up", "down", "back", "ok"])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "OneKey",
            repo: "OneKeyHQ/firmware-classic1s",
            prefix: "classic1s.",
        }],
        status: Status::Runs,
    },
    // The Classic 1S without its battery (OneKey's product page: "No
    // Battery", "Powered via USB-C"; Bluetooth listed as on the 1S, which
    // some retailers dispute). It runs the 1S's images, which tell the two
    // apart by the BLE co-processor's hardware version: 984 is a Pure
    // (*from the image's code*: its name, "pure" in Features, no battery in
    // the status bar; docs/wallets/onekey.md, *Classic 1S Pure*). So the
    // 1S's board with that one parameter (src/wallet/onekey.rs).
    Model {
        id: "onekey-classic1s-pure",
        vendor: Vendor::OneKey,
        name: "OneKey Classic 1S Pure",
        // What the firmware's Features call it beside "classic1s".
        internal: "pure",
        // The first release that names it, 3.11.0, was built 2025-03-18 (its
        // file name's `0318`); earlier ones do not know it.
        year: 2025,
        mcu: Chip {
            part: "STM32F427 (F42x/F43x-class)",
            role: "Cortex-M4F",
            trng: true,
        },
        secure: &[Chip {
            part: "THD89 [?] (application: protocol-level stand-in)",
            role: "secure element: seed, PIN, derivation and signing",
            trng: true,
        }],
        other: &[Chip {
            part: "BLE module [?] (hardware version 984)",
            role: "Bluetooth LE; no battery to report",
            trng: false,
        }],
        display: Display {
            controller: "SSD1306-compatible [?]",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Buttons(&["up", "down", "back", "ok"])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "OneKey",
            repo: "OneKeyHQ/firmware-classic1s",
            prefix: "classic1s.",
        }],
        status: Status::Runs,
    },
    Model {
        id: "onekey-classic",
        vendor: Vendor::OneKey,
        name: "OneKey Classic",
        internal: "classic",
        year: 2021,
        mcu: Chip {
            part: "STM32F205 (1 MiB)",
            role: "Cortex-M3",
            trng: true,
        },
        secure: &[Chip {
            part: "SE [?]",
            role: "secure element",
            trng: true,
        }],
        other: &[Chip {
            part: "BLE module [?]",
            role: "Bluetooth LE",
            trng: false,
        }],
        display: Display {
            controller: "SSD1306-compatible",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Buttons(&["up", "down", "back", "ok"])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "OneKey",
            repo: "OneKeyHQ/firmware",
            prefix: "classic.",
        }],
        // The scenarios run on every 3.x release (docs/wallets/onekey.md).
        status: Status::Runs,
    },
    // No board yet: what is known is black-box, from the published images
    // (`mini.*` and `mini-boot.2.0.0` in OneKeyHQ/firmware). Their header
    // magic is `MINI`; the vector table is 16 + 81 entries (the F2's,
    // RM0033 Table 25; an F405 has 82) with the stack at 0x2001FFF8; the
    // constants name SPI1-3, USART1, TIM2/3, OTG FS/HS and CRYP, and no
    // I2C: so its SE is not the Classic's I2C THD89. Its screen, its SE's
    // part and protocol, and its buttons (the Classic's four here [?]) are not known (docs/wallets/
    // onekey.md, *OneKey Mini*).
    Model {
        id: "onekey-mini",
        vendor: Vendor::OneKey,
        name: "OneKey Mini",
        internal: "mini",
        year: 2022,
        mcu: Chip {
            part: "STM32F2-class [?] (a vendor listing says STM32F405RGT6)",
            role: "Cortex-M3/M4",
            trng: true,
        },
        secure: &[Chip {
            part: "SE on SPI [?]",
            role: "secure element: seed, PIN, signing",
            trng: true,
        }],
        other: &[],
        display: Display {
            controller: "1.44-inch IPS TFT [?]",
            width: 128,
            height: 128,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Buttons(&["up", "down", "back", "ok"])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "OneKey",
            repo: "OneKeyHQ/firmware",
            prefix: "mini.",
        }],
        status: Status::Planned,
    },
    Model {
        id: "onekey-touch",
        vendor: Vendor::OneKey,
        name: "OneKey Touch",
        internal: "touch",
        year: 2022,
        mcu: Chip {
            part: "STM32H747 (M7 side; DSI host, no CRYP/HASH used) [?]",
            role: "Cortex-M7",
            trng: true,
        },
        secure: &[Chip {
            part: "ATECC608-class on a single wire, PD13 [?]",
            role: "secure element",
            trng: true,
        }],
        other: &[
            Chip {
                part: "nRF52 [?]",
                role: "Bluetooth LE",
                trng: true,
            },
            Chip {
                part: "eMMC, 8 GiB [?]",
                role: "two FAT32 volumes: OneKey's resource package (fonts, pictures) and the user's data; the factory image is a stand-in, built from the published package",
                trng: false,
            },
            Chip {
                part: "MDMA and JPEG codec (in the MCU)",
                role: "the application's JPEG decoding (wallpapers, icons): rsemu's st.mdma and st.jpeg",
                trng: false,
            },
        ],
        display: Display {
            controller: "TFT [?]",
            width: 480,
            height: 800,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Touch(
            "CST3xx-class capacitive, I2C 0x1A [?] (I2C1 from 2022-09-10 on, I2C2 before)",
        )],
        firmware: &[FirmwareSource::GithubReleases {
            label: "OneKey",
            repo: "OneKeyHQ/firmware",
            prefix: "touch.",
        }],
        status: Status::Runs,
    },
    Model {
        id: "onekey-pro",
        vendor: Vendor::OneKey,
        name: "OneKey Pro",
        internal: "pro",
        year: 2024,
        mcu: Chip {
            part: "STM32H747 (M7 side; DSI host, no CRYP/HASH used) [?]",
            role: "Cortex-M7",
            trng: true,
        },
        // Four THD89s on I2C4 (0x10-0x13, named in the images' asserts).
        // Their applet is published only encrypted: `onekey.thd89`
        // (variant `pro`) is a protocol-level stand-in
        // (src/wallet/onekey/sepro.rs), and so is the co-processor
        // (`onekey.ble`, variant `pro`, src/wallet/onekey/blepro.rs).
        secure: &[Chip {
            part: "4 x THD89 (I2C4 0x10-0x13; protocol-level stand-in)",
            role: "secure elements: seed, PIN, signing (0x10), fingerprint templates (0x13)",
            trng: true,
        }],
        other: &[
            Chip {
                part: "nRF52 [?] (UART4; protocol-level stand-in)",
                role: "Bluetooth LE, battery and charger reports",
                trng: true,
            },
            Chip {
                part: "GalaxyCore GC2145 (I2C4 0x3C, DCMI)",
                role: "camera (QR codes)",
                trng: false,
            },
            Chip {
                part: "fingerprint sensor [?]",
                role: "unlock",
                trng: false,
            },
            Chip {
                part: "battery / charger [?]",
                role: "Li-ion, wireless charging",
                trng: false,
            },
            // The application reads its USB Interrupt Status through
            // OTG_HS_GPVNDCTL before it connects (docs/wallets/onekey.md,
            // *Pro: USB*); rsemu's usb.dwc2 models the PHY behind it.
            Chip {
                part: "ULPI USB PHY, USB3300-class [?] (OTG_HS)",
                role: "USB high-speed transceiver; cable detection (SessValid)",
                trng: false,
            },
        ],
        display: Display {
            controller: "TFT [?]",
            width: 480,
            height: 800,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Touch("Goodix GT911-class, I2C1 0x5D")],
        firmware: &[FirmwareSource::GithubReleases {
            label: "OneKey",
            repo: "OneKeyHQ/firmware-pro",
            prefix: "pro.",
        }],
        status: Status::Runs,
    },
    // ---- Foundation Devices Passport -------------------------------------
    // The firmware derives from Coldcard's (MIT + Commons Clause) and is
    // partly GPL: never read (CLAUDE.md). The hardware is from Foundation's
    // own hardware repository (Foundation-Devices/passport-electronics, main
    // board E1: schematic, ODB++ netlist and production BOM), which says
    // "Passport v1"; that E1 is the board shipped as the Founder's Edition
    // is inferred [?]. docs/wallets/passport.md.
    Model {
        id: "passport-founders",
        vendor: Vendor::Foundation,
        name: "Passport Founder's Edition",
        internal: "founders",
        year: 2021,
        mcu: Chip {
            part: "STM32H753VIT6",
            role: "Cortex-M7 @ 480 MHz, 2 MiB flash, 1 MiB SRAM, CRYP and HASH",
            trng: true,
        },
        secure: &[Chip {
            part: "ATECC608A",
            role: "secure element on a single-wire line (PA0)",
            trng: true,
        }],
        other: &[
            Chip {
                part: "ADP5587",
                role: "keypad controller on I2C2, every key a GPI",
                trng: false,
            },
            Chip {
                part: "OVM7690",
                role: "camera on the DCMI, SCCB on I2C1",
                trng: false,
            },
            Chip {
                part: "MX25V1635F",
                role: "16 Mbit SPI NOR on SPI4",
                trng: false,
            },
            Chip {
                part: "avalanche noise source",
                role: "two noise channels on ADC1/2 (PC0, PC1)",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "removable storage on SDMMC1",
                trng: false,
            },
        ],
        display: Display {
            controller: "Sharp LS018B7DH02 [?]",
            width: 230,
            height: 303,
            format: PixelFormat::Mono,
        },
        // In the order the ADP5587 pins are listed in machines/passport-
        // founders.board. Labels of the navigation keys and of the bottom-
        // right key are inferred from their position on the board [?].
        input: &[Input::Keypad(&[
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "up", "down", "left", "right",
            "back", "select", "fn", "power",
        ])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "Passport",
            repo: "Foundation-Devices/passport2",
            prefix: "v*-founders-passport.bin",
        }],
        // The firmware runs (direct boot, a bootloader stand-in) to its UI
        // and is driven on its keypad: scenarios/passport/,
        // docs/wallets/passport.md.
        status: Status::Runs,
    },
    // The Passport of 2022 on ("Batch 2"): the same MCU, secure element,
    // keypad controller and camera as the Founder's Edition, around a colour
    // IPS LCD, a Li-ion cell with a charger and a fuel gauge, and USB-C for
    // power. Hardware from Foundation's own repository for it
    // (Foundation-Devices/passport2-hardware, main board A5: schematic, ODB++
    // netlist, BOM). docs/wallets/passport.md, *Passport (Batch 2)*.
    Model {
        id: "passport-batch2",
        vendor: Vendor::Foundation,
        name: "Passport (Batch 2)",
        internal: "batch2",
        year: 2022,
        mcu: Chip {
            part: "STM32H753VIT6",
            role: "Cortex-M7 @ 480 MHz, 2 MiB flash, 1 MiB SRAM, CRYP and HASH",
            trng: true,
        },
        secure: &[Chip {
            part: "ATECC608A",
            role: "secure element on a single-wire line (PA0)",
            trng: true,
        }],
        other: &[
            Chip {
                part: "ADP5587",
                role: "keypad controller on I2C2, every key a GPI",
                trng: false,
            },
            Chip {
                part: "OVM7690",
                role: "camera on the DCMI, SCCB on I2C1",
                trng: false,
            },
            Chip {
                part: "W25Q64JV",
                role: "64 Mbit SPI NOR on SPI4",
                trng: false,
            },
            Chip {
                part: "avalanche noise source",
                role: "two noise channels on ADC1/2 (PC0, PC1)",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "removable storage on SDMMC1",
                trng: false,
            },
            Chip {
                part: "BQ27520-G4",
                role: "fuel gauge on I2C2",
                trng: false,
            },
            Chip {
                part: "BQ25050",
                role: "Li-ion charger from USB-C (power only)",
                trng: false,
            },
            Chip {
                part: "CAT24C04",
                role: "4 Kbit EEPROM on I2C2",
                trng: false,
            },
        ],
        display: Display {
            controller: "ST7789 [?] (2\" IPS)",
            width: 240,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        // The Founder's labels, each on the pin the firmware's own key table
        // gives that key (from the image's code; the netlist's key names do
        // not match the Founder's); machines/passport-batch2.board.
        input: &[Input::Keypad(&[
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "up", "down", "left", "right",
            "back", "select", "fn", "power",
        ])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "Passport",
            repo: "Foundation-Devices/passport2",
            prefix: "v*-passport.bin!-founders-",
        }],
        // The firmware runs (direct boot through a bootloader stand-in that
        // wakes the LCD) to its UI and is driven on its keypad:
        // scenarios/passport-batch2/, docs/wallets/passport.md.
        status: Status::Runs,
    },
    // ---- Krux (selfcustody) ------------------------------------------------
    // MIT/Apache-2.0 firmware (MaixPy with Krux frozen in) for Kendryte K210
    // boards made by others. One release zip carries every board's kboot
    // package. docs/wallets/krux.md.
    // The boards after the Amigo: their `year` is the year Krux first
    // supported them (its CHANGELOG and parts page) where the maker's
    // launch year was not to hand [?]; the Dock and the Cube are Sipeed's.
    Model {
        id: "krux-m5stickv",
        vendor: Vendor::Krux,
        name: "Krux on M5StickV",
        internal: "m5stickv",
        year: 2019,
        mcu: Chip {
            part: "Kendryte K210",
            role: "dual RV64GC @ 400 MHz, 8 MiB SRAM, KPU",
            trng: false,
        },
        secure: &[],
        other: &[
            Chip {
                part: "AXP192",
                role: "power management on I2C0, the power key",
                trng: false,
            },
            Chip {
                part: "OV7740",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            Chip {
                part: "16 MiB SPI NOR",
                role: "Kboot, MaixPy, the filesystem, on SPI3",
                trng: false,
            },
        ],
        display: Display {
            controller: "ST7789",
            width: 135,
            height: 240,
            format: PixelFormat::Rgb565,
        },
        // A (front, IO36), B (side, IO37), the AXP192's power key.
        input: &[Input::Buttons(&["a", "b", "power"])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "Krux",
            repo: "selfcustody/krux",
            prefix: "krux-v*.zip",
        }],
        // The real boot chain (boot ROM, Kboot, MaixPy) to Krux's UI; the
        // scenarios in scenarios/krux/ run. docs/wallets/krux.md.
        status: Status::Runs,
    },
    Model {
        id: "krux-amigo",
        vendor: Vendor::Krux,
        name: "Krux on Maix Amigo",
        internal: "amigo",
        year: 2020,
        mcu: Chip {
            part: "Kendryte K210",
            role: "dual RV64GC @ 400 MHz, 8 MiB SRAM, KPU",
            trng: false,
        },
        secure: &[],
        other: &[
            Chip {
                part: "AXP173",
                role: "power management on I2C0",
                trng: false,
            },
            Chip {
                part: "OV7740",
                role: "rear camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            Chip {
                part: "16 MiB SPI NOR",
                role: "Kboot, MaixPy, the filesystem, on SPI3",
                trng: false,
            },
        ],
        // 3.5" IPS, 320 x 480 of glass on SPI0's 8-bit MCU bus; Krux draws
        // it in portrait.
        display: Display {
            controller: "ILI9486",
            width: 320,
            height: 480,
            format: PixelFormat::Rgb565,
        },
        // A (enter, IO16), B (next, IO20), C (back, IO23); the FT6x36 at
        // 0x38 on I2C0 over the glass (Krux's `maixpy_amigo` board.py).
        input: &[Input::Buttons(&["a", "b", "c"]), Input::Touch("FT6x36")],
        firmware: &[FirmwareSource::GithubReleases {
            label: "Krux",
            repo: "selfcustody/krux",
            prefix: "krux-v*.zip",
        }],
        // The real boot chain to Krux's UI, driven by touch; the scenarios in
        // scenarios/krux-amigo/ run. docs/wallets/krux.md.
        status: Status::Runs,
    },
    Model {
        id: "krux-dock",
        vendor: Vendor::Krux,
        name: "Krux on Maix Dock",
        internal: "dock",
        year: 2019,
        mcu: K210,
        secure: &[],
        other: &[
            Chip {
                part: "GC0328",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            K210_NOR,
        ],
        // 2.4" TN, 240 x 320, on SPI0's 8-bit MCU bus (machines/krux-dock.machine).
        display: Display {
            controller: "ST7789",
            width: 240,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        // The click-encoder Krux's DIY build adds: its push switch (`a`,
        // IO9) and a detent either way (`cw` = Krux's next, `ccw` =
        // previous; quadrature on IO10/IO11, the glue's stop-gap).
        input: &[Input::Buttons(&["a", "cw", "ccw"])],
        firmware: KRUX_RELEASES,
        // The real boot chain to Krux's UI; the scenarios in
        // scenarios/krux-dock/ run (docs/wallets/krux.md, "The other boards").
        status: Status::Runs,
    },
    Model {
        id: "krux-cube",
        vendor: Vendor::Krux,
        name: "Krux on Maix Cube",
        internal: "cube",
        year: 2020,
        mcu: K210,
        secure: &[],
        other: &[
            Chip {
                part: "AXP173",
                role: "power management on I2C0",
                trng: false,
            },
            Chip {
                part: "OV7740",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            K210_NOR,
        ],
        // 1.3" IPS, 240 x 240 (machines/krux-cube.machine).
        display: Display {
            controller: "ST7789",
            width: 240,
            height: 240,
            format: PixelFormat::Rgb565,
        },
        // The three-way button: A (enter, IO10), B (next, IO16), C
        // (previous, IO11).
        input: &[Input::Buttons(&["a", "b", "c"])],
        firmware: KRUX_RELEASES,
        // The real boot chain to Krux's UI; the scenarios in
        // scenarios/krux-cube/ run (docs/wallets/krux.md, "The other boards").
        status: Status::Runs,
    },
    Model {
        id: "krux-yahboom",
        vendor: Vendor::Krux,
        name: "Krux on Yahboom K210 module",
        internal: "yahboom",
        year: 2024,
        mcu: K210,
        secure: &[],
        other: &[
            Chip {
                part: "GC2145",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            K210_NOR,
        ],
        // 2" IPS, 240 x 320 (machines/krux-yahboom.machine).
        display: Display {
            controller: "ST7789",
            width: 240,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        // B (next, IO16), C (previous, IO17); the FT6x36 at 0x38 on I2C0.
        input: &[Input::Buttons(&["b", "c"]), Input::Touch("FT6x36")],
        firmware: KRUX_RELEASES,
        // The real boot chain to Krux's UI; the scenarios in
        // scenarios/krux-touch/ run (docs/wallets/krux.md, "The other boards").
        status: Status::Runs,
    },
    Model {
        id: "krux-wonder-mv",
        vendor: Vendor::Krux,
        name: "Krux on WonderMV",
        internal: "wonder_mv",
        year: 2024,
        mcu: K210,
        secure: &[],
        other: &[
            Chip {
                part: "GC2145",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            K210_NOR,
        ],
        // 2" IPS, 240 x 320 (machines/krux-wonder-mv.machine).
        display: Display {
            controller: "ST7789",
            width: 240,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        // A (enter, IO26), B (next, IO47); the FT6x36 at 0x38 on I2C0.
        input: &[Input::Buttons(&["a", "b"]), Input::Touch("FT6x36")],
        firmware: KRUX_RELEASES,
        // The real boot chain to Krux's UI; the scenarios in
        // scenarios/krux-touch/ run (docs/wallets/krux.md, "The other boards").
        status: Status::Runs,
    },
    Model {
        id: "krux-wonder-k",
        vendor: Vendor::Krux,
        name: "Krux on WonderK PRO",
        internal: "wonder_k",
        year: 2026,
        mcu: K210,
        secure: &[],
        other: &[
            Chip {
                part: "GC2145",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            K210_NOR,
        ],
        // 2.8", 240 x 320 (the WonderK PRO, Krux's CHANGELOG 26.03.0;
        // machines/krux-wonder-k.machine).
        display: Display {
            controller: "ST7789",
            width: 240,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        // A (enter, IO25), B (next, IO31); the GT911 at 0x5D on I2C0.
        input: &[Input::Buttons(&["a", "b"]), Input::Touch("GT911")],
        firmware: KRUX_RELEASES,
        // The real boot chain to Krux's UI; the scenarios in
        // scenarios/krux-touch/ run (docs/wallets/krux.md, "The other boards").
        status: Status::Runs,
    },
    Model {
        id: "krux-tzt",
        vendor: Vendor::Krux,
        name: "Krux on TZT K210",
        internal: "tzt",
        year: 2025,
        mcu: K210,
        secure: &[],
        other: &[
            Chip {
                part: "GC2145",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            K210_NOR,
        ],
        // 2" IPS, 240 x 320 (machines/krux-tzt.machine).
        display: Display {
            controller: "ST7789",
            width: 240,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        // A (enter, IO16), B (next, IO12), C (previous, IO11), X (IO13,
        // which Krux does not read); the FT6x36 at 0x38 on I2C0.
        input: &[
            Input::Buttons(&["a", "b", "c", "x"]),
            Input::Touch("FT6x36"),
        ],
        firmware: KRUX_RELEASES,
        // The real boot chain to Krux's UI; the scenarios in
        // scenarios/krux-touch/ run (docs/wallets/krux.md, "The other boards").
        status: Status::Runs,
    },
    Model {
        id: "krux-embed-fire",
        vendor: Vendor::Krux,
        name: "Krux on Embed Fire K210",
        internal: "embed_fire",
        year: 2026,
        mcu: K210,
        secure: &[],
        other: &[
            Chip {
                part: "GC2145",
                role: "camera on the DVP; Krux draws new-mnemonic entropy from its frames",
                trng: true,
            },
            K210_NOR,
        ],
        // 2.4", 240 x 320 (machines/krux-embed-fire.machine).
        display: Display {
            controller: "ST7789V",
            width: 240,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        // B (next, IO16); the CST816S at 0x15 on I2C0 (rsemu's FT6x06 as
        // its stand-in).
        input: &[Input::Buttons(&["b"]), Input::Touch("CST816S")],
        firmware: KRUX_RELEASES,
        // The real boot chain to Krux's UI; the scenarios in
        // scenarios/krux-touch/ run (docs/wallets/krux.md, "The other boards").
        status: Status::Runs,
    },
    // ---- SeedSigner -----------------------------------------------------------
    // MIT firmware (SeedSigner/seedsigner) for a device built from parts:
    // a Raspberry Pi Zero (v1.3, no wireless), the Waveshare 1.3" LCD HAT
    // and a Pi camera. A release since 0.6.0 is SeedSigner OS, a whole
    // SD-card image per Pi model (`seedsigner_os.<version>.pi0.img`): a FAT
    // partition with the Pi's boot files and a Linux kernel whose initramfs
    // carries Python and the application. docs/wallets/seedsigner.md.
    Model {
        id: "seedsigner",
        vendor: Vendor::SeedSigner,
        name: "SeedSigner (Raspberry Pi Zero)",
        internal: "pi0",
        year: 2021,
        // Raspberry Pi Zero product brief: BCM2835, 1 GHz single core,
        // 512 MB RAM. Its RNG block (`bcm2835-rng`, the kernel's hwrng)
        // feeds Linux's entropy pool [?] (not in Broadcom's peripherals
        // document; rsemu models it from the Pi's public documentation).
        mcu: Chip {
            part: "BCM2835",
            role: "ARM1176JZF-S @ 1 GHz, 512 MiB SDRAM, the VideoCore IV (Raspberry Pi Zero)",
            trng: true,
        },
        secure: &[],
        other: &[
            Chip {
                part: "OV5647",
                role: "camera on the VideoCore's CSI-2 (behind MMAL); SeedSigner scans QR codes and draws new-seed entropy from a photo",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "SeedSigner OS: the boot partition, the kernel and its initramfs",
                trng: false,
            },
        ],
        // Waveshare's 1.3inch LCD HAT wiki: an ST7789 240 x 240 IPS panel on
        // SPI0 (CE0, DC on GPIO 25).
        display: Display {
            controller: "ST7789",
            width: 240,
            height: 240,
            format: PixelFormat::Rgb565,
        },
        // The HAT's five-way joystick (GPIO 6/19/5/26/13) and KEY1-KEY3
        // (GPIO 21/20/16), each a switch to ground (Waveshare's wiki).
        input: &[Input::Buttons(&[
            "up", "down", "left", "right", "press", "key1", "key2", "key3",
        ])],
        firmware: &[FirmwareSource::GithubReleases {
            label: "SeedSigner",
            repo: "SeedSigner/seedsigner",
            prefix: "seedsigner_os.*.pi0.img",
        }],
        // The card boots Linux and the application to its UI, driven on the
        // HAT's buttons and the camera: scenarios/seedsigner/.
        status: Status::Runs,
    },
    // ---- BitBox Swiss BitBox02 ----------------------------------------------
    // Firmware Apache-2.0 (licence-safe to read; black-box first all the
    // same, docs/wallets/bitbox02.md). Releases: from 9.23,
    // `firmware-bitbox02[nova]-{multi,btconly}.v*.signed.bin`; before,
    // `firmware.v*` (multi) and `firmware-btc.v*` (Bitcoin-only), each also
    // unsigned. The `.signed.bin` carries the header the bootloader checks.
    Model {
        id: "bitbox02",
        vendor: Vendor::BitBox,
        name: "BitBox02",
        internal: "bitbox02",
        year: 2019,
        mcu: Chip {
            part: "ATSAMD51J20A",
            role: "Cortex-M4F @ 120 MHz",
            trng: true,
        },
        secure: &[Chip {
            part: "ATECC608A/B",
            role: "secure chip: KDF keys, attestation, monotonic counter (the emulated unit an ATECC608A)",
            trng: true,
        }],
        other: &[Chip {
            part: "microSD",
            role: "backups",
            trng: false,
        }],
        display: Display {
            controller: "SH1107 (128x64 OLED, SPI)",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Touch(
            "two capacitive sliders on the SAMD51 PTC (the picture's upper/lower half)",
        )],
        firmware: &[
            FirmwareSource::GithubReleases {
                label: "BitBox02",
                repo: "BitBoxSwiss/bitbox02-firmware",
                prefix: "firmware-bitbox02-",
            },
            FirmwareSource::GithubReleases {
                label: "BitBox02 multi (before 9.23)",
                repo: "BitBoxSwiss/bitbox02-firmware",
                prefix: "firmware.",
            },
            FirmwareSource::GithubReleases {
                label: "BitBox02 Bitcoin-only (before 9.23)",
                repo: "BitBoxSwiss/bitbox02-firmware",
                prefix: "firmware-btc.",
            },
        ],
        status: Status::Runs,
    },
    // The BitBox02 with the OPTIGA Trust M V3 in the ATECC608's place: the
    // same firmware, which picks its secure chip from the flash's shared
    // chunk (`securechip_type`), and reports `OPTIGA_TRUST_M_V3`. Which
    // production units carry it is not established here [?]
    // (docs/wallets/bitbox02.md).
    Model {
        id: "bitbox02-optiga",
        vendor: Vendor::BitBox,
        name: "BitBox02 (OPTIGA Trust M)",
        internal: "bitbox02",
        year: 2019,
        mcu: Chip {
            part: "ATSAMD51J20A",
            role: "Cortex-M4F @ 120 MHz",
            trng: true,
        },
        secure: &[Chip {
            part: "OPTIGA Trust M V3",
            role: "secure chip of later BitBox02 units [?]: KDF keys, attestation, monotonic counter (at 0x30 on the ATECC's bus)",
            trng: true,
        }],
        other: &[Chip {
            part: "microSD",
            role: "backups",
            trng: false,
        }],
        display: Display {
            controller: "SH1107 (128x64 OLED, SPI)",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Touch(
            "two capacitive sliders on the SAMD51 PTC (the picture's upper/lower half)",
        )],
        firmware: &[
            FirmwareSource::GithubReleases {
                label: "BitBox02",
                repo: "BitBoxSwiss/bitbox02-firmware",
                prefix: "firmware-bitbox02-",
            },
            FirmwareSource::GithubReleases {
                label: "BitBox02 multi (before 9.23)",
                repo: "BitBoxSwiss/bitbox02-firmware",
                prefix: "firmware.",
            },
            FirmwareSource::GithubReleases {
                label: "BitBox02 Bitcoin-only (before 9.23)",
                repo: "BitBoxSwiss/bitbox02-firmware",
                prefix: "firmware-btc.",
            },
        ],
        status: Status::Runs,
    },
    Model {
        id: "bitbox02-nova",
        vendor: Vendor::BitBox,
        name: "BitBox02 Nova",
        internal: "bitbox02nova",
        year: 2025,
        mcu: Chip {
            part: "ATSAMD51J20A [?]",
            role: "Cortex-M4F @ 120 MHz",
            trng: true,
        },
        secure: &[Chip {
            part: "OPTIGA Trust M [?]",
            role: "secure chip",
            trng: true,
        }],
        other: &[
            Chip {
                part: "DA14531 [?]",
                role: "Bluetooth LE co-processor on SERCOM0's UART (a protocol-level stand-in: its boot ROM and BitBox's BLE requests, no radio)",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "backups",
                trng: false,
            },
        ],
        display: Display {
            controller: "SSD1312 (128x64 OLED, SPI; its glass bonded with the top row on the last common)",
            width: 128,
            height: 64,
            format: PixelFormat::Mono,
        },
        input: &[Input::Touch("two capacitive sliders on the SAMD51 PTC [?]")],
        firmware: &[FirmwareSource::GithubReleases {
            label: "BitBox02 Nova",
            repo: "BitBoxSwiss/bitbox02-firmware",
            prefix: "firmware-bitbox02nova-",
        }],
        status: Status::Runs,
    },
    // ---- Crypto Advance Specter DIY ------------------------------------------
    // MIT. An STM32F469I-DISCO (ST UM1932) with a GM65-class QR scanner on
    // the Arduino header's D0/D1 (specter-diy docs/assembly.md, its wiring
    // photo). `initial_firmware_v*.bin` is the flash from 0x08000000: the
    // start-up code, the bootloader and the firmware.
    Model {
        id: "specter-diy",
        vendor: Vendor::CryptoAdvance,
        name: "Specter DIY",
        internal: "STM32F469I-DISCO",
        year: 2019,
        mcu: Chip {
            part: "STM32F469NIH6",
            role: "Cortex-M4F @ 180 MHz",
            trng: true,
        },
        secure: &[],
        other: &[
            Chip {
                part: "N25Q128A",
                role: "16 MiB QSPI NOR",
                trng: false,
            },
            Chip {
                part: "GM65 / Waveshare barcode scanner",
                role: "QR codes in, on USART6 (D0/D1: PG9/PG14, UM1932 Rev 5 Table 5)",
                trng: false,
            },
            Chip {
                part: "microSD",
                role: "upgrades, backups",
                trng: false,
            },
        ],
        display: Display {
            controller: "OTM8009A (NT35510 on later boards [?])",
            width: 480,
            height: 800,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Touch("FT6x06")],
        firmware: &[FirmwareSource::GithubReleases {
            label: "Specter",
            repo: "cryptoadvance/specter-diy",
            prefix: "initial_firmware_",
        }],
        status: Status::Runs,
    },
    // The Specter Shield: an Arduino-header board on the same DISCO, with a
    // GM65-S scanner, a smartcard slot behind an ST8034HN and a battery
    // (BQ25060 charger, STC3100 gauge) (specter-diy `shield/`, its BOM and
    // schematics, MIT; docs/shield.md). The firmware keeps its secrets on
    // the card when one is in (its `MemoryCard` keystore). The card runs
    // Specter's MIT JavaCard applet on a closed JCOP card OS: an APDU-level
    // stand-in here (src/wallet/specter/smartcard.rs), and the ST8034 a
    // stop-gap for rsemu#307.
    Model {
        id: "specter-shield",
        vendor: Vendor::CryptoAdvance,
        name: "Specter DIY with Specter Shield",
        internal: "STM32F469I-DISCO + Specter Shield",
        year: 2020,
        mcu: SPECTER_MCU,
        secure: &[SPECTER_CARD],
        other: &[
            SPECTER_QSPI,
            Chip {
                part: "GM65-S",
                role: "QR codes in, on USART6 (the Shield's QR_UART, PG9/PG14)",
                trng: false,
            },
            SPECTER_ST8034,
            Chip {
                part: "BQ25060 + STC3100 (not modelled)",
                role: "battery charger and gauge (I2C1, 0x70): no battery here",
                trng: false,
            },
            SPECTER_SD,
        ],
        display: SPECTER_DISPLAY,
        input: &[Input::Touch("FT6x06")],
        firmware: SPECTER_FIRMWARE,
        status: Status::Runs,
    },
    // The Shield Lite: the Shield's QR scanner and smartcard slot at a lower
    // cost, without its battery (VIN exposed instead): specter-diy
    // docs/shield-lite.md, "Work in Progress". Its ST8034 in QFN (the
    // `ST8034HNQR` design) or SO (`ST8034ATDT`) [?], on the Shield's pins.
    Model {
        id: "specter-shield-lite",
        vendor: Vendor::CryptoAdvance,
        name: "Specter DIY with Specter Shield Lite",
        internal: "STM32F469I-DISCO + Specter Shield Lite",
        year: 2023,
        mcu: SPECTER_MCU,
        secure: &[SPECTER_CARD],
        other: &[
            SPECTER_QSPI,
            Chip {
                part: "GM65-S [?]",
                role: "QR codes in, on USART6 (PG9/PG14)",
                trng: false,
            },
            SPECTER_ST8034,
            SPECTER_SD,
        ],
        display: SPECTER_DISPLAY,
        input: &[Input::Touch("FT6x06")],
        firmware: SPECTER_FIRMWARE,
        status: Status::Runs,
    },
    // ---- KeepKey -----------------------------------------------------------
    // Firmware LGPL-3.0, derived from Trezor's GPL code: never read
    // (CLAUDE.md). Hardware from the KeepKey DIY guide (keepkey/keepkey-diy,
    // MIT: the display, its pin map, the button pin, the flash map, "stock
    // firmware" requirements) and the published teardowns
    // (docs/wallets/keepkey.md); confirmed black-box by the stock bootloader
    // and firmware driving that wiring.
    Model {
        id: "keepkey-k1-14",
        vendor: Vendor::KeepKey,
        name: "KeepKey",
        // `k114` in the white-label release tag `wl_k114wlfox_v2`; the
        // retail box's "K1-14AM" [?].
        internal: "k1-14",
        year: 2015,
        // RGT6 per a published teardown (docs/wallets/keepkey.md); 1 MiB is
        // what the flash map needs (firmware at 0x0806_0000, up to 640 KiB).
        mcu: Chip {
            part: "STM32F205RGT6",
            role: "Cortex-M3 @ 120 MHz, 1 MiB flash",
            trng: true,
        },
        secure: &[],
        other: &[],
        display: Display {
            controller: "SSD1322",
            width: 256,
            height: 64,
            format: PixelFormat::Gray4,
        },
        // One confirm button, PB7 (DIY guide).
        input: &[Input::Buttons(&["confirm"])],
        firmware: &[FirmwareSource::KeepKeyReleases {
            repo: "keepkey/keepkey-firmware",
        }],
        status: Status::Runs,
    },
    // ---- Ledger -------------------------------------------------------------
    // wltemu provides no Ledger or ST image: the board runs the images its
    // user loads (the MCU flash and SE user flash, optionally the ST31's
    // readable ROM and system area), so `firmware` is empty. Hardware from
    // the board as traced in the ledger_nano_s_re project (its KiCad
    // reconstruction) and the chips' datasheets (docs/wallets/ledger.md).
    Model {
        id: "ledger-nanos",
        vendor: Vendor::Ledger,
        name: "Ledger Nano S",
        internal: "nanos",
        year: 2016,
        // The MCU owns USB, the screen and the buttons; it holds no secret
        // and has no TRNG (RM0091: the F042 has none).
        mcu: Chip {
            part: "STM32F042K6",
            role: "Cortex-M0 @ 48 MHz, 32 KiB flash: USB, screen, buttons (the \"MCU\")",
            trng: false,
        },
        secure: &[Chip {
            part: "ST31H320",
            role: "secure element (SC000 secure MCU), ISO 7816 to the MCU",
            trng: true,
        }],
        other: &[],
        display: Display {
            controller: "SSD1306",
            width: 128,
            height: 32,
            format: PixelFormat::Mono,
        },
        // S1 (PB7) and S2 (PA15), both closing to ground.
        input: &[Input::Buttons(&["left", "right"])],
        firmware: &[],
        status: Status::Runs,
    },
    // ---- Blockstream Jade --------------------------------------------------
    // MIT firmware (`Blockstream/Jade`, an ESP-IDF app), readable. Hardware:
    // the schematics and BoMs Blockstream publishes in that repository
    // (`hardware/jade_v1`: the v1.0 board, Rev A0, 2020; `hardware/jade_v2`:
    // Jade Plus v0.3.1), and each board's build configuration
    // (`configs/sdkconfig_*jade*.defaults`, `main/Kconfig.projbuild`) for the
    // pins the firmware drives. docs/wallets/jade.md.
    Model {
        id: "jade-v1",
        vendor: Vendor::Blockstream,
        name: "Jade (v1.0)",
        internal: "jade",
        year: 2021,
        mcu: JADE_ESP32,
        secure: &[],
        other: JADE_V1_PARTS,
        display: JADE_V1_DISPLAY,
        // The EVQWKA001 wheel (GPIO 37/38 its two contacts, 33 its push) and
        // the front button S2 (GPIO 21): the v1.0 schematic, sheet 3.
        input: &[Input::Buttons(&[
            "wheel-left",
            "wheel-right",
            "wheel",
            "front",
        ])],
        firmware: &[
            FirmwareSource::JadeFw { board: "jadedev" },
            FirmwareSource::JadeFw { board: "jade" },
        ],
        // The development builds reach the first screen and are driven by
        // the wheel (a stop-gap for rsemu#283) and the serial RPC
        // (scenarios/jade-v1/); docs/wallets/jade.md.
        status: Status::Runs,
    },
    Model {
        id: "jade-v1-1",
        vendor: Vendor::Blockstream,
        name: "Jade (v1.1)",
        internal: "jade1.1",
        year: 2022,
        mcu: JADE_ESP32,
        secure: &[],
        other: JADE_V1_PARTS,
        display: JADE_V1_DISPLAY,
        // The jog switch: back on GPIO 37, forward on 39, its push on 38;
        // the front button on 33 (`main/Kconfig.projbuild`, the v1.1 pins).
        input: &[Input::Buttons(&["left", "right", "wheel", "front"])],
        firmware: &[
            FirmwareSource::JadeFw {
                board: "jade1.1dev",
            },
            FirmwareSource::JadeFw { board: "jade1.1" },
        ],
        // The development builds run: set-up, restore, signing over USB
        // (scenarios/jade-v1-1/); the production builds stop in their NVS
        // start-up (docs/wallets/jade.md).
        status: Status::Runs,
    },
    Model {
        id: "jade-plus",
        vendor: Vendor::Blockstream,
        name: "Jade Plus",
        internal: "jade2.0",
        year: 2024,
        mcu: JADE_ESP32S3,
        secure: &[],
        other: &[
            JADE_PMCU,
            Chip {
                part: "AW32257",
                role: "battery charger, behind the STM32G030",
                trng: false,
            },
            JADE_SGM7220,
            Chip {
                part: "GC0308",
                role: "camera (BoM: 300k pixels) on LCD_CAM's DVP input: QR codes",
                trng: false,
            },
        ],
        display: JADE_V2_DISPLAY,
        // Two side buttons (back, forward: GPIO 38, 39) and the front one
        // (40): the v0.3.1 schematic's USER_BUT nets, the pins from
        // `main/Kconfig.projbuild`.
        input: &[Input::Buttons(&["left", "right", "front"])],
        firmware: &[
            FirmwareSource::JadeFw {
                board: "jade2.0dev",
            },
            FirmwareSource::JadeFw { board: "jade2.0" },
        ],
        // The development builds reach the first screen and are driven by
        // the buttons and the USB RPC (scenarios/jade-plus/).
        status: Status::Runs,
    },
    Model {
        id: "jade-core",
        vendor: Vendor::Blockstream,
        name: "Jade Core",
        internal: "jade2.0c",
        year: 2025,
        mcu: JADE_ESP32S3,
        secure: &[],
        // "Jade Core (Jade v2, no camera, no battery)": the firmware's own
        // board description (`main/Kconfig.projbuild`, BOARD_TYPE_JADE_V2C);
        // no BoM of its own is published, the rest is the Plus's [?].
        other: &[JADE_PMCU, JADE_SGM7220],
        display: JADE_V2_DISPLAY,
        input: &[Input::Buttons(&["left", "right", "front"])],
        firmware: &[
            FirmwareSource::JadeFw {
                board: "jade2.0cdev",
            },
            FirmwareSource::JadeFw { board: "jade2.0c" },
        ],
        // As the Plus (scenarios/jade-core/).
        status: Status::Runs,
    },
    // ---- LNbits hardware wallet (Bowser) -----------------------------------
    // MIT firmware (`lnbits/hardware-wallet`, an Arduino-ESP32 sketch),
    // readable: its board profiles (`wallet/boards/<target>/profile.h`,
    // `tft_setup.h`) are the pins it drives. The boards are off-the-shelf
    // ESP32 modules sold by anyone, with no secure element. Hardware: each
    // maker's published pinout and schematic. docs/wallets/lnbits.md.
    Model {
        id: "lnbits-tdisplay",
        vendor: Vendor::Lnbits,
        name: "Bowser on LILYGO T-Display",
        internal: "lilygo_tdisplay",
        year: 2022,
        // LILYGO's T-Display schematic (`schematic/ESP32-TFT(6-26).pdf`):
        // an ESP32 in QFN48, a W25Q32 (4 MiB), a 40 MHz crystal; no PSRAM
        // (LILYGO's README: "select Disable in the PSRAM option").
        mcu: Chip {
            part: "ESP32-D0WDQ6",
            role: "two Xtensa LX6 @ 240 MHz, 520 KiB SRAM; RNG",
            trng: true,
        },
        secure: &[],
        other: &[
            Chip {
                part: "W25Q32 (4 MiB SPI NOR)",
                role: "the bootloader, the app slots, NVS and SPIFFS (the wallet record)",
                trng: false,
            },
            Chip {
                part: "CH9102F or CP2104 USB-UART [?]",
                role: "USB to UART0: the serial command link (9600 baud)",
                trng: false,
            },
        ],
        // A 1.14" IPS ST7789V, 135 x 240 of glass, on VSPI (MOSI 19, SCLK
        // 18, CS 5, D/C 16, RST 23, backlight 4: LILYGO's pinout, and
        // Bowser's `boards/lilygo_tdisplay/tft_setup.h`), drawn in
        // landscape (`displayRotation` 1).
        display: Display {
            controller: "ST7789V",
            width: 240,
            height: 135,
            format: PixelFormat::Rgb565,
        },
        // The two side buttons, closing to ground: GPIO 0 (Bowser's primary:
        // accept, `#`) and GPIO 35 (its secondary: cancel, `*`).
        input: &[Input::Buttons(&["accept", "cancel"])],
        firmware: &[
            FirmwareSource::GithubReleases {
                label: "LNbits",
                repo: "lnbits/hardware-wallet",
                prefix: "Bowser-*-lilygo_tdisplay.zip",
            },
            // 0.7.1, the T-Display's only build then.
            FirmwareSource::GithubReleases {
                label: "LNbits",
                repo: "lnbits/hardware-wallet",
                prefix: "Bowser-HWW-firmware-*.zip",
            },
        ],
        status: Status::Runs,
    },
    // The "Cheap Yellow Display": an ESP32 module [?] with a 2.8" 240 x 320
    // ILI9341 on HSPI and an XPT2046 resistive touch controller on its own
    // pins (Bowser's `boards/esp32_2432s028r/tft_setup.h`: `ILI9341_DRIVER`;
    // `profile.h`: the XPT2046's pins). rsemu has neither part yet
    // (rsemu#301, #302; docs/wallets/lnbits.md).
    Model {
        id: "lnbits-cyd",
        vendor: Vendor::Lnbits,
        name: "Bowser on ESP32-2432S028R",
        internal: "esp32_2432s028r",
        year: 2026,
        mcu: LNBITS_WROOM,
        secure: &[],
        other: &[Chip {
            part: "XPT2046",
            role: "resistive touch controller, bit-banged from GPIO 25/32/39/33, IRQ 36",
            trng: false,
        }],
        display: Display {
            controller: "ILI9341",
            width: 320,
            height: 240,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Touch("XPT2046")],
        firmware: &[FirmwareSource::GithubReleases {
            label: "LNbits",
            repo: "lnbits/hardware-wallet",
            prefix: "Bowser-*-esp32_2432s028r.zip",
        }],
        status: Status::Planned,
    },
    // A 3.5" 320 x 480 ST7796 with a GT911 capacitive touch panel (Bowser's
    // `boards/esp32_3248s035c/tft_setup.h`: `ST7796_DRIVER`; `profile.h`:
    // the GT911). rsemu has no ST7796 yet (rsemu#303).
    Model {
        id: "lnbits-3248s035c",
        vendor: Vendor::Lnbits,
        name: "Bowser on ESP32-3248S035C",
        internal: "esp32_3248s035c",
        year: 2026,
        mcu: LNBITS_WROOM,
        secure: &[],
        other: &[],
        display: Display {
            controller: "ST7796",
            width: 480,
            height: 320,
            format: PixelFormat::Rgb565,
        },
        input: &[Input::Touch("GT911")],
        firmware: &[FirmwareSource::GithubReleases {
            label: "LNbits",
            repo: "lnbits/hardware-wallet",
            prefix: "Bowser-*-esp32_3248s035c.zip",
        }],
        status: Status::Planned,
    },
    // ---- Cardware -------------------------------------------------------------
    // MIT + Commons Clause (cardware-wallet/cardware-hardware: the firmware,
    // despite the name, as an STM32CubeIDE project; read, the licence is not
    // copyleft). No image is published and no schematic or BOM: the parts
    // are the ones the firmware's drivers and its CubeMX `.ioc` name
    // (machines/cardware.board). The user builds the firmware and supplies
    // it (docs/firmware.md, *Cardware*). docs/wallets/cardware.md.
    Model {
        id: "cardware",
        vendor: Vendor::Cardware,
        name: "Cardware Wallet (Bitcoin-only)",
        internal: "Cardware_H743",
        year: 2025,
        // The .ioc: STM32H743VITx (LQFP100), SYSCLK 480 MHz from the HSI
        // through PLL1. The firmware never touches the RNG peripheral; its
        // entropy is the camera's frames or dice rolls (main.cpp).
        mcu: Chip {
            part: "STM32H743VIT6",
            role: "Cortex-M7 @ 480 MHz, 2 MiB flash, 1 MiB SRAM; JPEG codec, DMA2D, DCMI",
            trng: true,
        },
        secure: &[Chip {
            part: "OPTIGA Trust M [?]",
            role: "on I2C2 at 0x30: the seed (encrypted), the PIN hash, the settings and the attempt counter in data objects 0xF1D0-0xF1D9",
            trng: true,
        }],
        other: &[Chip {
            part: "OV2640",
            role: "camera on the DCMI in JPEG mode, SCCB on I2C1: QR codes (PSBTs) in, video entropy for a new seed",
            trng: false,
        }],
        // ST7735.h: the 128 x 160 ST7735R configuration, portrait.
        display: Display {
            controller: "ST7735 [?]",
            width: 128,
            height: 160,
            format: PixelFormat::Rgb565,
        },
        // BTN_1 - BTN_4 on PA0 - PA3 (main.h), named by what the screens do
        // with them (main.cpp): BTN_1 leaves a screen, BTN_2 selects, BTN_3
        // and BTN_4 move up and down a list.
        input: &[Input::Buttons(&["back", "ok", "up", "down"])],
        firmware: &[],
        status: Status::Runs,
    },
];

// The ESP32 module of the touch boards [?] (no schematic read yet).
const LNBITS_WROOM: Chip = Chip {
    part: "ESP32-WROOM-32 [?]",
    role: "two Xtensa LX6 @ 240 MHz, 520 KiB SRAM, 4 MiB flash; RNG",
    trng: true,
};

// Jade v1.0 and v1.1. The BoM (`hardware/jade_v1/Jade_v1_BoM.csv`) names
// an ESP32 in a 6 x 6 mm QFN, EspPSRAM, W25Qxx flash, the AXP192, the
// CP2104 and a 1.14" IPS panel; the build sizes the flash at 4 MiB and
// requires chip revision 3 (`CONFIG_ESP32_REV_MIN_3`).
const JADE_ESP32: Chip = Chip {
    part: "ESP32-D0WDQ6-V3",
    role: "two Xtensa LX6 @ 240 MHz, 520 KiB SRAM; RNG",
    trng: true,
};
const JADE_V1_PARTS: &[Chip] = &[
    Chip {
        part: "AXP192",
        role: "power management on I2C0 (0x34), the power key",
        trng: false,
    },
    Chip {
        part: "4 MiB SPI NOR (W25Qxx) and 4 MiB PSRAM",
        role: "the app, NVS, the OTA slots; the heap",
        trng: false,
    },
    Chip {
        part: "CP2104",
        role: "USB to UART0: the CBOR RPC serial link",
        trng: false,
    },
    Chip {
        part: "OV2640 [?]",
        role: "camera on I2S0's DVP input: QR codes",
        trng: false,
    },
];
// The Specter DIY's parts the Shield models share.
const SPECTER_MCU: Chip = Chip {
    part: "STM32F469NIH6",
    role: "Cortex-M4F @ 180 MHz",
    trng: true,
};
const SPECTER_QSPI: Chip = Chip {
    part: "N25Q128A",
    role: "16 MiB QSPI NOR",
    trng: false,
};
const SPECTER_SD: Chip = Chip {
    part: "microSD",
    role: "upgrades, backups",
    trng: false,
};
const SPECTER_DISPLAY: Display = Display {
    controller: "OTM8009A (NT35510 on later boards [?])",
    width: 480,
    height: 800,
    format: PixelFormat::Rgb565,
};
const SPECTER_FIRMWARE: &[FirmwareSource] = &[FirmwareSource::GithubReleases {
    label: "Specter",
    repo: "cryptoadvance/specter-diy",
    prefix: "initial_firmware_",
}];
// The card's own TRNG feeds only its nonces here, from the model's DRBG
// minted under the board's seed: no entropy meter, so not counted.
const SPECTER_CARD: Chip = Chip {
    part: "JavaCard (NXP JCOP3 J3H145, Specter's tested card [?]; MemoryCard applet: APDU-level stand-in)",
    role: "smartcard: PIN, the key's (encrypted) secret",
    trng: false,
};
const SPECTER_ST8034: Chip = Chip {
    part: "ST8034HN (stop-gap: rsemu#307)",
    role: "smartcard interface: USART2 in Smartcard mode, CMDVCCN PC5, RSTIN PG10, OFFN PC2",
    trng: false,
};

// A 1.14" IPS panel (BoM: ZJY_IPS_1_14_LCD), 135 x 240 of glass, which Jade
// drives in landscape.
const JADE_V1_DISPLAY: Display = Display {
    controller: "ST7789",
    width: 240,
    height: 135,
    format: PixelFormat::Rgb565,
};
// Jade Plus v0.3.1 BoM (`hardware/jade_v2/JadePlus_v0.3.1_BoM.csv`).
const JADE_ESP32S3: Chip = Chip {
    part: "ESP32-S3-PICO-1-N8R8",
    role: "two Xtensa LX7 @ 240 MHz, 8 MiB flash and 8 MiB PSRAM in package; RNG, USB OTG",
    trng: true,
};
const JADE_PMCU: Chip = Chip {
    part: "STM32G030F6P6",
    role: "power-management MCU on I2C0 (0x66), running Blockstream's own firmware",
    trng: false,
};
const JADE_SGM7220: Chip = Chip {
    part: "SGM7220",
    role: "USB Type-C port controller on I2C0 (0x47)",
    trng: false,
};
// TC019TQS-3V16, a 1.9" 170 x 320 TFT on an ST7789P3, drawn in landscape.
const JADE_V2_DISPLAY: Display = Display {
    controller: "ST7789P3",
    width: 320,
    height: 170,
    format: PixelFormat::Rgb565,
};

impl Model {
    /// Every chip with a TRNG, in a fixed order: the MCU, the secure
    /// elements, then the rest of the board. [`crate::wallet::Wallet::entropy`]
    /// reports its counters in this order.
    pub fn entropy_sources(&'static self) -> impl Iterator<Item = &'static Chip> {
        core::iter::once(&self.mcu)
            .chain(self.secure)
            .chain(self.other)
            .filter(|c| c.trng)
    }
}

/// Look a model up by [`Model::id`].
pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_prefixed() {
        for (i, m) in MODELS.iter().enumerate() {
            let family = match m.vendor {
                Vendor::Coinkite => "coldcard-",
                Vendor::SatoshiLabs => "trezor-",
                Vendor::OneKey => "onekey-",
                Vendor::Foundation => "passport-",
                Vendor::Krux => "krux-",
                Vendor::BitBox => "bitbox02",
                Vendor::CryptoAdvance => "specter-",
                Vendor::KeepKey => "keepkey-",
                Vendor::Ledger => "ledger-",
                Vendor::Blockstream => "jade-",
                Vendor::SeedSigner => "seedsigner",
                Vendor::Lnbits => "lnbits-",
                Vendor::Cardware => "cardware",
            };
            assert!(m.id.starts_with(family), "{}", m.id);
            assert!(
                MODELS[i + 1..].iter().all(|o| o.id != m.id),
                "duplicate {}",
                m.id
            );
        }
    }

    #[test]
    fn every_model_has_an_entropy_source() {
        for m in MODELS {
            assert!(m.entropy_sources().count() >= 1, "{}", m.id);
        }
        let mk4: alloc::vec::Vec<_> = model("coldcard-mk4")
            .unwrap()
            .entropy_sources()
            .map(|c| c.part)
            .collect();
        assert_eq!(mk4, ["STM32L4S5VIT6", "ATECC608B", "DS28C36B"]);
    }

    #[test]
    fn lookup() {
        assert_eq!(model("coldcard-mk4").map(|m| m.internal), Some("mk4"));
        assert!(model("nope").is_none());
    }
}
