#!/usr/bin/env python3
"""Tabulate `[perf]` lines from rsi_iter.sh runs side by side.

    python scripts/rsi_summary.py /tmp/rsi_a.txt /tmp/rsi_b.txt ...
"""
import re
import sys

# Index of each `perf` reply in the bench scenario (1-based) -> phase name.
PHASES = {
    2: "nav", 3: "flap_enter", 4: "flap", 5: "brick_enter", 6: "brick",
    7: "stack_enter", 8: "stack", 9: "boo_enter", 11: "boo", 12: "tune_enter",
    14: "tune", 15: "to_launcher", 17: "idle",
}
KEYS = ["paint_avg", "paint_max", "live_avg", "live_max", "work_avg", "period_max", "over10"]


def parse(path):
    lcd, bench = [], []
    for line in open(path, errors="replace"):
        if "[perf] lcd" in line:
            lcd.append(dict(re.findall(r"(\w+)=(\d+)", line.split("[perf] lcd")[1])))
        elif "[perf] ms=" in line:
            bench.append(dict(re.findall(r"(\w+)=(\d+)", line)))
    return lcd, bench


def main():
    runs = [(p, *parse(p)) for p in sys.argv[1:]]
    names = [p.split("rsi_")[-1].removesuffix(".txt") for p, _, _ in runs]
    print("lcd micro-bench (us, last sample)")
    for key in ["full", "card", "small100", "text10x34", "text2x5x19", "cmd100", "raw100"]:
        vals = [(l[-1].get(key, "-") if l else "-") for _, l, _ in runs]
        print(f"  {key:12}" + "".join(f"{v:>12}" for v in vals))
    print("\nbench phases " + " | ".join(names))
    for idx, phase in PHASES.items():
        for key in KEYS:
            vals = []
            for _, _, b in runs:
                vals.append(b[idx - 1].get(key, "-") if len(b) >= idx else "-")
            print(f"  {phase:12} {key:10}" + "".join(f"{v:>10}" for v in vals))


if __name__ == "__main__":
    main()
