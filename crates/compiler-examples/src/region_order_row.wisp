<script>
// A copy of gui-bench-app's ui/order_row.wisp: its style and template are
// the bench's, held equal by vapors-compiler's region_select_bench tests
// (E559 P2). The number and amount are the dashboard's for order `index`
// (docs/gui-bench/spec/dashboard.rs order, cents), without its thousands
// separator, so rows of different orders hold different strings as the
// bench's do; the rest is literal.
#[prop]
let index: usize = 0;
let amount_at_end = false;
let cents = (index as u64 * 7919) % 500_000 + 1_000;
let (number, amount) = (format!("#{}", 10200 + index), format!("${}.{:02}", cents / 100, cents % 100));
let (name, initials) = ("Ada Lovelace".to_string(), "AL".to_string());
let fill_width = 60.0_f32;
let (avatar_back, pill_back, pill_fore) = (vapors_dom::Rgba { r: 79, g: 70, b: 229, a: 255 }, vapors_dom::Rgba { r: 79, g: 70, b: 229, a: 255 }, vapors_dom::Rgba { r: 79, g: 70, b: 229, a: 255 });
let label = "Paid".to_string();
</script>

<style>
.order-row { position: relative; height: 52px; box-sizing: border-box; border-bottom: 1px solid #f3f4f6; }
.order-row:hover { background-color: #eef2ff; }
.cell { position: absolute; top: 0; height: 51px; display: flex; align-items: center; }
.c-number { left: 24px; font-size: 14px; color: #6b7280; }
.c-customer { left: 140px; gap: 12px; font-size: 14px; color: #111827; }
.c-status { left: 440px; }
.c-progress { left: 600px; }
.c-amount { left: 848px; width: 120px; justify-content: flex-end; font-size: 14px; font-weight: 600; color: #111827; }
.c-amount.at-end { left: auto; right: 24px; }
.order-avatar { flex: none; width: 28px; height: 28px; border-radius: 14px; color: #ffffff; font-size: 11px; font-weight: 600; display: flex; align-items: center; justify-content: center; }
.pill { height: 22px; padding: 0 10px; border-radius: 11px; font-size: 12px; font-weight: 600; display: flex; align-items: center; }
.track { position: relative; width: 120px; height: 6px; border-radius: 3px; background-color: #e5e7eb; }
/* The fill is `progress` * 1.2 px wide, bound by style:width (FLAGS.md). */
.fill { position: absolute; left: 0; top: 0; height: 6px; border-radius: 3px; background-color: #4f46e5; }
</style>

<div class="order-row">
  <div class="cell c-number"><span class="order-number">{number}</span></div>
  <div class="cell c-customer">
    <div class="order-avatar" style:background-color={avatar_back}>{initials}</div>
    <span class="order-name">{name}</span>
  </div>
  <div class="cell c-status"><div class="pill" style:background-color={pill_back} style:color={pill_fore}>{label}</div></div>
  <div class="cell c-progress"><div class="track"><div class="fill" style:width={fill_width}></div></div></div>
  <div class="cell c-amount" class:at-end={amount_at_end}><span class="order-amount">{amount}</span></div>
</div>
