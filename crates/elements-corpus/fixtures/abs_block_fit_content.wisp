<style>
/* viewport 640x240 */
/* An absolutely positioned block box with `left` set and `width` and
   `right` auto is as wide as its text fits in what its containing
   block has past `left` (CSS Positioned Layout 3, 5.1: fit-content in
   the inset-modified containing block). Its text is "Maria Gonzalez"
   at 14 px, in containing blocks 150, 200, 240 and 400 px wide. With
   10 px past `left` the box is its widest word; with 60 px it is
   60 px, the text on two lines, not the width of the wider line; with
   100 px and 260 px it is the text on one line. (lead entry 250) */
body { margin: 8px; font-size: 14px; line-height: 20px; }
.cb { position: relative; height: 44px; margin-bottom: 4px; background-color: #eef; }
.w150 { width: 150px; } .w200 { width: 200px; } .w240 { width: 240px; } .w400 { width: 400px; }
.block { position: absolute; left: 140px; top: 0; background-color: #fcc; }
</style>
<div class="cb w150"><div class="block">Maria Gonzalez</div></div>
<div class="cb w200"><div class="block">Maria Gonzalez</div></div>
<div class="cb w240"><div class="block">Maria Gonzalez</div></div>
<div class="cb w400"><div class="block">Maria Gonzalez</div></div>
