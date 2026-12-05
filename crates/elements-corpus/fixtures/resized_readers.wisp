<style>
/* viewport 300x400 640x300 400x500 900x400 */
/* Rows that read their list's height, as a window changes size (action
   70): a flex column whose list takes the height the head and foot
   leave, so the list's height is known when it is laid out and not
   when the column first asks it its content height. Two rows are at
   least a percentage of the list's height (a row of percentage
   `height` would hand the list to Taffy at that first ask), between
   rows of px height, and one px row is moved by a percentage `top`. The head's parts wrap, so
   the head is taller and the list shorter in a narrow window: the
   percentage rows change height with the width alone. Four sizes, the
   narrowest first, with other heights, which the corpus also takes one
   document
   through in order and back (`tests/corpus_resized.rs`): the rows a
   size query laid out without the list's height must be laid out
   again with it. No text: every box is px or a percentage of them. */
html, body { height: 100%; }
body { margin: 0; display: flex; flex-direction: column; }
.head { flex: none; display: flex; flex-wrap: wrap; background-color: #ccd; }
.head > div { flex: none; width: 150px; height: 30px; }
.list { flex: 1 1 0; min-height: 0; background-color: #eee; }
.foot { flex: none; height: 20px; background-color: #dcc; }
.row { height: 24px; border-bottom: 1px solid #ccc; }
.quarter { height: auto; min-height: 25%; }
.tenth { height: auto; min-height: 10%; }
.nudged { position: relative; top: 5%; }
</style>

<div class="head"><div></div><div></div><div></div></div>
<div class="list">
  <div class="row"></div>
  <div class="row quarter"></div>
  <div class="row nudged"></div>
  <div class="row tenth"></div>
  <div class="row"></div>
</div>
<div class="foot"></div>
