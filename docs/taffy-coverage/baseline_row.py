"""Chromium's boxes for the baseline row reduced from WPT
css/css-flexbox/align-items-baseline-row-horz.html (WPT f728144432fdfe36a80fe9b7534f5eeab9e65298).

Usage, from the repository root:
  python3 docs/taffy-coverage/baseline_row.py ~/.local/share/factory/chromium-157.0.8103.0-r1717344/chrome-linux/chrome \
    | rustfmt --edition 2024 > crates/elements/src/layout/baseline_row_wpt_chromium.rs

One retained page walks STEPS in order: it sets the first item's text,
sets the frame's width, and reads the row's and both items' border boxes
with getBoundingClientRect. Fails when a font does not load or Chromium
lays the frame out at another width than asked.
"""
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
FONT = ROOT / "crates/text/fonts/Geist-wght.ttf"
SHORT = "line1"
LONG = "line1 line1 line1 line1 line1"
# (text of the first item, viewport width in CSS px), in the order applied.
STEPS = [
    (SHORT, 300), (SHORT, 299), (SHORT, 160), (SHORT, 100), (SHORT, 160), (SHORT, 300),
    (LONG, 300), (LONG, 299), (LONG, 200), (LONG, 520), (LONG, 300),
    (SHORT, 300), (SHORT, 299), (SHORT, 100), (SHORT, 300),
]
CSS = ("body{margin:0;} #target{display:flex;align-items:baseline;height:100px;}"
       " #target > .first{font-size:30px;line-height:30px;}"
       " #target > .second{font-size:20px;line-height:20px;}")
INNER = f"""<!doctype html><meta charset="utf-8"><style>
@font-face {{ font-family: "Geist"; src: url("Geist-wght.ttf"); font-weight: 100 900; }}
html {{ font-family: Geist; }} {CSS}</style>
<div id="target"><div class="first">{SHORT}</div><div class="second">line2</div></div>"""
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


def measure(chrome):
    with tempfile.TemporaryDirectory() as work:
        work = pathlib.Path(work)
        shutil.copy(FONT, work / FONT.name)
        (work / "inner.html").write_text(INNER)
        (work / "outer.html").write_text(OUTER.replace("STEPS_JSON", json.dumps(STEPS)))
        out = subprocess.check_output(
            [chrome, "--headless", "--disable-gpu", "--no-sandbox", "--disable-dev-shm-usage",
             "--allow-file-access-from-files", "--virtual-time-budget=5000",
             f"--user-data-dir={work}/profile", "--window-size=900,400", "--dump-dom",
             (work / "outer.html").as_uri()],
            stderr=subprocess.DEVNULL, text=True, timeout=60)
    found = re.search(r'<pre id="result">(.*?)</pre>', out, re.S)
    if not found or not found[1]:
        sys.exit("the page wrote no result: its script did not run")
    page = json.loads(found[1].replace("&amp;", "&"))
    if "error" in page:
        sys.exit(page["error"])
    return page["rows"]


def literal(value):
    """A Rust f32 literal, its fraction grouped in threes (clippy's unreadable_literal)."""
    whole, fraction = repr(float(value)).split(".")
    return whole + "." + "_".join(fraction[i:i + 3] for i in range(0, len(fraction), 3))


def main():
    rows = measure(sys.argv[1])
    print("//! Chromium 157.0.8103.0-r1717344's border boxes for the reduced WPT baseline row,")
    print("//! written by `docs/taffy-coverage/baseline_row.py` (the command is in its header).")
    print("//! Do not edit: run the script again.")
    print()
    print("/// Each step in order: the first item's text, the viewport width, and")
    print("/// `[x, y, width, height]` of the row, the first item and the second.")
    print(f"pub(super) const STEPS: [(&str, f32, [[f32; 4]; 3]); {len(rows)}] = [")
    for row in rows:
        if abs(row["laid"] - row["width"]) > 1e-9:
            sys.exit(f"Chromium laid the frame out at {row['laid']}, not {row['width']}")
        boxes = ", ".join("[" + ", ".join(literal(v) for v in box) + "]" for box in row["boxes"])
        print(f"    ({json.dumps(row['text'])}, {literal(row['width'])}, [{boxes}]),")
    print("];")


main()
