//! **Stop-gap for rsemu#320**: the ESP32-S3's SENS block, where rsemu has
//! plain RAM, with its RTC SAR ADC conversions completing.
//!
//! Software starts a one-shot conversion on the RTC controller by setting
//! `SENS_MEAS1_START_SAR` (bit 17 of `SENS_SAR_MEAS1_CTRL2_REG`, +0x0C) or
//! `SENS_MEAS2_START_SAR` (bit 17 of `SENS_SAR_MEAS2_CTRL2_REG`, +0x30) and
//! polls the `DONE` bit (16) of the same register, the result in bits 15:0
//! (ESP-IDF `soc/esp32s3/include/soc/sens_reg.h`,
//! `hal/esp32s3/include/hal/adc_ll.h`, `adc_ll_rtc_start_convert` /
//! `adc_ll_rtc_convert_is_done`; Apache-2.0, read as data). ESP-IDF v5.3's
//! start-up runs the ADC's self-calibration that way (a binary search over
//! the calibration code), so on RAM a Jade Plus or Core built with it spins
//! there for ever.
//!
//! This region is storage, as rsemu's is, except that reading either
//! `CTRL2` register while its `START` bit is set shows `DONE` and a result
//! of 0: a conversion that finished at once. The calibration then settles
//! on a code, as it would on a quiet input. Not modelled: what a channel
//! reads (always 0), the temperature sensor, touch, the DAC.
//!
//! Delete this file when rsemu#320 is fixed in a released `rsemu-dev-esp32`.

use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;

use rsemu_core::device::{Device, DeviceClass, RealizeCtx, ResetKind};
use rsemu_core::error::BusError;
use rsemu_core::machine::validate::{ClassSchema, ClassTable};
use rsemu_core::machine::{Bindings, Instance};
use rsemu_core::props::Props;
use rsemu_core::space::{AccessConstraints, MemAttrs, MemOps, MemResult, Region, RegionRef};
use rsemu_core::state::{ChunkReader, ChunkWriter, Sink, Source};
use rsemu_core::sync::{LockRank, Mutex};
use rsemu_core::value::{Endian, Width};

use crate::board::Edit;

/// The class name a machine description writes.
pub(crate) const CLASS_NAME: &str = "wltemu.esp32s3-sens";

/// The edit to rsemu's `esp32s3` machine that puts this part where its RAM
/// stand-in for SENS was.
pub(crate) const EDIT: Edit = Edit {
    find: "  object sens      \"ram\" { size = 1K }    # 0x60008800: SENS\n",
    replace: "  # Stop-gap for rsemu#320: SENS's RTC ADC conversions complete\n  \
              # (src/wallet/esp32fix/s3sens.rs).\n  \
              object sens      \"wltemu.esp32s3-sens\" { }\n",
    why: "SENS behind the ADC-conversion stop-gap (rsemu#320)",
};

/// The snapshot chunk version: the stored words.
const STATE_VERSION: u32 = 1;

/// The block's size (as the machine maps `sens`).
const SIZE: usize = 0x400;

/// `SENS_SAR_MEAS1_CTRL2_REG` and `SENS_SAR_MEAS2_CTRL2_REG`.
const MEAS_CTRL2: [usize; 2] = [0x0c, 0x30];
const START: u32 = 1 << 17;
const DONE: u32 = 1 << 16;

/// The register file.
struct Regs {
    bytes: Mutex<Vec<u8>>,
}

impl fmt::Debug for Regs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Esp32s3Sens").finish_non_exhaustive()
    }
}

impl MemOps for Regs {
    fn read(&self, offset: u64, dst: &mut [u8], _attrs: MemAttrs) -> MemResult {
        let at = usize::try_from(offset).map_err(|_| BusError::BadAccess)?;
        let b = self.bytes.lock();
        let src = b.get(at..at + dst.len()).ok_or(BusError::BadAccess)?;
        dst.copy_from_slice(src);
        // A conversion started is a conversion done, its result 0.
        for reg in MEAS_CTRL2 {
            let word = u32::from_le_bytes([b[reg], b[reg + 1], b[reg + 2], b[reg + 3]]);
            if word & START == 0 {
                continue;
            }
            let shown = ((word | DONE) & !0xffff).to_le_bytes();
            for (i, d) in dst.iter_mut().enumerate() {
                if let Some(k) = (at + i).checked_sub(reg).filter(|k| *k < 4) {
                    *d = shown[k];
                }
            }
        }
        Ok(())
    }

    fn write(&self, offset: u64, src: &[u8], _attrs: MemAttrs) -> MemResult {
        let at = usize::try_from(offset).map_err(|_| BusError::BadAccess)?;
        let mut b = self.bytes.lock();
        b.get_mut(at..at + src.len())
            .ok_or(BusError::BadAccess)?
            .copy_from_slice(src);
        Ok(())
    }

    fn constraints(&self) -> AccessConstraints {
        AccessConstraints::word(Width::U32, Endian::Little).with_widths(Width::U8, Width::U32)
    }
}

/// The device the machine holds.
#[derive(Debug)]
struct Part {
    regs: Arc<Regs>,
    region: RegionRef,
}

impl Part {
    fn new(props: &Props) -> rsemu_core::Result<Part> {
        props.reader().finish()?;
        let regs = Arc::new(Regs {
            bytes: Mutex::with_rank(LockRank::LEAF, alloc::vec![0; SIZE]),
        });
        let region = Arc::new(Region::io(
            "sens",
            SIZE as u64,
            Arc::clone(&regs) as Arc<dyn MemOps>,
        ));
        Ok(Part { regs, region })
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: STATE_VERSION,
    summary: "stop-gap for rsemu#320: the ESP32-S3's SENS as storage, its RTC ADC conversions completing at once",
    properties: &[],
    construct: |props| Ok(Box::new(Part::new(props)?)),
};

impl Device for Part {
    fn class(&self) -> &'static DeviceClass {
        &CLASS
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        Ok(())
    }

    fn reset(&self, _kind: ResetKind) {
        self.regs.bytes.lock().fill(0);
    }

    fn region(&self, name: &str) -> Option<RegionRef> {
        matches!(name, "" | "regs").then(|| Arc::clone(&self.region))
    }

    fn save(&self, w: &mut ChunkWriter<'_>) -> rsemu_core::Result<()> {
        w.write_bytes(&self.regs.bytes.lock())
    }

    fn load(&self, r: &mut ChunkReader<'_>) -> rsemu_core::Result<()> {
        let b = r.read_bytes()?;
        if b.len() != SIZE {
            return Err(rsemu_core::Error::Property(alloc::format!(
                "{CLASS_NAME}: a saved block of {} bytes",
                b.len()
            )));
        }
        *self.regs.bytes.lock() = b.to_vec();
        Ok(())
    }
}

impl Instance for Part {}

/// Add the class to a build.
pub(crate) fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut ClassTable,
    bindings: &mut Bindings,
) -> rsemu_core::Result<()> {
    registry.add(&CLASS)?;
    classes.insert(ClassSchema::new(CLASS_NAME).region("").region("regs"));
    bindings.bind(CLASS_NAME, |props| Ok(Arc::new(Part::new(props)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_started_conversion_reads_done() {
        let p = Part::new(&Props::default()).unwrap();
        let rd = |off: u64| {
            let mut b = [0u8; 4];
            p.regs.read(off, &mut b, MemAttrs::DEFAULT).unwrap();
            u32::from_le_bytes(b)
        };
        let wr = |off: u64, v: u32| {
            p.regs
                .write(off, &v.to_le_bytes(), MemAttrs::DEFAULT)
                .unwrap()
        };
        wr(0x0c, 0x1234);
        assert_eq!(rd(0x0c), 0x1234);
        wr(0x0c, START | 0x1234);
        assert_eq!(rd(0x0c), START | DONE);
        wr(0x30, START);
        assert_eq!(rd(0x30), START | DONE);
        wr(0x30, 0);
        assert_eq!(rd(0x30), 0);
        wr(0x40, 0xdead_beef);
        assert_eq!(rd(0x40), 0xdead_beef);
    }
}
