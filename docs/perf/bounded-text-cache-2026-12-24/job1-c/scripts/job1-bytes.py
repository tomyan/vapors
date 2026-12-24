"""E578 job 1: allocator live bytes per part at the 64 MiB cap (E566T lines, one test binary per arm, 3000 rows),
retained against main: live(arm) - live(main) for each part, the largest, and at the last part of each sequence; with
each arm's estimated unheld bytes, its most unheld just before a trim and most left just after one (C: both maps
together, in the layouts fields; main and A: layouts map), and the E566E line. A process's live bytes count every
allocation once, so indirect shapings are in them and nothing is counted twice. Refuses a line of unknown shape, an
arm without 136 E566T lines, and parts that differ between arms. Usage: job1-bytes.py BYTES_DIR"""
import re, sys
from pathlib import Path

ARMS = ["main", "a", "c"]
SHAPE = re.compile(r'^E566T cap=(64M|16M) sequence=([a-z-]+) part=((?:Update|Release)\("[a-z0-9-]+"\)) unheld=(\d+) '
                   r'indirect_shapings=(\d+) live=(-?\d+) layouts_before_trim=(\d+) layouts_after_trim=(\d+) '
                   r'shapes_before_trim=(\d+) shapes_after_trim=(\d+)$')


def load(path):
    lines = Path(path).read_text().splitlines()
    if len(lines) != 136:
        sys.exit(f"refused: {path} has {len(lines)} lines, not 136")
    rows = []
    for n, line in enumerate(lines, 1):
        m = SHAPE.match(line)
        if not m:
            sys.exit(f"refused: {path}:{n}: a line of unknown shape")
        if m[1] == "64M":
            rows.append((m[2], m[3], *map(int, m.groups()[3:])))
    return rows


def mib(b):
    return f"{b / 2**20:+.1f}" if b < 0 else f"{b / 2**20:.1f}"


def main(bytes_dir):
    rows = {a: load(Path(bytes_dir) / f"{a}.txt") for a in ARMS}
    if any([r[:2] for r in rows[a]] != [r[:2] for r in rows["main"]] for a in ARMS):
        sys.exit("refused: the arms' parts differ")
    for seq in dict.fromkeys(r[0] for r in rows["main"]):
        idx = [i for i, r in enumerate(rows["main"]) if r[0] == seq]
        print(f"{seq} (64M cap):")
        for a in ("a", "c"):
            diff = [rows[a][i][4] - rows["main"][i][4] for i in idx]
            worst = max(range(len(idx)), key=lambda j: abs(diff[j]))
            trim = max(rows[a][i][5] + rows[a][i][7] for i in idx), max(rows[a][i][6] + rows[a][i][8] for i in idx)
            unheld = max(rows[a][i][2] for i in idx)
            print(f"  {a}-main live: largest {mib(diff[worst])} MiB at {rows['main'][idx[worst]][1]}, "
                  f"at the end {mib(diff[-1])} MiB; most unheld (estimate) {mib(unheld)} MiB; "
                  f"trim peaks before {mib(trim[0])} / after {mib(trim[1])} MiB")
        for i in idx:
            print(f"    {rows['main'][i][1]}: live main {mib(rows['main'][i][4])}, "
                  + ", ".join(f"{a} {mib(rows[a][i][4] - rows['main'][i][4])}" for a in ("a", "c")) + " MiB")
    for a in ARMS:
        print(f"{a}: {(Path(bytes_dir) / f'{a}-e566e.txt').read_text().strip()}")


if __name__ == "__main__":
    main(sys.argv[1])
