//! Input played out over virtual time, for the web panels: taps on a touch
//! surface and holds of a button, queued by one call and delivered at the
//! virtual instants they are due, as a scenario's `touch` and `hold` steps
//! would (a tap is a finger down 200 ms, then 800 ms before the next; the
//! timing the BitBox02 scenarios use, `keytime 200ms 800ms`).
//!
//! A page cannot time a press in virtual time itself (the tab's emulator
//! runs slower than the device, a server's at its own pace), and a person
//! holding a mouse button cannot put two fingers down: the BitBox02 panel
//! types on the device's keyboard and makes its two-finger confirm through
//! this, the KeepKey panel holds its button. Everything goes through
//! [`Wallet::input`], the seam every other input takes.

use alloc::collections::VecDeque;
use alloc::string::String;

use super::Attachment;
use crate::wallet::{InputEvent, Wallet};

/// How long a tap holds, in virtual nanoseconds.
pub const TAP_DOWN_NS: u64 = 200_000_000;
/// The pause after a tap.
pub const TAP_GAP_NS: u64 = 800_000_000;

/// Input events, each followed by how long until the next. A driver
/// [`Attachment`], pumped every millisecond.
#[derive(Debug, Default)]
pub struct Fingers {
    queue: VecDeque<(Option<InputEvent>, u64)>,
    now_ns: u64,
    ready_ns: u64,
}

impl Fingers {
    /// Events still to play.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Drop what is still queued.
    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Queue `ev`, then wait `then_ns` before the next.
    pub fn push(&mut self, ev: InputEvent, then_ns: u64) {
        self.queue.push_back((Some(ev), then_ns));
    }

    /// Nothing for `ns`: what comes next waits (for a screen to appear).
    pub fn pause(&mut self, ns: u64) {
        self.queue.push_back((None, ns));
    }

    /// A tap at (x, y).
    pub fn tap(&mut self, (x, y): (u16, u16)) {
        self.push(InputEvent::Touch { x, y, down: true }, TAP_DOWN_NS);
        self.push(InputEvent::Touch { x, y, down: false }, TAP_GAP_NS);
    }

    /// Button `index` held `hold_ns`, then `gap_ns` before the next.
    pub fn press(&mut self, index: u8, hold_ns: u64, gap_ns: u64) {
        self.push(InputEvent::Button { index, down: true }, hold_ns);
        self.push(InputEvent::Button { index, down: false }, gap_ns);
    }
}

impl Attachment for Fingers {
    fn pump(&mut self, wallet: &mut dyn Wallet) -> Result<(), String> {
        self.now_ns += 1_000_000;
        while self.now_ns >= self.ready_ns
            && let Some((ev, then)) = self.queue.pop_front()
        {
            if let Some(ev) = ev {
                wallet.input(ev);
            }
            self.ready_ns = self.now_ns + then;
        }
        Ok(())
    }

    fn describe(&self) -> String {
        "timed input (a web panel's taps and holds)".into()
    }

    fn as_any(&mut self) -> Option<&mut dyn core::any::Any> {
        Some(self)
    }

    fn as_any_ref(&self) -> Option<&dyn core::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queues_and_clears() {
        let mut f = Fingers::default();
        f.tap((10, 10));
        f.press(0, 1, 2);
        f.pause(5);
        assert_eq!(f.pending(), 5);
        f.clear();
        assert_eq!(f.pending(), 0);
    }
}
