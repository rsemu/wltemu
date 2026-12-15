//! The Batch 2 board's bootloader stand-in: a few instructions of our own in
//! the bootloader's place, which set up what Foundation's bootloader leaves
//! behind for the firmware and then start it (docs/wallets/passport.md,
//! *Passport (Batch 2)*). **A declared stand-in**: no bootloader is
//! published, and this is not one; it only puts the board in the state the
//! firmware is observed to expect.
//!
//! What the firmware expects, black-box (v2.4.0, from a run and from the
//! image's code): its LCD driver writes `CASET`, `RASET` and `RAMWR` and
//! 5-6-5 pixels, high byte first, over SPI1 with `LCD_SCS` (PA15) and
//! `LCD_D/C` (PE15) switched through their `BSRR`s, and its `init` only sets
//! up SPI1 (`HAL_SPI_Init`: master, software NSS, 8-bit frames). It never
//! configures those pins' modes, nor `LCD_RESET` (PA8) or `BKLED_EN` (PB8),
//! and never sends the controller a command that wakes it (`SLPOUT`,
//! `COLMOD`, `DISPON`): a controller left in its reset state stays asleep
//! and the screen dark. So the bootloader must leave the pins outputs and
//! the controller awake and set up, as it would after drawing its own
//! screens.
//!
//! The stand-in does that with the board's own hardware, as a bootloader
//! does: GPIO modes, then the commands down SPI1 to the controller, then
//! VTOR, the stack pointer and a jump to the firmware's reset handler. The
//! commands are the ST7789's (Sitronix ST7789VW datasheet §9.1): `SLPOUT`,
//! `COLMOD` 5-6-5 (`55h`, what the firmware's pixels are), `MADCTL` `00h`
//! (portrait, as the firmware's 240 x 320 window is) [?], `INVON` (IPS glass
//! shows true colours inverted, as on every ST7789 IPS module) [?] and
//! `DISPON`. What the real bootloader sends besides (gamma, porch and power
//! settings, `TEON`) is not known; none of it changes the picture in the
//! model. Register addresses and bits from RM0433 (RCC §8.7, GPIO §11.4,
//! SPI §50.11).
//!
//! The code is a table walker, assembled from this source (GNU as, Thumb-2,
//! Cortex-M7):
//!
//! ```text
//!         .org 0x40
//! start:  ldr   r0, =0x08000100      @ the table
//! 1:      ldr   r1, [r0], #4         @ an address, its low bits the op
//!         cbz   r1, 4f               @ 0 ends the table
//!         ldr   r2, [r0], #4         @ a value, or a mask
//!         tst   r1, #1
//!         bne   3f                   @ bit 0: wait for any bit of the mask
//!         tst   r1, #2
//!         bne   2f                   @ bit 1: a byte store
//!         str   r2, [r1]
//!         b     1b
//! 2:      bic   r1, r1, #2
//!         strb  r2, [r1]
//!         b     1b
//! 3:      bic   r1, r1, #1
//! 5:      ldr   r3, [r1]
//!         tst   r3, r2
//!         beq   5b
//!         b     1b
//! 4:      ldr   r0, [r0]             @ the firmware's vector table
//!         ldr   r1, =0xE000ED08      @ VTOR
//!         str   r0, [r1]
//!         dsb
//!         isb
//!         ldr   r1, [r0]
//!         msr   msp, r1
//!         ldr   r1, [r0, #4]
//!         bx    r1
//! ```

use alloc::vec::Vec;

/// Where the stand-in sits: the bootloader's place, the start of flash.
pub const BASE: u32 = 0x0800_0000;
/// Where its table starts.
const TABLE: u32 = BASE + 0x100;

/// Its vector table (an initial stack in DTCM, the reset handler at `+0x40`)
/// and its code, as assembled from the source above.
const CODE: [u8; 0x90] = {
    let mut c = [0u8; 0x90];
    let vectors: [u8; 8] = [0x00, 0x00, 0x02, 0x20, 0x41, 0x00, 0x00, 0x08];
    let code: [u8; 0x50] = [
        0x11, 0x48, 0x50, 0xf8, 0x04, 0x1b, 0x99, 0xb1, 0x50, 0xf8, 0x04, 0x2b, 0x11, 0xf0, 0x01,
        0x0f, 0x08, 0xd1, 0x11, 0xf0, 0x02, 0x0f, 0x01, 0xd1, 0x0a, 0x60, 0xf2, 0xe7, 0x21, 0xf0,
        0x02, 0x01, 0x0a, 0x70, 0xee, 0xe7, 0x21, 0xf0, 0x01, 0x01, 0x0b, 0x68, 0x13, 0x42, 0xfc,
        0xd0, 0xe8, 0xe7, 0x00, 0x68, 0x06, 0x49, 0x08, 0x60, 0xbf, 0xf3, 0x4f, 0x8f, 0xbf, 0xf3,
        0x6f, 0x8f, 0x01, 0x68, 0x81, 0xf3, 0x08, 0x88, 0x41, 0x68, 0x08, 0x47, 0x00, 0x01, 0x00,
        0x08, 0x08, 0xed, 0x00, 0xe0,
    ];
    let mut i = 0;
    while i < vectors.len() {
        c[i] = vectors[i];
        i += 1;
    }
    let mut i = 0;
    while i < code.len() {
        c[0x40 + i] = code[i];
        i += 1;
    }
    c
};

/// One step of the table.
#[derive(Debug, Clone, Copy)]
enum Op {
    /// A word store.
    Word(u32, u32),
    /// A byte store.
    Byte(u32, u8),
    /// Wait until the word at the address has a bit of the mask set.
    Wait(u32, u32),
}

const RCC: u32 = 0x5802_4400;
const RCC_AHB4ENR: u32 = RCC + 0xE0;
const RCC_APB2ENR: u32 = RCC + 0xF0;
const GPIOA: u32 = 0x5802_0000;
const GPIOB: u32 = 0x5802_0400;
const GPIOE: u32 = 0x5802_1000;
const MODER: u32 = 0x00;
const BSRR: u32 = 0x18;
const AFRL: u32 = 0x20;
const SPI1: u32 = 0x4001_3000;
const SPI_CR1: u32 = SPI1;
const SPI_CFG1: u32 = SPI1 + 0x08;
const SPI_CFG2: u32 = SPI1 + 0x0C;
const SPI_SR: u32 = SPI1 + 0x14;
const SPI_TXDR: u32 = SPI1 + 0x20;
/// `SR.TXC`: the Tx FIFO empty and the bus idle (an endless transfer).
const TXC: u32 = 1 << 12;

/// The controller set-up: each command and its parameters (ST7789VW §9.1).
const PANEL: &[(u8, &[u8])] = &[
    (0x11, &[]),     // SLPOUT
    (0x3A, &[0x55]), // COLMOD: 16 bits a pixel, 5-6-5
    (0x36, &[0x00]), // MADCTL: portrait, top to bottom, left to right [?]
    (0x21, &[]),     // INVON [?]
    (0x29, &[]),     // DISPON
];

fn ops() -> Vec<Op> {
    use Op::{Byte, Wait, Word};
    // The pins: PA5 and PA7 SPI1's SCK and MOSI (AF5); PA8 LCD_RESET and
    // PA15 LCD_SCS outputs, high (out of reset, deselected); PE15 LCD_D/C an
    // output; PB8 BKLED_EN an output, high (the backlight on). The reset
    // values of the modes are RM0433's (GPIOA 0xABFFFFFF, GPIOB 0xFFFFFEBF,
    // GPIOE 0xFFFFFFFF).
    let mode = |reset: u32, pins: &[(u32, u32)]| {
        pins.iter().fold(reset, |m, &(pin, v)| {
            (m & !(3 << (2 * pin))) | (v << (2 * pin))
        })
    };
    let mut o = alloc::vec![
        Word(RCC_AHB4ENR, (1 << 0) | (1 << 1) | (1 << 4)),
        Word(RCC_APB2ENR, 1 << 12),
        Word(GPIOA + BSRR, (1 << 15) | (1 << 8)),
        Word(
            GPIOA + MODER,
            mode(0xABFF_FFFF, &[(5, 2), (7, 2), (8, 1), (15, 1)])
        ),
        Word(GPIOA + AFRL, (5 << 20) | (5 << 28)),
        Word(GPIOE + BSRR, 1 << 15),
        Word(GPIOE + MODER, mode(0xFFFF_FFFF, &[(15, 1)])),
        Word(GPIOB + BSRR, 1 << 8),
        Word(GPIOB + MODER, mode(0xFFFF_FEBF, &[(8, 1)])),
        // SPI1: 8-bit frames at pclk/8, master, software slave select held
        // inactive, transmit only, an endless transfer.
        Word(SPI_CFG1, (2 << 28) | 7),
        Word(SPI_CFG2, (1 << 26) | (1 << 22) | (1 << 17)),
        Word(SPI_CR1, 1 << 12),
        Word(SPI_CR1, (1 << 12) | 1),
        Word(SPI_CR1, (1 << 12) | (1 << 9) | 1),
    ];
    for &(cmd, params) in PANEL {
        o.push(Word(GPIOA + BSRR, 1 << (15 + 16)));
        o.push(Word(GPIOE + BSRR, 1 << (15 + 16)));
        o.push(Byte(SPI_TXDR, cmd));
        o.push(Wait(SPI_SR, TXC));
        o.push(Word(GPIOE + BSRR, 1 << 15));
        for &p in params {
            o.push(Byte(SPI_TXDR, p));
            o.push(Wait(SPI_SR, TXC));
        }
        o.push(Word(GPIOA + BSRR, 1 << 15));
    }
    // SPI1 off again, as the firmware's HAL_SPI_Init would find it.
    o.push(Word(SPI_CR1, 0));
    o
}

/// Write the stand-in into `flash` (which starts at [`BASE`]): it starts
/// the firmware whose vector table is at `vectors`.
pub fn write(flash: &mut [u8], vectors: u32) {
    flash[..CODE.len()].copy_from_slice(&CODE);
    let mut at = (TABLE - BASE) as usize;
    let mut put = |w: u32| {
        flash[at..at + 4].copy_from_slice(&w.to_le_bytes());
        at += 4;
    };
    for op in ops() {
        match op {
            Op::Word(a, v) => {
                put(a);
                put(v);
            }
            Op::Byte(a, v) => {
                put(a | 2);
                put(u32::from(v));
            }
            Op::Wait(a, m) => {
                put(a | 1);
                put(m);
            }
        }
    }
    put(0);
    put(vectors);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_fits_below_the_secrets_page() {
        let mut flash = alloc::vec![0xffu8; 256 << 10];
        write(&mut flash, 0x0804_0800);
        // The reset vector is the code's first instruction, Thumb.
        assert_eq!(&flash[4..8], &0x0800_0041u32.to_le_bytes());
        // The table ends with 0 and the firmware's vector table; the
        // literal pool points at the table.
        let end = 0x100 + ops().len() * 8;
        assert_eq!(&flash[end..end + 8], &[0, 0, 0, 0, 0x00, 0x08, 0x04, 0x08]);
        assert_eq!(&flash[0x88..0x8c], &TABLE.to_le_bytes());
        assert!(end + 8 < 0x3_FF00);
    }
}
