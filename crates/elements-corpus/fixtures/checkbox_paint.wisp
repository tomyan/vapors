<style>
/* viewport 640x400 */
/* paint */
/* Checked checkboxes (action 55), drawn by vapors and by Chromium: the
   tick, at Chromium's default 13 px and at 18, 20, 40 and 100 px.
   Chromium draws a native checkbox's box itself, filled in
   accent-color with a 2 px radius, and ignores an author's background,
   border and radius; vapors draws the author's box (docs/appearance.md).
   So each box is styled here as Chromium draws its own, and the tick is
   what the two are compared on. align-items keeps the boxes square: a
   stretched one is held by checkbox_layout.rs. */
body { margin: 0; padding: 20px; display: flex; gap: 24px; align-items: flex-start; background-color: #ffffff; }
input { margin: 0; accent-color: #4f46e5; background-color: #4f46e5; border-color: #4f46e5; border-radius: 2px; --vapors-mark-color: #ffffff; }
.s18 { width: 18px; height: 18px; }
.s20 { width: 20px; height: 20px; }
.s40 { width: 40px; height: 40px; }
.s100 { width: 100px; height: 100px; }
</style>

<input class="s13" type="checkbox" checked="" aria-label="13"/><input class="s18" type="checkbox" checked="" aria-label="18"/><input class="s20" type="checkbox" checked="" aria-label="20"/><input class="s40" type="checkbox" checked="" aria-label="40"/><input class="s100" type="checkbox" checked="" aria-label="100"/>
