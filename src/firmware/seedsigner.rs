//! SeedSigner OS: a whole SD-card image (docs/wallets/seedsigner.md).
//!
//! A SeedSigner release since 0.6.0 publishes one card image per Raspberry
//! Pi model, `seedsigner_os.<version>.<board>.img` (`pi0` is the Pi Zero
//! this crate emulates). The image is what `dd` writes to a card: an MBR
//! with one FAT32 partition holding the Pi's boot files (`bootcode.bin`,
//! `start_x.elf`, `config.txt`, `cmdline.txt`, the bcm2708 device trees and
//! `overlays/`) and `zImage`, a Linux kernel whose initramfs carries the
//! whole root file system, Python and the application in it. (Seen on the
//! 0.8.8 `pi0` image: its partition 1 from sector 2048, type 0x0c, volume
//! `SEEDSIGNROS`.)
//!
//! The image carries no version string outside its kernel, so the version
//! is the file name's (the release list's). What is checked here is that the
//! bytes are a card the Pi's firmware would boot: an MBR (or a bare volume)
//! whose first FAT partition holds a `config.txt` and the kernel it names.
//! rsemu's FAT reader (`rsemu_dev_bcm2835::fat`, the one its boot hand-off
//! reads the card with) does the reading.

use alloc::string::String;

use rsemu_dev_bcm2835::fat::Volume;

/// What [`parse`] found on a card image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdImage {
    /// The kernel `config.txt` names (`kernel=`), or the firmware's default
    /// for the Pi Zero, `kernel.img`.
    pub kernel: String,
    /// The kernel's length, in bytes.
    pub kernel_len: usize,
    /// The image's length, in bytes: the card's capacity when it goes in.
    pub len: usize,
}

/// The kernel file the Pi's firmware loads when `config.txt` names none (the
/// Raspberry Pi documentation, *config.txt*, "kernel": `kernel.img` on the
/// BCM2835 boards).
const DEFAULT_KERNEL: &str = "kernel.img";

/// The `kernel=` value of a `config.txt`: its last such line, as the
/// firmware reads the file top to bottom (section filters `[...]` are not
/// followed: SeedSigner's has none).
fn kernel_of(config: &[u8]) -> Option<String> {
    let text = core::str::from_utf8(config).ok()?;
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("kernel="))
        .map(|v| String::from(v.trim()))
        .next_back()
}

/// Recognise a Raspberry Pi boot card image. `Ok(None)`: not one (no MBR
/// with a FAT volume, or no `config.txt` on it), so another parser may try.
///
/// # Errors
///
/// [`crate::Error::BadImage`] when the volume has a `config.txt` but not the
/// kernel it names.
pub fn parse(bytes: &[u8]) -> crate::Result<Option<SdImage>> {
    if bytes.len() < 1024 {
        return Ok(None);
    }
    let read = |offset: u64, buf: &mut [u8]| -> bool {
        let Ok(at) = usize::try_from(offset) else {
            return false;
        };
        match at.checked_add(buf.len()).and_then(|end| bytes.get(at..end)) {
            Some(src) => {
                buf.copy_from_slice(src);
                true
            }
            None => false,
        }
    };
    let Some(volume) = Volume::open(&read) else {
        return Ok(None);
    };
    let Some(config) = volume.read_file("config.txt") else {
        return Ok(None);
    };
    let kernel = kernel_of(&config).unwrap_or_else(|| String::from(DEFAULT_KERNEL));
    let kernel_len = volume
        .read_file(&kernel)
        .ok_or(crate::Error::BadImage(
            "a Raspberry Pi boot card without the kernel its config.txt names",
        ))?
        .len();
    Ok(Some(SdImage {
        kernel,
        kernel_len,
        len: bytes.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_kernel_line() {
        let cfg = b"start_file=start_x.elf\n# Kernel location\nkernel=zImage\ngpu_mem=64\n";
        assert_eq!(kernel_of(cfg).as_deref(), Some("zImage"));
        assert_eq!(kernel_of(b"#kernel=x\n"), None);
        assert_eq!(kernel_of(b"kernel=a\nkernel=b\n").as_deref(), Some("b"));
    }

    #[test]
    fn not_a_card() {
        assert_eq!(parse(&[0u8; 4096]).unwrap(), None);
        assert_eq!(parse(b"PK\x03\x04").unwrap(), None);
    }

    /// A published image, when `WLTEMU_SEEDSIGNER_IMG` names one.
    #[test]
    #[cfg(feature = "std")]
    fn a_published_card() {
        let Some(path) = std::env::var_os("WLTEMU_SEEDSIGNER_IMG") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let img = parse(&bytes).unwrap().expect("a boot card");
        assert_eq!(img.kernel, "zImage");
        assert!(img.kernel_len > 1 << 20);
    }
}
