//! LNbits hardware wallet ("Bowser") images: what LNbits publishes, and the
//! flash a board boots from.
//!
//! Bowser (`lnbits/hardware-wallet`, MIT) is an Arduino-ESP32 sketch. Each
//! tagged release publishes, per board target, a zip for ESP Web Tools
//! (`Bowser-Wallet-v<version>-<target>.zip`; `Bowser-HWW-v0.8.0-<target>.zip`;
//! `Bowser-HWW-firmware-v0.7.1.zip`, the T-Display alone): the second-stage
//! bootloader, the partition table, `boot_app0.bin` (the Arduino core's OTA
//! data, selecting `app0`), the app `wallet.ino.bin`, a `manifest.json`
//! naming the offset of each, and `ESP_IMAGE_SHA256.txt`, the SHA-256 the
//! app image carries at its end (the value the device shows at its first
//! boot). The release's bare `.bin` asset is the app alone; the zip is what
//! a board's flash is written from, so the zip is the image here
//! (docs/wallets/lnbits.md, *Firmware*).
//!
//! The manifest is ESP Web Tools' (`tools/package_firmware.py`): `name`
//! (`Bowser Wallet — <target>`, `Bowser HWW` in 0.7.1), `version`, and one
//! build whose `chipFamily` is the SoC and whose `parts` are `{path,
//! offset}`. The flash is erased and each part written at its offset, as
//! the web installer does (`new_install_prompt_erase`).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::zip::Zip;
use crate::{Error, Result};

/// The board targets Bowser builds for (`tools/build_firmware.sh`), each
/// with the name its manifest and its board profile give it.
pub const TARGETS: &[&str] = &[
    "lilygo_tdisplay",
    "esp32_2432s028r",
    "esp32_3248s035r",
    "esp32_3248s035c",
    "waveshare_esp32_c6_lcd_1_3",
];

/// A Bowser release zip, as [`crate::firmware::identify`] found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LnbitsImage {
    /// The manifest's `version` (`0.8.3`).
    pub version: String,
    /// The board target ([`TARGETS`]): from the manifest's name, or, for
    /// 0.7.1, whose manifest names none, the T-Display (that tag's build
    /// workflow builds for `esp32:esp32:lilygo_t_display` alone).
    pub target: &'static str,
    /// The manifest's `chipFamily` (`ESP32`, `ESP32-C6`).
    pub chip: String,
    /// Each part's flash offset and bytes, in manifest order.
    pub parts: Vec<(u32, Vec<u8>)>,
    /// `ESP_IMAGE_SHA256.txt`, lower-case hex: the digest the app image
    /// carries, which the device shows at its first boot.
    pub app_sha256: Option<String>,
}

/// The most any one part may be: a 4 MiB board's flash.
const PART_MAX: u64 = 4 << 20;

/// Recognise a Bowser release zip: a zip whose `manifest.json` names
/// Bowser (`Bowser Wallet`, `Bowser HWW`). `Ok(None)` for anything else.
pub fn parse(bytes: &[u8]) -> Result<Option<LnbitsImage>> {
    if !bytes.starts_with(super::zip::MAGIC) {
        return Ok(None);
    }
    let zip = Zip::parse(bytes)?;
    let Some(m) = zip.find("manifest.json") else {
        return Ok(None);
    };
    let raw = zip.read_capped(bytes, m, 64 << 10)?;
    let Ok(man) = crate::json::parse(&raw) else {
        return Ok(None);
    };
    let name = man.get("name").str().unwrap_or("");
    if !name.starts_with("Bowser") {
        return Ok(None);
    }
    let target = match TARGETS.iter().copied().find(|t| name.ends_with(t)) {
        Some(t) => t,
        None if name == "Bowser HWW" => "lilygo_tdisplay",
        None => return Err(Error::BadImage("Bowser: the manifest names no known board")),
    };
    let version = String::from(man.get("version").str().unwrap_or(""));
    let build = man
        .get("builds")
        .arr()
        .first()
        .ok_or(Error::BadImage("Bowser: the manifest has no build"))?;
    let chip = String::from(build.get("chipFamily").str().unwrap_or(""));
    let mut parts = Vec::new();
    for p in build.get("parts").arr() {
        let path = p.get("path").str().unwrap_or("");
        let offset = p.get("offset").num().unwrap_or(-1.0);
        if !(0.0..PART_MAX as f64).contains(&offset) || offset != (offset as u32) as f64 {
            return Err(Error::BadImage(
                "Bowser: a part's offset is not in the flash",
            ));
        }
        let member = zip.find(path).ok_or(Error::BadImage(
            "Bowser: the manifest names a part the zip lacks",
        ))?;
        parts.push((offset as u32, zip.read_capped(bytes, member, PART_MAX)?));
    }
    if parts.is_empty() {
        return Err(Error::BadImage("Bowser: the manifest lists no parts"));
    }
    let app_sha256 = zip
        .find("ESP_IMAGE_SHA256.txt")
        .and_then(|m| zip.read_capped(bytes, m, 1024).ok())
        .and_then(|t| {
            let t = String::from_utf8(t).ok()?;
            let h = t.trim();
            (h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
                .then(|| h.to_ascii_lowercase())
        });
    Ok(Some(LnbitsImage {
        version,
        target,
        chip,
        parts,
        app_sha256,
    }))
}

impl LnbitsImage {
    /// The app image: the part at the first app slot, 0x10000 (the Arduino
    /// core's partition tables all start `app0` there).
    pub fn app(&self) -> Option<&[u8]> {
        self.parts
            .iter()
            .find(|(at, _)| *at == 0x10000)
            .map(|(_, b)| b.as_slice())
    }

    /// The whole flash (`size` bytes) of a board this release was installed
    /// on: erased, each part at its offset.
    pub fn flash(&self, size: usize) -> Result<Vec<u8>> {
        let mut f = vec![0xFF; size];
        for (at, bytes) in &self.parts {
            let at = *at as usize;
            let end = at
                .checked_add(bytes.len())
                .filter(|&e| e <= size)
                .ok_or(Error::BadImage(
                    "Bowser: a part runs past the end of the flash",
                ))?;
            f[at..end].copy_from_slice(bytes);
        }
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stored-only zip of `files` (PKWARE APPNOTE 4.3.7, 4.3.12, 4.3.16).
    pub(crate) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut dir = Vec::new();
        for (name, data) in files {
            let crc = super::super::zip::crc32(data);
            let local = out.len() as u32;
            let head = |sig: &[u8], out: &mut Vec<u8>, central: bool| {
                out.extend_from_slice(sig);
                if central {
                    out.extend_from_slice(&[20, 0]);
                }
                out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                out.extend_from_slice(&crc.to_le_bytes());
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                out.extend_from_slice(&(name.len() as u16).to_le_bytes());
                out.extend_from_slice(&[0, 0]);
            };
            head(b"PK\x03\x04", &mut out, false);
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(data);
            head(b"PK\x01\x02", &mut dir, true);
            // Comment length, disk, internal and external attributes.
            dir.extend_from_slice(&[0; 10]);
            dir.extend_from_slice(&local.to_le_bytes());
            dir.extend_from_slice(name.as_bytes());
        }
        let at = out.len() as u32;
        let n = files.len() as u16;
        out.extend_from_slice(&dir);
        out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&(dir.len() as u32).to_le_bytes());
        out.extend_from_slice(&at.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out
    }

    fn manifest(name: &str) -> Vec<u8> {
        alloc::format!(
            r#"{{"name":"{name}","version":"0.8.3","builds":[{{"chipFamily":"ESP32",
            "parts":[{{"path":"bootloader.bin","offset":4096}},{{"path":"wallet.ino.bin","offset":65536}}]}}]}}"#
        )
        .into_bytes()
    }

    #[test]
    fn recognises_a_release() {
        let z = zip(&[
            (
                "manifest.json",
                &manifest("Bowser Wallet \u{2014} lilygo_tdisplay"),
            ),
            ("bootloader.bin", b"\xe9boot"),
            ("wallet.ino.bin", b"\xe9app"),
            ("ESP_IMAGE_SHA256.txt", &[b'A'; 64]),
        ]);
        let img = parse(&z).unwrap().unwrap();
        assert_eq!(img.version, "0.8.3");
        assert_eq!(img.target, "lilygo_tdisplay");
        assert_eq!(img.chip, "ESP32");
        assert_eq!(img.app(), Some(&b"\xe9app"[..]));
        assert_eq!(img.app_sha256.as_deref(), Some(&*"a".repeat(64)));
        let f = img.flash(4 << 20).unwrap();
        assert_eq!(&f[0x1000..0x1005], b"\xe9boot");
        assert_eq!(&f[0x10000..0x10004], b"\xe9app");
        assert_eq!(f[0x8000], 0xFF);
        // 0.7.1's manifest names no board: the T-Display's.
        let z = zip(&[
            ("manifest.json", &manifest("Bowser HWW")),
            ("bootloader.bin", b"b"),
            ("wallet.ino.bin", b"a"),
        ]);
        assert_eq!(parse(&z).unwrap().unwrap().target, "lilygo_tdisplay");
        // Another zip is not Bowser's.
        let z = zip(&[("manifest.json", br#"{"name":"Other"}"#)]);
        assert!(parse(&z).unwrap().is_none());
        assert!(parse(b"\xe9").unwrap().is_none());
    }
}
