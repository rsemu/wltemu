# Jade Plus: set up a new wallet, as `scenarios/jade-v1-1/new-wallet.wlt`
# does on the v1.1: Set Up Jade -> Begin Setup -> Create New Wallet, the
# twelve words read off the three pages and checked as a BIP-39 mnemonic,
# the confirmation quiz answered from them, USB chosen; over the RPC the
# state is then "unsaved" (`new-wallet.inc`).
#
#   wltemu script scenarios/jade-plus/new-wallet.wlt

model   jade-plus
image   fw:1.0.42
font    jade-plus.glyphs
env     BOARD JADE_V2

include ../jade-plus/new-wallet.inc
