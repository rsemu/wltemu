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

The wire-protocol scenarios speak the Trezor Host Protocol (THP), the only protocol the Safe 7 has: wltemu is the host (`trezor start thp`), learned black-box from the published images and the device's answers (docs/wallets/trezor.md, *Safe 7: THP*). Each pairs first (`pair.inc`): the device asks to allow the host, shows a six-digit code that the scenario reads off the screen and types into the host, and CPace over it binds the channel; then a credential and the end of pairing. `home.inc` is the boot to the home screen they share.

| scenario | what it proves |
|---|---|
| `pair.wlt` | The channel, the Noise handshake and code-entry pairing (`verified=true`: the device's revealed secret opens its commitment and gives the code read), then `GetFeatures` on the seedless session (`initialized=false`), and `ThpCreateNewSession` refused (`NotInitialized`). |
| `onboarding.wlt` | `ResetDevice` (12 words): the terms held, the host's entropy, the backup intro, the 12 words read off the screen one to a page, "I wrote down all 12 words in order" held, the three-question check answered by tapping the right word. The words are a valid BIP-39 mnemonic and derive the address the device reports on a session with the seed. |
| `restore.wlt` | `RecoveryDevice`: "abandon x11 about" typed on the multi-tap keyboard (`recover-abandon.inc`), then addresses and the account xpub on a new session, checked by wltemu's BIP-32. |
| `passphrase.wlt` | Passphrase protection turned on (`ApplySettings`, confirmed on the device), then a session with the passphrase "TREZOR" (`ThpCreateNewSession passphrase=TREZOR`): its address checked against BIP-39 with that passphrase. |
| `sign-message.wlt` | `SignMessage` confirmed on the device; the signature verified. |
| `sign-btc.wlt` | A transaction signed: the recipient, the amount and the total confirmed on the device, the signed transaction checked. |
| `reconnect.wlt` | Connecting again with the pairing credential: a new channel in the same boot ("paired, autoconnect", no question; the device answers "transport busy" once and the host sends again); after a replug ("paired", "Allow wltemu on wltemu to connect with this Trezor?" confirmed) an autoconnect credential asked for and confirmed; after another replug, connected with no question. The device's static key checked against the credential's each time. |
| `retransmit.wlt` | THP's retransmissions: the host's ACK lost (the device sends Features again; taken once), the device's ACK lost (the host sends GetFeatures again; the device drops the copy), and the channel carries on. |
| `unlock.wlt` | A PIN set (ChangePin: the shuffled keypad read off the screen, `pin.inc`) and the device locked; a new connection refused "device locked" (`ThpTransportError code=5`); then one asking to unlock in its handshake: "Enter PIN" on the device, the handshake completes with the credential, Features says unlocked and a new session gives the seed's address. |

```sh
wltemu matrix --model trezor-t3w1 --versions all --jobs 3 --scenario first-screen.wlt,suspend.wlt,pair.wlt,onboarding.wlt,restore.wlt,passphrase.wlt,sign-message.wlt,sign-btc.wlt,reconnect.wlt,retransmit.wlt,unlock.wlt
```

The font `trezor-t3w1.glyphs` is learned from these screens and kept in the local glyph repository (`~/.local/share/wltemu/glyphs/`). It is never published: it is a render of the vendor's fonts.
