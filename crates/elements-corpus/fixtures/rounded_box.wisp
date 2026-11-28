<style>
/* viewport 640x400 */
/* rounded border boxes: a box is hit by its border box with its radii,
   so a click in a cut-off corner misses it (rounded_box.events). With no
   overflow clip a child that overflows past the corner is still hit
   there. With overflow hidden and a thick border the box's own hit
   follows its border curve and its child's the padding curve, which
   differ. */
body { margin: 0; padding: 16px; background-color: #e9ecef; display: flex; gap: 24px; }
.round { width: 120px; height: 80px; background-color: #ffffff; border-radius: 20px; }
.over { width: 30px; height: 30px; margin: -10px 0 0 -10px; background-color: #1976d2; }
.thick { border: 8px solid #7b1fa2; overflow: hidden; }
.wide { width: 160px; height: 30px; background-color: #2e7d32; }
</style>

<div class="round" id="plain"></div>
<div class="round" id="holder"><div class="over" id="over"></div></div>
<div class="round thick" id="thick"><div class="wide" id="wide"></div></div>
