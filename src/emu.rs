//! The rsemu this build is made of: its families, composed into one catalog.
//!
//! rsemu ships as a core crate (`rsemu-core`) and one crate per family
//! (`rsemu-dev-stm32`, `rsemu-dev-secure`, ...). Each family registers its
//! device classes, its validator schemas, its snapshot migrations and its
//! `.machine` files into a [`Catalog`] with its own `register`, and pulls in
//! the families its boards are built from. A wallet board adds parts of its
//! own in its fragment (an OPTIGA on the Safe 5's I2C, a keypad matrix, a
//! touch panel), so [`catalog`] registers every family this build links, not
//! only the MCU's.
//!
//! Everything else is named at its owning crate: `rsemu_core::...` for the
//! framework, `rsemu_dev_periph::keypad`, `rsemu_bus::i2c`, and so on. This
//! module holds only what has to be composed across families.

use rsemu_core::machine::Catalog;

/// A catalog of every rsemu family this build links: their classes, the
/// bindings and schemas that go with them, their snapshot migrations, and
/// their boards and chip templates (the MCU descriptions a wallet board is
/// composed on, `crate::board`).
///
/// # Errors
///
/// If two families claim the same class or migration step (a bug in the
/// set of crates, not in the caller).
pub fn catalog() -> rsemu_core::Result<Catalog> {
    #[allow(unused_mut)]
    let mut c = Catalog::new();
    #[cfg(feature = "rsemu-bus")]
    rsemu_bus::register(&mut c)?;
    #[cfg(feature = "rsemu-cpu-arm")]
    rsemu_cpu_arm::register(&mut c)?;
    #[cfg(feature = "rsemu-cpu-riscv")]
    rsemu_cpu_riscv::register(&mut c)?;
    #[cfg(feature = "rsemu-cpu-xtensa")]
    rsemu_cpu_xtensa::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-display")]
    rsemu_dev_display::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-periph")]
    rsemu_dev_periph::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-secure")]
    rsemu_dev_secure::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-storage")]
    rsemu_dev_storage::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-usb")]
    rsemu_dev_usb::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-stm32")]
    rsemu_dev_stm32::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-samd51")]
    rsemu_dev_samd51::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-k210")]
    rsemu_dev_k210::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-nrf52")]
    rsemu_dev_nrf52::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-esp32")]
    rsemu_dev_esp32::register(&mut c)?;
    #[cfg(feature = "rsemu-dev-bcm2835")]
    rsemu_dev_bcm2835::register(&mut c)?;
    Ok(c)
}

/// The panel capture over every framebuffer-owning class this build has,
/// whichever family carries it: the display family's controllers and
/// panels, and the STM32's LTDC. A board installs it on its build options
/// and takes the [`PanelScanout`] of the one panel it built.
///
/// [`PanelScanout`]: rsemu_dev_display::lcd::panel_display::PanelScanout
#[cfg(feature = "rsemu-dev-display")]
pub mod capture {
    use rsemu_core::machine::BuildOptions;
    use rsemu_dev_display::lcd::panel::PanelClass;

    pub use rsemu_dev_display::lcd::panel_display::capture::{install_classes, take};

    /// Every panel class in this build: the display family's, then the
    /// STM32 LTDC's.
    #[must_use]
    pub fn classes() -> alloc::vec::Vec<PanelClass> {
        #[allow(unused_mut)]
        let mut out = rsemu_dev_display::lcd::panel_display::capture::classes();
        // The boards whose STM32 has an LTDC (the F427/F469, the H7s, the
        // U5G9): `dev-stm32-ltdc` is on with their machine features.
        #[cfg(any(
            feature = "trezor",
            feature = "onekey",
            feature = "passport",
            feature = "specter"
        ))]
        out.push(rsemu_dev_stm32::ltdc::LTDC_PANEL);
        out
    }

    /// Point every panel class in `options` at the capture table.
    ///
    /// # Errors
    ///
    /// If something else already claimed the capture table.
    pub fn install(options: &mut BuildOptions) -> rsemu_core::Result<()> {
        install_classes(options, &classes())
    }
}
