"""E566 job 3: per sequence, the whole-sequence instructions of main's rule (M and M2's processes, the A/A control), A,
B64 and B16, all built from one head and differing in text_kept.rs or the cap alone: total with and without the
teardown, each arm minus main in M and bp of main, the part with the largest median per arm (teardown excluded), median
VmHWM, and the most estimated unheld bytes (indirect shapings included) and indirect shapings at the end of any part;
then each part's median per arm with its text work. Refuses a process without exactly one total and memory line, text
work that differs between processes of an arm or between M and M2, and an arm without ROUNDS processes. A sequence
whose M/M2 control is over 20 bp is printed `withheld`. Exits 0, 2 when any sequence is withheld, 1 on a refusal.
Usage: job3-seqanalyse.py TIMING"""
import statistics, sys
from collections import defaultdict
from pathlib import Path

AA_MAX_BP, ROUNDS = 20, 5
ARMS = ["M", "M2", "A", "B64", "B16"]
SHOWN = ["A", "B64", "B16"]
SEQUENCES = ["immediate", "late", "unrelated", "churn", "cold-shrink", "template", "scroll", "rewrap"]


def fields(line):
    return dict(p.split("=", 1) for p in line.split()[1:] if "=" in p)


def load(timing):
    data = defaultdict(lambda: defaultdict(list))
    for out in sorted((Path(timing) / "raw").glob("*.out")):
        arm, _k, seq = out.stem.split("-", 2)
        if arm not in ARMS or seq not in SEQUENCES:
            sys.exit(f"refused: {out}: arm {arm} or sequence {seq} unknown")
        lines = out.read_text().splitlines()
        total = [fields(l) for l in lines if l.startswith("seqtotal ")]
        memory = [fields(l) for l in lines if l.startswith("memory sequence=")]
        parts = [fields(l) for l in lines if l.startswith("seq sequence=")]
        if len(total) != 1 or len(memory) != 1 or not parts:
            sys.exit(f"refused: {out} lacks one total, one memory line or its parts")
        data[seq][arm].append({"total": total[0], "memory": memory[0], "parts": parts})
    return data


def work(proc):
    keys = ("part", "built", "shaped", "kept_layouts", "kept_shapes", "unheld_bytes", "indirect_shaping_bytes")
    return [tuple(p[k] for k in keys) for p in proc["parts"]]


def med(procs, get):
    return statistics.median(int(get(p)) for p in procs)


def check(seq, arms):
    for arm in ARMS:
        if len(arms[arm]) != ROUNDS:
            sys.exit(f"refused: {seq} {arm} has {len(arms[arm])} processes, not {ROUNDS}")
        if any(work(p) != work(arms[arm][0]) for p in arms[arm]):
            sys.exit(f"refused: {seq} {arm}'s text work differs between processes")
    if work(arms["M"][0]) != work(arms["M2"][0]):
        sys.exit(f"refused: {seq} M and M2 did different text work")


def summary(procs, names):
    tot = lambda k: med(procs, lambda p: p["total"][k])
    part = lambda i: med(procs, lambda p: p["parts"][i]["instructions_median"])
    worst = max((part(i), n) for i, n in enumerate(names) if n != "teardown")
    unheld = max(int(p["unheld_bytes"]) for p in procs[0]["parts"])
    indirect = max(int(p["indirect_shaping_bytes"]) for p in procs[0]["parts"])
    hwm = med(procs, lambda p: p["memory"]["vmhwm_kib"]) / 1024
    return {"total": tot("total_median"), "bare": tot("no_teardown_median"), "worst": worst, "parts": part,
            "unheld": unheld, "indirect": indirect, "hwm": hwm}


def report(seq, arms):
    main_procs = arms["M"] + arms["M2"]
    names = [p["part"] for p in main_procs[0]["parts"]]
    s = {"main": summary(main_procs, names), **{a: summary(arms[a], names) for a in SHOWN}}
    m1, m2 = (med(arms[a], lambda p: p["total"]["total_median"]) for a in ("M", "M2"))
    aa = abs(m1 - m2) / s["main"]["total"] * 1e4
    tag = " withheld (A/A)" if aa > AA_MAX_BP else ""
    print(f"{seq}: main/main {aa:.1f} bp{tag}")
    base = s["main"]
    for name in ["main"] + SHOWN:
        x = s[name]
        diff = "" if name == "main" else (f" {name}-main {(x['total'] - base['total']) / 1e6:+.3f}M "
                                          f"({(x['total'] - base['total']) / base['total'] * 1e4:+.1f} bp), without "
                                          f"teardown {(x['bare'] - base['bare']) / 1e6:+.3f}M;")
        print(f"  {name}: total {x['total'] / 1e6:.3f}M;{diff} worst step {x['worst'][1]} {x['worst'][0] / 1e6:.3f}M; "
              f"VmHWM {x['hwm']:.1f} MiB; most unheld {x['unheld'] / 2**20:.1f} MiB (indirect {x['indirect'] / 2**20:.1f})")
    for i, n in enumerate(names):
        cells = []
        for name, procs in [("main", main_procs)] + [(a, arms[a]) for a in SHOWN]:
            p = procs[0]["parts"][i]
            cells.append(f"{name} {s[name]['parts'](i) / 1e6:.3f}M {p['built']}/{p['shaped']} "
                         f"kept {p['kept_layouts']}/{p['kept_shapes']} unheld {int(p['unheld_bytes']) / 2**20:.1f}")
        print(f"    {n}: " + "; ".join(cells))
    return bool(tag)


def main(timing):
    data, withheld = load(timing), False
    for seq in SEQUENCES:
        check(seq, data[seq])
        withheld |= report(seq, data[seq])
    sys.exit(2 if withheld else 0)


if __name__ == "__main__":
    main(sys.argv[1])
