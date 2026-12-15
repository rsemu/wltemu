//! **Stop-gap for rsemu#312**: a snapshot the DCMI has been armed
//! for is completed even when software clears `CAPTURE` before the frame
//! ends.
//!
//! The Cardware firmware takes a picture with ST's HAL as
//! `HAL_DCMI_Start_DMA(.., DCMI_MODE_SNAPSHOT, ..)` immediately followed by
//! `HAL_DCMI_Suspend` and `HAL_DCMI_Stop` (ov2640.cpp,
//! `OV2640_CaptureSnapshot`). Both clear `DCMI_CR.CAPTURE` and then poll it
//! until it reads zero, for up to a second ("Check if the DCMI capture
//! effectively disabled", stm32h7xx_hal_dcmi.c), and only then disable the
//! interface and abort the DMA. The device scans QR codes this way, so on
//! silicon the bit stays set, and the frame is captured, until the snapshot
//! ends. RM0433 §34.7.1 says so for continuous mode ("the bit will be
//! effectively cleared after the frame end") and is silent on snapshot
//! mode; rsemu's `st.dcmi` 0.3.3 defers the clear in continuous mode only,
//! and in snapshot mode drops the capture on the spot, so the firmware
//! never sees a frame.
//!
//! Until rsemu defers it in snapshot mode too, this region sits where
//! `DCMI_BASE` is mapped and passes every access through to `st.dcmi`'s own
//! registers, except a write to `CR` that clears `CAPTURE` while `CR`
//! still has `CAPTURE` and `CM` (snapshot) set and `ENABLE` stays set: that
//! write goes through with `CAPTURE` kept, and the DCMI clears it itself at
//! the end of the snapshot (§34.5.4), which ends the HAL's wait as on the
//! device. Whether the part also waits for a frame that has not started yet
//! is not documented [?]; the firmware's arming and clearing come
//! microseconds apart, so on the device it must.
//!
//! Delete this file when rsemu#312 is fixed in a released
//! `rsemu-dev-stm32`.

use alloc::boxed::Box;
use alloc::sync::Arc;
use core::fmt;

use rsemu_core::Captured;
use rsemu_core::device::{Device, DeviceClass, RealizeCtx, ResetKind};
use rsemu_core::error::BusError;
use rsemu_core::machine::validate::{ClassSchema, ClassTable};
use rsemu_core::machine::{Bindings, Instance};
use rsemu_core::props::Props;
use rsemu_core::space::{
    AccessConstraints, MemAttrs, MemOps, MemResult, Region, RegionKind, RegionRef,
};
use rsemu_core::sync::{LockRank, Mutex};
use rsemu_core::value::{Endian, Width};

/// The class name a machine description writes.
pub const CLASS_NAME: &str = "cardware.dcmi-snapshot";

/// The snapshot chunk version (nothing is saved: the shim holds no state).
const STATE_VERSION: u32 = 1;

/// `DCMI_CR` and its bits (RM0433 §34.7.1).
const CR: u64 = 0x00;
const CR_CAPTURE: u32 = 1 << 0;
const CR_CM: u32 = 1 << 1;
const CR_ENABLE: u32 = 1 << 14;
/// The register block's size (`DCMI_BASE` to `DCMI_DR`, as the MCU file
/// maps it).
const SIZE: u64 = 0x2c;

/// The registers in front of `st.dcmi`'s.
pub(crate) struct Shim {
    inner: Mutex<Option<Arc<dyn MemOps>>>,
}

impl fmt::Debug for Shim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DcmiSnapshot").finish_non_exhaustive()
    }
}

impl Shim {
    fn inner(&self) -> Option<Arc<dyn MemOps>> {
        self.inner.lock().clone()
    }

    /// Point the shim at the DCMI's register block (the `regs` region of
    /// the device at `path`).
    pub(crate) fn attach(&self, machine: &rsemu_core::machine::Machine, path: &str) -> bool {
        let Some(region) = machine.device(path).and_then(|d| d.device().region("regs")) else {
            return false;
        };
        let RegionKind::Io(ops) = region.kind() else {
            return false;
        };
        *self.inner.lock() = Some(Arc::clone(ops));
        true
    }
}

impl MemOps for Shim {
    fn read(&self, offset: u64, dst: &mut [u8], attrs: MemAttrs) -> MemResult {
        match self.inner() {
            Some(ops) => ops.read(offset, dst, attrs),
            None => Err(BusError::BadAccess),
        }
    }

    fn write(&self, offset: u64, src: &[u8], attrs: MemAttrs) -> MemResult {
        let Some(ops) = self.inner() else {
            return Err(BusError::BadAccess);
        };
        if offset == CR && src.len() == 4 && !attrs.debug {
            let mut value = u32::from_le_bytes([src[0], src[1], src[2], src[3]]);
            let mut now = [0u8; 4];
            ops.read(CR, &mut now, MemAttrs::DEBUG)?;
            let now = u32::from_le_bytes(now);
            let snapshot = now & (CR_CAPTURE | CR_CM | CR_ENABLE) == CR_CAPTURE | CR_CM | CR_ENABLE;
            if snapshot && value & CR_CAPTURE == 0 && value & CR_ENABLE != 0 {
                value |= CR_CAPTURE;
            }
            return ops.write(CR, &value.to_le_bytes(), attrs);
        }
        ops.write(offset, src, attrs)
    }

    fn constraints(&self) -> AccessConstraints {
        AccessConstraints::word(Width::U32, Endian::Little).with_widths(Width::U8, Width::U32)
    }
}

/// The device the machine holds.
#[derive(Debug)]
struct Part {
    shim: Arc<Shim>,
    region: RegionRef,
}

impl Part {
    fn new(props: &Props) -> rsemu_core::Result<Part> {
        props.reader().finish()?;
        let shim = Arc::new(Shim {
            inner: Mutex::with_rank(LockRank::LEAF, None),
        });
        let region = Arc::new(Region::io(
            "dcmi",
            SIZE,
            Arc::clone(&shim) as Arc<dyn MemOps>,
        ));
        Ok(Part { shim, region })
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: STATE_VERSION,
    summary: "stop-gap for rsemu#312: a DCMI snapshot completes when software clears CAPTURE before its end",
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

    fn reset(&self, _kind: ResetKind) {}

    fn region(&self, name: &str) -> Option<RegionRef> {
        matches!(name, "" | "regs").then(|| Arc::clone(&self.region))
    }
}

impl Instance for Part {}

/// Add the class to a build; every shim built is kept in `built`, for the
/// board to [`Shim::attach`] once the machine stands.
pub(crate) fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut ClassTable,
    bindings: &mut Bindings,
    built: Arc<Captured<Shim>>,
) -> rsemu_core::Result<()> {
    registry.add(&CLASS)?;
    classes.insert(ClassSchema::new(CLASS_NAME).region("").region("regs"));
    bindings.bind(CLASS_NAME, move |props| {
        let part = Part::new(props)?;
        built.push(&part.shim);
        Ok(Arc::new(part))
    })
}
