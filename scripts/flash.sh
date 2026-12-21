#!/bin/sh
# Flash PassportOS into the factory app slot. Does not --erase-all (keeps cardid + Recovery).
set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/target/riscv32imc-unknown-none-elf/release/passport-os"
if [ ! -f "$BIN" ]; then
  echo "build first: cargo build -p passport-os --release --target riscv32imc-unknown-none-elf" >&2
  exit 1
fi
# DIO only (QIO boot-loops). 80 MHz DIO measured stable; XIP fetch is the
# CPU bottleneck, so 40 MHz costs ~35% on live paints.
exec espflash flash --flash-size 8mb --flash-mode dio --flash-freq 80mhz --partition-table "$ROOT/partitions.csv" --monitor "$BIN"
