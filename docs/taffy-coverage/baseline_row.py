"""Chromium's boxes for the baseline row reduced from WPT
css/css-flexbox/align-items-baseline-row-horz.html (WPT f728144432fdfe36a80fe9b7534f5eeab9e65298).

Usage, from the repository root:
  python3 docs/taffy-coverage/baseline_row.py [--check] ~/.local/share/factory/chromium-157.0.8103.0-r1717344/chrome-linux/chrome

Writes crates/elements/src/layout/baseline_row_wpt_chromium.rs through
rustfmt; with --check, writes nothing and fails when that file is not
what this run measured.

One retained page walks STEPS in order: it sets the first item's text,
sets the frame's width, and reads the row's and both items' border boxes
with getBoundingClientRect. Fails, writing nothing, when the binary is
not the one .config/tools.toml pins (chromium.binary_sha256), a font
does not load, or Chromium lays the frame out at another width than asked.
"""
import hashlib
import json
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
FONT = ROOT / "crates/text/fonts/Geist-wght.ttf"
TOOLS = ROOT / ".config/tools.toml"
DATA = ROOT / "crates/elements/src/layout/baseline_row_wpt_chromium.rs"
SHORT = "line1"
LONG = "line1 line1 line1 line1 line1"
# (text of the first item, viewport width in CSS px), in the order applied.
STEPS = [
    (SHORT, 300), (SHORT, 299), (SHORT, 160), (SHORT, 100), (SHORT, 160), (SHORT, 300),
    (LONG, 300), (LONG, 299), (LONG, 200), (LONG, 520), (LONG, 519), (LONG, 300),
    (SHORT, 300), (SHORT, 299), (SHORT, 100), (SHORT, 300),
]
# The Rust test lays out with this same text: it is written into DATA as `CSS`.
CSS = ("body{margin:0;} .target{display:flex;align-items:baseline;height:100px;}"
       " .target > .first{font-size:30px;line-height:30px;}"
       " .target > .second{font-size:20px;line-height:20px;}")
INNER = f"""<!doctype html><meta charset="utf-8"><style>
@font-face {{ font-family: "Geist"; src: url("Geist-wght.ttf"); font-weight: 100 900; }}
html {{ font-family: Geist; }} {CSS}</style>
<div id="target" class="target"><div class="first">{SHORT}</div><div class="second">line2</div></div>"""
OUTER = """<!doctype html><meta charset="utf-8"><style>html,body{margin:0}iframe{border:0;display:block;height:200px}</style>
<iframe src="inner.html"></iframe><pre id="result"></pre><script>
const steps = STEPS_JSON;
const frame = document.querySelector("iframe");
frame.onload = async () => {
  const doc = frame.contentDocument;
  await doc.fonts.ready;
  await Promise.allSettled([...doc.fonts].map((face) => face.load()));
  const failed = [...doc.fonts].filter((face) => face.status !== "loaded");
  if (failed.length > 0 || doc.fonts.size !== 1) {
    result.textContent = JSON.stringify({ error: "fonts did not load" });
    return;
  }
  const row = doc.getElementById("target");
  const rows = steps.map(([text, width]) => {
    row.children[0].firstChild.data = text;
    frame.style.width = width + "px";
    const boxes = [row, ...row.children].map((element) => {
      const r = element.getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    });
    return { text, width, laid: doc.documentElement.getBoundingClientRect().width, boxes };
  });
  result.textContent = JSON.stringify({ rows });
};
</script>"""


def tool(key, pattern):
    """A chromium.<key> value of .config/tools.toml."""
    found = re.search(rf'^chromium\.{key} = "({pattern})"$', TOOLS.read_text(), re.M)
    if not found:
        sys.exit(f"{TOOLS}: no chromium.{key} line; this script reads the pin from it")
    return found[1]


def pinned(chrome):
    """Refuses a binary other than the one .config/tools.toml pins; answers its version."""
    if not pathlib.Path(chrome).is_file():
        sys.exit(f"{chrome}: no such file; pass the chrome that `cargo xtask setup` installs "
                 "under ~/.local/share/factory")
    wanted = tool("binary_sha256", "[0-9a-f]{64}")
    digest = hashlib.sha256(pathlib.Path(chrome).read_bytes()).hexdigest()
    if digest != wanted:
        sys.exit(f"{chrome}: sha256 {digest} is not the pinned Chromium's {wanted} ({TOOLS}); "
                 "pass the chrome that `cargo xtask setup` installs under ~/.local/share/factory")
    return tool("version", "[^\"]+")


def run_or_exit(command, text):
    """Runs `command` on `text`; exits naming the command and its stderr when it fails."""
    try:
        run = subprocess.run(command, input=text, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired) as error:
        sys.exit(f"{command[0]} did not run to its end: {error}; check it is installed and try again")
    if run.returncode != 0:
        sys.exit(f"{command[0]} exited {run.returncode}: {run.stderr[-2000:]}")
    return run


def measure(chrome):
    with tempfile.TemporaryDirectory() as work:
        work = pathlib.Path(work)
        shutil.copy(FONT, work / FONT.name)
        (work / "inner.html").write_text(INNER)
        (work / "outer.html").write_text(OUTER.replace("STEPS_JSON", json.dumps(STEPS)))
        run = run_or_exit(
            [chrome, "--headless", "--disable-gpu", "--no-sandbox", "--disable-dev-shm-usage",
             "--allow-file-access-from-files", "--virtual-time-budget=5000",
             f"--user-data-dir={work}/profile", "--window-size=900,400", "--dump-dom",
             (work / "outer.html").as_uri()],
            None)
    found = re.search(r'<pre id="result">(.*?)</pre>', run.stdout, re.S)
    if not found or not found[1]:
        sys.exit("the page wrote no result: its script threw, did not run, or did not finish "
                 "in the 5 s virtual-time budget; Chromium said: " + run.stderr[-2000:])
    page = json.loads(found[1].replace("&amp;", "&"))
    if "error" in page:
        sys.exit(page["error"])
    for row in page["rows"]:
        if abs(row["laid"] - row["width"]) > 1e-9:
            sys.exit(f"Chromium laid the frame out at {row['laid']}, not {row['width']}")
    return page["rows"]


def as_f32(value):
    return struct.unpack("f", struct.pack("f", value))[0]


def literal(value):
    """A Rust f32 literal: the shortest decimal that is the same f32 (clippy's
    excessive_precision refuses more digits, so 254.828125 is written 254.82812),
    its fraction grouped in threes (unreadable_literal)."""
    if as_f32(value) != value:
        sys.exit(f"{value!r} is not an f32: the data file would not hold what Chromium measured")
    shortest = next((text for text in (f"{value:.{digits}f}" for digits in range(1, 12))
                     if as_f32(float(text)) == value), None)
    if shortest is None:
        sys.exit(f"{value!r} has no decimal of 11 fraction digits or fewer that is the same f32; "
                 "widen the search in literal()")
    whole, fraction = shortest.split(".")
    return whole + "." + "_".join(fraction[i:i + 3] for i in range(0, len(fraction), 3))


def source(version, rows):
    """The data file's text before rustfmt."""
    lines = [
        f"//! Chromium {version}'s border boxes for the reduced WPT baseline row,",
        "//! written by `docs/taffy-coverage/baseline_row.py` (the command is in its header).",
        "//! Do not edit: run the script again.",
        "//! Each value is the shortest decimal that is the same f32 as Chromium's:",
        "//! its 254.828125 is written `254.828_12`.",
        "",
        "/// The stylesheet Chromium laid the row out with, after the page's own",
        "/// rules that load the bundled Geist and make it the page's font.",
        f"pub(super) const CSS: &str = {json.dumps(CSS)};",
        "",
        "/// Each step in order: the first item's text, the viewport width, and",
        "/// `[x, y, width, height]` of the row, the first item and the second.",
        f"pub(super) const STEPS: [(&str, f32, [[f32; 4]; 3]); {len(rows)}] = [",
    ]
    for row in rows:
        boxes = ", ".join("[" + ", ".join(literal(v) for v in box) + "]" for box in row["boxes"])
        lines.append(f"    ({json.dumps(row['text'])}, {literal(row['width'])}, [{boxes}]),")
    return "\n".join(lines + ["];", ""])


def main():
    arguments = sys.argv[1:]
    check = "--check" in arguments
    paths = [a for a in arguments if a != "--check"]
    if len(paths) != 1:
        sys.exit("usage: python3 docs/taffy-coverage/baseline_row.py [--check] /path/to/pinned/chrome")
    version = pinned(paths[0])
    unformatted = source(version, measure(paths[0]))
    text = run_or_exit(["rustfmt", "--edition", "2024"], unformatted).stdout
    if not check:
        DATA.write_text(text)
    elif DATA.read_text() != text:
        sys.exit(f"{DATA} is not what Chromium measured; run this script without --check")


main()
