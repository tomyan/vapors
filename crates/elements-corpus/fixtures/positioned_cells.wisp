<style>
/* viewport 300x400 640x400 400x400 900x400 */
/* Absolute cells in rows that follow the window's width (entry 236):
   each cell is laid out against its row at four widths, the narrowest
   first, which the
   corpus also takes one document through in order and back
   (`tests/corpus_resized.rs`), so a cell kept from another width is
   held to Chromium's box at this one. Cells at a px left or right, of a
   px width, of percentage width, padding and left, stretched between
   both edges, at their static place, with a part of percentage width,
   and of parts that wrap when the row is narrower than they are, with
   padding and without. No
   text: every box is whole pixels or a percentage of them. */
body { margin: 8px; }
.row { position: relative; height: 40px; border-bottom: 1px solid #ccc; }
.cell { position: absolute; top: 4px; display: flex; background-color: #eef; }
.part { flex: none; width: 30px; height: 10px; background-color: #88c; }
.left { left: 24px; }
.far { left: 340px; }
.right { right: 12px; }
.sized { left: 120px; width: 90px; height: 20px; }
.percent { left: 24px; top: 20px; width: 25%; }
.padded { left: 200px; top: 20px; padding-left: 5%; }
.percent-left { left: 50%; }
.stretched { left: 16px; right: 16px; top: 28px; }
.static-spot { top: auto; }
.half-part { left: 24px; }
.half-part > .part { width: 50%; }
.wraps { left: 260px; flex-wrap: wrap; }
.grows { left: 24px; top: 20px; }
.grows > .part { flex: 1 1 30px; }
.padded-wraps { left: 150px; top: 20px; flex-wrap: wrap; padding: 0 20px; }
</style>

<div class="row"><div class="cell left"><div class="part"></div><div class="part"></div></div><div class="cell far"><div class="part"></div><div class="part"></div></div></div>
<div class="row"><div class="cell right"><div class="part"></div><div class="part"></div></div><div class="cell sized"><div class="part"></div></div></div>
<div class="row"><div class="cell percent"><div class="part"></div></div><div class="cell padded"><div class="part"></div></div><div class="cell percent-left"><div class="part"></div></div></div>
<div class="row"><div class="cell stretched"><div class="part"></div></div><div class="cell static-spot"><div class="part"></div></div></div>
<div class="row"><div class="cell half-part"><div class="part"></div><div class="part"></div></div><div class="cell wraps"><div class="part"></div><div class="part"></div><div class="part"></div></div></div>
<div class="row"><div class="cell grows"><div class="part"></div><div class="part"></div></div><div class="cell padded-wraps"><div class="part"></div><div class="part"></div><div class="part"></div></div></div>
