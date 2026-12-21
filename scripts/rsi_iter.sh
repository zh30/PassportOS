#!/bin/sh
# One RSI iteration: build, flash (no --erase-all), run the console bench.
#   scripts/rsi_iter.sh <label>
set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
LABEL="${1:-run}"
PORT="${PORT:-$(ls /dev/cu.usbmodem* | head -1)}"
PY="${PY:-/tmp/rsi-venv/bin/python}"
cd "$ROOT"
cargo build -p passport-os --release --target riscv32imc-unknown-none-elf 2>&1 | grep -E "^error|Finished" >&2
BIN="$ROOT/target/riscv32imc-unknown-none-elf/release/passport-os"
espflash save-image --chip esp32c3 --flash-size 8mb "$BIN" /tmp/rsi_img.bin 2>&1 | grep "App/part" >&2
espflash flash --chip esp32c3 --port "$PORT" --flash-size 8mb --flash-mode dio --flash-freq ${FLASH_FREQ:-80mhz} \
  --partition-table "$ROOT/partitions.csv" "$BIN" 2>&1 | grep -E "completed|rror" >&2
sleep 5
"$PY" "$ROOT/scripts/rsi_console.py" "$PORT" lcd > "/tmp/rsi_$LABEL.txt"
"$PY" "$ROOT/scripts/rsi_console.py" "$PORT" bench >> "/tmp/rsi_$LABEL.txt"
grep -E "perf\] |perf\]|panic|Guru|stall #|rst:|failed" "/tmp/rsi_$LABEL.txt" || true
