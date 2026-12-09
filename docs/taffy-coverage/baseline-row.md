# Baseline text row: WPT reduction against Chromium

Entry 284, written against the layout code of main `7acce59e`. Pinned Chromium `157.0.8103.0-r1717344`, WPT
`f728144432fdfe36a80fe9b7534f5eeab9e65298`, tolerance 1/64 CSS px.

`crates/elements/src/layout/baseline_row_wpt_tests.rs` (and, for the exact
fit, `baseline_row_fit_tests.rs`) lays out the row of
`css/css-flexbox/align-items-baseline-row-horz.html`, reduced to what
`Dom::create_baseline_text_row` (#682) accepts, in three states: original,
its first item edited to text too wide to fit, and restored. A hinted
retained document is compared at each of 16 steps with an unhinted fresh
document (exactly), with Chromium's boxes, and for whether the update
reused the row.

Chromium's boxes are checked in as
`crates/elements/src/layout/baseline_row_wpt_chromium.rs`, written by:

```
python3 docs/taffy-coverage/baseline_row.py ~/.local/share/factory/chromium-157.0.8103.0-r1717344/chrome-linux/chrome
```

The script refuses a binary whose hash is not `.config/tools.toml`'s
`chromium.binary_sha256`, and with `--check` fails when the checked-in
file is not what it measures. It writes the Chromium version in the data
file's header from `chromium.version` there. No ci step runs it.

## Limits

- The reduction keeps a baseline flex row with a fixed block size and two
  text items at 30px and 20px with `line-height: 1` (written in px). It drops the third,
  vertical-writing-mode item, the items' margins, the row's border and
  `inline-size: min-content`, the `<br>` second lines and Ahem (the bundled
  Geist is used). The page's `data-offset-y` assertions do not apply to it.
  This is a geometry sample, not a pass of the upstream test.
- The headless frame lays out at whole pixels, so Chromium's steps are
  whole widths (300, 299, 160, 100; edited 300, 299, 200, 520, 519). The widths
  one f32 step either side of the exact fit are compared with the fresh
  document only.
- Every document in the tests has lanes off.
- Whether an update reused the row is read from the whole document's
  `boxes_laid_out` against the twin's, not from the row's own slot, so a
  change in layouts elsewhere in the document could hide a reuse or look
  like one.

## Observed

- No geometry difference from Chromium or from the fresh document.
- The row is reused on a resize after a layout that proved both items fit.
  One f32 step above the exact fit goes through Taffy; two steps above is
  the narrowest reuse. After the restoring edit the first layout goes
  through Taffy and the next resize is reused.
- `LayoutBox::baseline_row_reused` stays set until the row's cache is
  cleared, so the tests read the route of one update from `boxes_laid_out`
  against an unhinted twin given the same edits and widths.

## Open

- Performance, not pinned by a test: on some Taffy passes the hinted row
  lays out more boxes than the unhinted twin. Returning from 100 to 160 px:
  7 against 5. The edit at 300 px: 12 against 11. Edited, 300 to 299 px: 9
  against 8. The cause has not been looked into.
- The tests cannot read whether one update laid the row out: the list of
  slots an update laid out (`Written::laid_out`) is not kept on the
  document. Keeping the last update's list readable under `cfg(test)`
  would let them assert the row's own slot in place of the document's
  count. Not done here, since it touches the layout path.
- The compiled layouts of the unmerged `perf/a81-integrated-order-row`
  branch have a wrap-control table (`compiled_wrap_controls.rs`) compared
  with a document with compiled layouts off. It has no Chromium values and
  no WPT provenance.
- No Chromium values at fractional widths, at device scale 2, or for text
  with a forced break or negative letter spacing in this row.
