# The bench's fonts

The gui-bench spec asks for sans-serif text. zgui and Chromium on this
benchmark machine resolve the generic `sans-serif` through fontconfig,
which answers DejaVu Sans. So that the two apps lay text out alike, the
bench app binds `sans-serif` to DejaVu Sans, and `monospace` to DejaVu
Sans Mono, through its own `FontBundle` (`src/fonts.rs`), and leaves
Geist out of its binary (vapors-text's `geist` feature off).

| File | Generic | Size |
|---|---|---|
| `DejaVuSans.ttf` | sans-serif, regular | 757,076 B |
| `DejaVuSans-Bold.ttf` | sans-serif, bold | 705,684 B |
| `DejaVuSansMono.ttf` | monospace, regular | 340,712 B |

Version: 2.37. Source: <https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.tar.bz2>
(sha256 `fa9ca4d13871dd122f61258a80d01751d603b4d3ee14095d65453b4e846e17d7`),
files `dejavu-fonts-ttf-2.37/ttf/*.ttf`, copied unchanged:

- `DejaVuSans.ttf` `7da195a74c55bef988d0d48f9508bd5d849425c1770dba5d7bfc6ce9ed848954`
- `DejaVuSans-Bold.ttf` `e6476c1b80502924294eed40894c5b18e06c181444ca953e5334262df9c27724`
- `DejaVuSansMono.ttf` `b4a6c3e4faab8773f4ff761d56451646409f29abedd68f05d38c2df667d3c582`

Against the benchmark machine's Debian `fonts-dejavu-core` 2.37-8, the
files' bytes differ (Debian rebuilds them), but every printable ASCII
glyph's advance and outline is the same, as are GPOS, GSUB, OS/2 and the
hinting tables (cvt, fpgm, prep, gasp). DejaVu Sans Mono's `hhea`
differs only in `minLeftSideBearing` (-1142 here, -1144 in Debian's);
its ascender, descender and line gap are the same. Measured 2026-11-28
(Sans) and 2026-11-29 (Mono) with gui-bench's
`results/action-56/scripts/` (`ascii_glyphs.py`, `ttf_tables.py`).

The bench draws no monospace text. The bundle still binds it, because a
build without Geist must give both generics. Its bold is left out
(331,992 B more), so a bold monospace run would be drawn in synthetic bold.

Licence: the Bitstream Vera Fonts licence with the Arev Fonts notice,
and public domain for DejaVu's changes. `LICENSE` beside the fonts is
the release's file, unchanged.
