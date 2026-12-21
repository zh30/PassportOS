#!/usr/bin/env python3
"""Drive the PassportOS USB console with a fixed scenario and print replies.

    python scripts/rsi_console.py [/dev/cu.usbmodemXXXX] [scenario]

Scenarios are lists of (command, seconds-to-listen). Output is the raw
console text so an RSI pass can diff `perf` lines between firmware builds.
"""
import glob
import sys
import time

import serial

SCENARIOS = {
    "smoke": [("status", 0.5), ("perf", 0.5)],
    "lcd": [("radio off", 1.0), ("launcher", 0.5)] + [("perf lcd", 0.6)] * 2,
    "bench": [
        ("radio off", 1.0),
        ("launcher", 0.5),
        ("perf", 0.3),  # reset counters
        # Launcher island navigation (88 px card repaints).
        *[("key down", 0.25)] * 6,
        *[("key up", 0.25)] * 6,
        ("perf", 0.5),
        ("activate flap", 1.0),
        ("perf", 0.3),
        *[("key ok", 0.35)] * 12,
        ("perf", 0.5),
        ("activate brick", 1.0),
        ("key ok", 0.3),
        ("perf", 0.3),
        *[("key down", 0.3)] * 10,
        ("perf", 0.5),
        ("activate stack", 1.0),
        ("perf", 0.3),
        *[("key ok", 0.5)] * 6,
        ("perf", 0.5),
        ("activate boo", 1.0),
        ("key ok", 0.5),
        ("perf", 0.3),
        ("perf", 4.0),
        ("perf", 0.5),
        ("activate tune", 1.0),
        ("perf", 0.3),
        ("perf", 4.0),
        ("perf", 0.5),
        ("launcher", 1.0),
        ("perf", 0.3),
        ("perf", 4.0),  # idle desk
        ("perf", 0.5),
        ("status", 0.5),
    ],
}


def main():
    port = sys.argv[1] if len(sys.argv) > 1 else sorted(glob.glob("/dev/cu.usbmodem*"))[0]
    name = sys.argv[2] if len(sys.argv) > 2 else "bench"
    s = serial.Serial(port, 115200, timeout=0.05)
    time.sleep(0.3)
    s.reset_input_buffer()
    for cmd, wait in SCENARIOS[name]:
        s.write((cmd + "\r\n").encode())
        end = time.time() + wait
        buf = b""
        while time.time() < end:
            buf += s.read(4096)
        text = buf.decode(errors="replace")
        for line in text.splitlines():
            line = line.strip()
            if line:
                print(f"{cmd:>14} | {line}")
    s.close()


if __name__ == "__main__":
    main()
