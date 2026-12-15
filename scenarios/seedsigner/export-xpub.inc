# SeedSigner on the Raspberry Pi Zero: from a seed's options (its
# fingerprint for a title, the first entry selected) to its native segwit
# account key, read off the QR code SeedSigner shows into $XPUB:
# `[<fingerprint>/84h/0h/0h]zpub...`, the key with its origin. Shared by
# `restore.wlt` and `passphrase.wlt` (`include export-xpub.inc`).
#
# Export xpub -> Single Sig -> Native Segwit; then, from 0.8.7, the QR
# code's format (Static, the key as text). Before 0.8.7 it asks for a
# coordinator instead (the default list: BlueWallet, Nunchuk, Sparrow,
# Specter Desktop), whose format the QR code takes: Specter Desktop is
# picked, whose code is the same text cut into `pMofN` parts and animated
# (`SpecterXPubQrEncoder`, models/encode_qr.py), read back whole by
# `capture XPUB qr parts`. SeedSigner warns about privacy, shows the key's
# details, then the QR code.

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

# Export xpub, the second entry ("Export Xpub" before 0.8.5).
press   down
wait    region 14 95 212 28 ~ "Export"   within 10s
settle  500ms                             within 10s
press   press
wait    region 14 113 212 27 ~ "Single Sig"   within 30s
settle  500ms                             within 10s
press   press
# The script types: a list under the title (Native Segwit at y 131), a
# bottom list on 0.6.0 (at y 164).
repeat  300
  run   100ms
  break if region 14 131 212 27 ~ "Native Segwit"
  break if region 14 164 212 27 ~ "Native Segwit"
end
settle  500ms                             within 10s
press   press

# 0.8.7 and later: Xpub QR Format. Earlier: the coordinators.
repeat  60
  run   500ms
  break if screen ~ "Xpub QR Format"
  break if region 14 185 212 28 ~ "Specter Desktop"
end
settle  500ms                             within 10s
repeat  1
  break if region 14 185 212 28 !~ "Specter Desktop"
  repeat 3
    press down
    settle 500ms                          within 10s
  end
  png   seedsigner-xpub-coordinator.png
  press press
end
repeat  1
  break if screen !~ "Xpub QR Format"
  press down
  wait  region 14 204 212 27 ~ "Static"   within 10s
  settle 500ms                            within 10s
  press press
end

# The privacy warning and the details pulse an orange frame, so the screen
# never settles: wait for their text instead. The pulse keeps SeedSigner
# drawing, and on 0.6.0 a press can come while it does and not be read:
# each press is made again if its screen has not gone 10 s later.
wait    region 50 10 185 28 ~ "Caution"   within 30s
run     500ms
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Caution"
  end
  break if region 50 10 185 28 !~ "Caution"
end
wait    region 50 10 185 28 ~ "Xpub Details" within 60s
run     2s
png     seedsigner-xpub-details.png

# The QR code of the key with its origin: one code, or Specter's parts.
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Xpub Details"
  end
  break if region 50 10 185 28 !~ "Xpub Details"
end
run     2s
png     seedsigner-xpub-qr.png
capture XPUB qr parts                     within 60s
