"""E605 job 11 (job 10's analysis over six sequences, with D shown beside C, and D - C per part): per sequence, the whole-sequence instructions of main's rule (M and M2, the A/A control) and C, built
from one head and differing only in the text cache's files: total with and without the teardown, C minus main and in
bp of main, beside M2 minus M (the A/A spread) for the same figures; the part with the largest median (teardown
excluded), median VmHWM, the most estimated unheld bytes; then each part's median per arm with its text work, C minus
main and M2 minus M. Then, per round, M against M2 over all sequences, next to the round's load and busy processes.

Refuses a process without exactly one total and memory line, text work that differs between processes of an arm or
between M and M2, an arm without ROUNDS processes, and an unknown arm or sequence. A sequence whose M/M2 control is
over 20 bp is printed `withheld`. Exits 0, 2 when anything is withheld, 1 on a refusal. Usage: seqanalyse.py TIMING"""
import statistics, sys
from collections import defaultdict
from pathlib import Path

AA_MAX_BP, ROUNDS = 20, 8
ARMS = ["M", "M2", "C", "D"]
SHOWN = ["C", "D"]
SEQUENCES = ["competing-large", "immediate", "late", "unrelated", "partial-updates", "template"]


def fields(line):
    return dict(p.split("=", 1) for p in line.split()[1:] if "=" in p)


def load(timing, arms):
    data = defaultdict(lambda: defaultdict(list))
    for out in sorted((Path(timing) / "raw").glob("*.out")):
        arm, k, seq = out.stem.split("-", 2)
        if arm not in arms or seq not in SEQUENCES:
            sys.exit(f"refused: {out}: arm {arm} or sequence {seq} unknown")
        lines = out.read_text().splitlines()
        total = [fields(l) for l in lines if l.startswith("seqtotal ")]
        memory = [fields(l) for l in lines if l.startswith("memory sequence=")]
        parts = [fields(l) for l in lines if l.startswith("seq sequence=")]
        if len(total) != 1 or len(memory) != 1 or not parts:
            sys.exit(f"refused: {out} lacks one total, one memory line or its parts")
        data[seq][arm].append({"round": int(k), "total": total[0], "memory": memory[0], "parts": parts})
    return data


def work(proc):
    keys = ("part", "built", "shaped", "kept_layouts", "kept_shapes", "unheld_bytes", "indirect_shaping_bytes")
    return [tuple(p[k] for k in keys) for p in proc["parts"]]


def med(procs, get):
    return statistics.median(int(get(p)) for p in procs)


def check(seq, arms, names, rounds):
    for arm in names:
        if len(arms[arm]) != rounds:
            sys.exit(f"refused: {seq} {arm} has {len(arms[arm])} processes, not {rounds}")
        if any(work(p) != work(arms[arm][0]) for p in arms[arm]):
            sys.exit(f"refused: {seq} {arm}'s text work differs between processes")
    if work(arms["M"][0]) != work(arms["M2"][0]):
        sys.exit(f"refused: {seq} M and M2 did different text work")


def total(procs):
    return med(procs, lambda p: p["total"]["total_median"])


def summary(procs, names):
    tot = lambda k: med(procs, lambda p: p["total"][k])
    part = lambda i: med(procs, lambda p: p["parts"][i]["instructions_median"])
    worst = max((part(i), n) for i, n in enumerate(names) if n != "teardown")
    unheld = max(int(p["unheld_bytes"]) for p in procs[0]["parts"])
    hwm = med(procs, lambda p: p["memory"]["vmhwm_kib"]) / 1024
    return {"total": tot("total_median"), "bare": tot("no_teardown_median"), "worst": worst, "parts": part,
            "unheld": unheld, "hwm": hwm}


def line(name, x, base):
    diff = "" if base is None else (f" {name}-main {(x['total'] - base['total']) / 1e6:+.3f}M "
                                    f"({(x['total'] - base['total']) / base['total'] * 1e4:+.1f} bp), without "
                                    f"teardown {(x['bare'] - base['bare']) / 1e6:+.3f}M;")
    return (f"  {name}: total {x['total'] / 1e6:.3f}M;{diff} worst step {x['worst'][1]} {x['worst'][0] / 1e6:.3f}M; "
            f"VmHWM {x['hwm']:.1f} MiB; most unheld (estimate) {x['unheld'] / 2**20:.1f} MiB")


def report(seq, arms):
    main_procs = arms["M"] + arms["M2"]
    names = [p["part"] for p in main_procs[0]["parts"]]
    s = {"main": summary(main_procs, names), **{a: summary(arms[a], names) for a in SHOWN}}
    aa = abs(total(arms["M"]) - total(arms["M2"])) / s["main"]["total"] * 1e4
    tag = " withheld (A/A)" if aa > AA_MAX_BP else ""
    m, m2 = summary(arms["M"], names), summary(arms["M2"], names)
    print(f"{seq}: main/main {aa:.1f} bp{tag}")
    print(line("main", s["main"], None))
    for name in SHOWN:
        print(line(name, s[name], s["main"]))
    dc, dcb = s["D"]["total"] - s["C"]["total"], s["D"]["bare"] - s["C"]["bare"]
    print(f"  D-C: total {dc / 1e6:+.3f}M ({dc / s['C']['total'] * 1e4:+.1f} bp of C), without teardown {dcb / 1e6:+.3f}M")
    print(f"  A/A M2-M: total {(m2['total'] - m['total']) / 1e6:+.3f}M, without teardown "
          f"{(m2['bare'] - m['bare']) / 1e6:+.3f}M; VmHWM {m2['hwm'] - m['hwm']:+.1f} MiB")
    for i, n in enumerate(names):
        cells = []
        for name, procs in [("main", main_procs)] + [(a, arms[a]) for a in SHOWN]:
            p = procs[0]["parts"][i]
            cells.append(f"{name} {s[name]['parts'](i) / 1e6:.3f}M {p['built']}/{p['shaped']} "
                         f"kept {p['kept_layouts']}/{p['kept_shapes']} unheld {int(p['unheld_bytes']) / 2**20:.1f}")
        cells.append(f"C-main {(s['C']['parts'](i) - s['main']['parts'](i)) / 1e6:+.3f}M, "
                     f"D-main {(s['D']['parts'](i) - s['main']['parts'](i)) / 1e6:+.3f}M, "
                     f"D-C {(s['D']['parts'](i) - s['C']['parts'](i)) / 1e6:+.3f}M, "
                     f"M2-M {(m2['parts'](i) - m['parts'](i)) / 1e6:+.3f}M")
        print(f"    {n}: " + "; ".join(cells))
    return bool(tag)


def rounds(data, timing):
    logged = {int(r.split("\t")[0]): r.split("\t", 2)[2] for r in (Path(timing) / "rounds.tsv").read_text().splitlines()}
    print("per round, M against M2 over all sequences (bp of M), with load and busy processes before the round:")
    for k in range(1, ROUNDS + 1):
        m = sum(int(p["total"]["total_median"]) for seq in SEQUENCES for p in data[seq]["M"] if p["round"] == k)
        m2 = sum(int(p["total"]["total_median"]) for seq in SEQUENCES for p in data[seq]["M2"] if p["round"] == k)
        if k not in logged:
            sys.exit(f"refused: round {k} has no line in rounds.tsv")
        print(f"  round {k}: {(m2 - m) / m * 1e4:+.1f} bp; {logged[k]}")



def main(timing):
    data, withheld = load(timing, ARMS), False
    for seq in SEQUENCES:
        check(seq, data[seq], ARMS, ROUNDS)
        withheld |= report(seq, data[seq])
    rounds(data, timing)
    sys.exit(2 if withheld else 0)


if __name__ == "__main__":
    main(sys.argv[1])
