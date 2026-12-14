# Trezor Safe 7 scenarios

These scenarios run real Safe 7 firmware in the emulator. Each one boots a stock image on the bootloader its release names (`bootloader auto`: wltemu makes the unpublished 2.1.14, 2.1.15 and 2.1.17 from the copy each release carries). It drives the touch screen and reads the TFT with the glyph matcher. The runs are offline and deterministic.

The emulator mints the unit's pairing secrets per seed and provisions them as a factory would:

- the BLE pairing key in the nRF52832's Zephyr settings, and records 1 and 2 of the flash secret area;
- the TROPIC01's static key and its pairing slots 1 and 2, a CHIP_ID from a batch the firmware knows, and an R-Config with no firmware update in progress.

Record 0 is held back as a stop-gap (rsemu#272). With it present the firmware tries to update the TROPIC01's firmware, which rsemu's part cannot take.

See docs/wallets/trezor.md, *Safe 7*.

| scenario | what it proves |
|---|---|
| `first-screen.wlt` | Power-on to the welcome screen ("Trezor / Safe / 7"). Then the home screen, with its label read ("Safe 7": in the top bar from 2.11.1, large on 2.11.0). The menu button tapped opens the device menu ("Pair & Connect", "Settings", "Power", read), and its close button goes back. This needs the BLE authentication, the TROPIC01 session and touch (PC3) all working. Last, the host: the device enumerates on USB, and a plain `Initialize` is answered with `Failure` `InvalidProtocol` (the Safe 7 speaks only THP). |
| `suspend.wlt` | From the home screen, the power button suspends the device (the screen goes dark). A second press wakes it: the firmware resets the BLE part and the OPTIGA (PD10) and restarts into the bootloader, which hands back to the firmware's home screen, label read, no error screen. |

No wire-protocol scenario runs yet. The device enumerates, but every release speaks only the Trezor Host Protocol (THP): a channel, a Noise handshake and pairing before any message. wltemu's host does not speak it yet. It has to be learned black-box, because Trezor's specification and trezorlib are off limits.

```sh
wltemu matrix --model trezor-t3w1 --versions all --jobs 3 --scenario first-screen.wlt,suspend.wlt
```

The font `trezor-t3w1.glyphs` is learned from these screens and kept in the local glyph repository (`~/.local/share/wltemu/glyphs/`). It is never published: it is a render of the vendor's fonts.
