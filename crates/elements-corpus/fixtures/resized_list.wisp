<style>
/* viewport 300x400 640x400 400x400 900x400 */
/* A list in a column, as a window changes width (entry 238): a flex
   column whose items are a head, a block list of auto height and a
   foot; the list's rows follow the window's width, each the containing
   block of an absolute cell at a px left and one at a px right, and one
   row is as tall as its two wrapping parts. Four widths, the narrowest
   first, which the corpus also takes one document through in order and
   back (`tests/corpus_resized.rs`), so what layout keeps from one
   width is held to Chromium's boxes at the next. No text: every box is
   whole pixels. */
html, body { height: 100%; }
body { margin: 0; display: flex; flex-direction: column; }
.head { flex: none; height: 30px; background-color: #ccd; }
.list { flex: none; margin: 8px 16px; padding: 4px; background-color: #eee; }
.foot { flex: none; height: 12px; background-color: #dcc; }
.row { position: relative; height: 24px; border-bottom: 1px solid #ccc; }
.cell { position: absolute; top: 2px; display: flex; }
.left { left: 12px; }
.right { right: 12px; }
.part { flex: none; width: 30px; height: 10px; background-color: #88c; }
.wrapping { height: auto; display: flex; flex-wrap: wrap; }
.wrapping > .part { width: 150px; }
</style>

<div class="head"></div>
<div class="list">
  <div class="row"><div class="cell left"><div class="part"></div><div class="part"></div></div><div class="cell right"><div class="part"></div></div></div>
  <div class="row wrapping"><div class="part"></div><div class="part"></div><div class="part"></div></div>
  <div class="row"><div class="cell left"><div class="part"></div></div><div class="cell right"><div class="part"></div><div class="part"></div></div></div>
  <div class="row"></div>
</div>
<div class="foot"></div>
