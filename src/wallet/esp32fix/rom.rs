//! **Stop-gap**: mask-ROM functions rsemu's ROM model (rsemu-dev-esp32
//! 0.2.3) does not answer, done here in front of it ([`RomFn`], [`install`]).
//! Each table entry names its rsemu issue and goes when a release models it.

use alloc::string::String;
use alloc::sync::Arc;
use core::fmt;

use rsemu_core::device::{Device, Export, ExportId};
use rsemu_cpu_xtensa::native::{Native, NativeCall, NativeSlot, Outcome};

/// A ROM function done here.
///
/// rsemu stands in for Espressif's ROM by answering the illegal instruction
/// a call into its all-zero ROM raises, at each exported function's address
/// ([`rsemu_cpu_xtensa::native`]); a function it has no answer for stops the
/// app. A board here wraps that handler on each core ([`install`]): the
/// functions in its table are answered here, everything else goes on to
/// rsemu's. What each does is the function's documented behaviour (ESP-IDF's
/// ROM headers, `components/esp_rom/include/<chip>/rom/*.h`, Apache-2.0, read
/// as data); the addresses are ESP-IDF's ROM linker scripts
/// (`components/esp_rom/<chip>/ld/<chip>.rom.ld`), as rsemu's own table has
/// them. Each entry goes when a released rsemu-dev-esp32 models it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RomFn {
    /// The function's ROM address.
    pub addr: u32,
    /// Its name, for the reader.
    pub name: &'static str,
    /// What it does: the caller's registers and memory in, its result out.
    pub run: fn(&mut NativeCall<'_, '_>),
}

/// The ESP32-S3's eFuse controller and its `RD_REPEAT_DATA3` register (BLOCK0
/// word 4: ESP32-S3 TRM v1.8 §4.12, *Register Summary*; rsemu's
/// `esp32.efuse` layout).
#[cfg(feature = "jade")]
const S3_EFUSE_RD_REPEAT_DATA3: u32 = 0x6000_7000 + 0x2c + 4 * 4;

/// `uint32_t ets_efuse_get_uart_print_control(void)` (ESP32-S3,
/// 0x40001F98): the `UART_PRINT_CONTROL` eFuse, BLOCK0 bits 134-135 ("0 for
/// print, 1 for print when GPIO46 is low, 2 when high, 3 for no print",
/// `esp32s3/rom/efuse.h`; `efuse/esp32s3/esp_efuse_table.csv`), from the
/// controller's read registers. ESP-IDF's start-up calls it under
/// `CONFIG_BOOT_ROM_LOG_*` (`esp_efuse_startup.c`, `init_efuse_rom_log`),
/// which Jade's production builds set (rsemu#316).
#[cfg(feature = "jade")]
fn uart_print_control(c: &mut NativeCall<'_, '_>) {
    let v = c.read(S3_EFUSE_RD_REPEAT_DATA3, 4).unwrap_or(0);
    c.ret((v >> 6) & 3);
}

/// The S3 ROM functions the Jade Plus and Core need beyond rsemu's model.
#[cfg(feature = "jade")]
pub(crate) const S3: &[RomFn] = &[RomFn {
    addr: 0x4000_1f98,
    name: "ets_efuse_get_uart_print_control",
    run: uart_print_control,
}];

/// `void esp_rom_spiflash_select_qio_pins(uint8_t wp_gpio_num, uint32_t
/// spiconfig)` (ESP32, 0x40061DDC): routes the flash's WP and HD signals to
/// their pads for quad I/O (`esp32/rom/spi_flash.h`). A second-stage
/// bootloader built for a QIO flash calls it before it switches the
/// controllers to QIO (`bootloader_flash_qio.c`, `bootloader_enable_qio_mode`;
/// LNbits 0.7.1, built for `esp32:esp32:lilygo_t_display`). rsemu's IO_MUX
/// and GPIO matrix are storage and its flash bus has no pads, so there is
/// nothing to route: it returns (rsemu#305).
#[cfg(feature = "lnbits")]
fn select_qio_pins(c: &mut NativeCall<'_, '_>) {
    c.ret(0);
}

/// The ESP32 ROM functions LNbits' boards need beyond rsemu's model.
#[cfg(feature = "lnbits")]
pub(crate) const ESP32: &[RomFn] = &[RomFn {
    addr: 0x4006_1ddc,
    name: "esp_rom_spiflash_select_qio_pins",
    run: select_qio_pins,
}];

/// rsemu's ROM handler with [`RomFn`]s in front.
struct RomStandIn {
    inner: Option<Arc<dyn Native>>,
    fns: &'static [RomFn],
}

impl fmt::Debug for RomStandIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RomStandIn")
            .field(
                "fns",
                &self
                    .fns
                    .iter()
                    .map(|f| f.name)
                    .collect::<alloc::vec::Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl Native for RomStandIn {
    fn covers(&self, pc: u32) -> bool {
        self.fns.iter().any(|f| f.addr == pc) || self.inner.as_ref().is_some_and(|n| n.covers(pc))
    }

    fn call(&self, call: &mut NativeCall<'_, '_>) -> Outcome {
        let pc = call.pc();
        if let Some(f) = self.fns.iter().find(|f| f.addr == pc) {
            (f.run)(call);
            return Outcome::Done;
        }
        match &self.inner {
            Some(n) => n.call(call),
            None => Outcome::Raise,
        }
    }
}

/// Put `fns` in front of the ROM handler rsemu's boot installed on each of
/// `cores` (after the machine is built: the boot installs its own at
/// realize).
pub(crate) fn install<C: Device + ?Sized>(
    cores: &[Arc<C>],
    fns: &'static [RomFn],
) -> rsemu_core::Result<()> {
    if fns.is_empty() {
        return Ok(());
    }
    for core in cores {
        let Some(Export::Opaque(any)) = core.export(ExportId::NATIVE_CODE) else {
            return Err(rsemu_core::Error::Property(String::from(
                "a core without a native-code slot",
            )));
        };
        let Ok(slot) = any.downcast::<NativeSlot>() else {
            return Err(rsemu_core::Error::Property(String::from(
                "a core whose native-code slot is not an Xtensa one",
            )));
        };
        let inner = slot.get();
        slot.install(Some(Arc::new(RomStandIn { inner, fns })));
    }
    Ok(())
}
