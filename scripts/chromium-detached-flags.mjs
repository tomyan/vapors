// Chromium's :hover, :active, :focus and :focus-within on an element
// moved out of the document and put back, for
// crates/elements/src/flag_detached_tests.rs (docs/plans/flag-holders.md):
// #a in #p1 holds the flag; it is appended to a <div> that is in no
// document; the flag moves on (the pointer moves or comes up, or #b
// takes focus); #a is appended to #p1 again. A second run of each puts
// it back before the flag moves. After each step every element's flags
// are printed, at once and again two frames later. Where the flag moved
// while #a was out, #a and #p1 must be without it once #a is back, on
// both lines: that is what the tests cite, and the script fails if
// Chromium answers otherwise.
//
// Usage: node scripts/chromium-detached-flags.mjs
// Needs node 22 or later and chromium ($CHROME overrides). Exits 1
// naming the step that failed.
import {spawn} from 'node:child_process';
import {mkdtemp, rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';

// a cold Chromium took 58 s to its first page here
// (COLD_START in crates/text/src/comparison/chromium_warm.rs)
const START_MS = 60000;
// one protocol call: the whole run of 6 cases took about 10 s here
// (2026-12-05), a call well under 1 s; a call past this has hung
const CALL_MS = 10000;
// #a is y 0..20 and #b y 20..40 while #a is in #p1; #b is y 0..20 while
// it is out. (5, 60) is over neither.
const PAGE = `<!doctype html><style>body{margin:0}#a,#b{height:20px}</style>
<div id=p1><div id=a tabindex=0></div></div><div id=p2><div id=b tabindex=0></div></div><script>
window.apart=document.createElement('div');window.log=[];
const $=id=>id==='a'?window.a_:document.getElementById(id);window.a_=document.getElementById('a');
const flags=e=>['hover','active','focus','focus-within'].filter(f=>e.matches(':'+f)).join(' ')||'-';
const state=()=>['a','p1','p2','b'].map(id=>id+'['+flags($(id))+']').join(' ')+
 ' body['+flags(document.body)+'] active='+(document.activeElement?.id||document.activeElement?.nodeName);
const frames=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
window.note=async label=>{log.push(label+': '+state());await frames();log.push(label+', 2 frames on: '+state());};
window.out=()=>window.apart.append(window.a_);
window.back=()=>document.getElementById('p1').append(window.a_);
</script>`;

const sleep = ms => new Promise(r => setTimeout(r, ms));

async function launch(dir) {
  const port = 9300 + Math.floor(Math.random() * 600);
  const env = {...process.env};
  delete env.DBUS_SESSION_BUS_ADDRESS; // with it, HTTP loads wait 120 s (docs/web.md)
  const args = ['--headless=new', '--no-sandbox', `--remote-debugging-port=${port}`,
    `--user-data-dir=${join(dir, 'profile')}`, 'about:blank'];
  const browser = spawn(process.env.CHROME || 'chromium', args, {env, detached: true, stdio: 'ignore'});
  const failed = {};
  browser.once('error', error => { failed.error = error; });
  return {browser, page: await firstPage(port, failed)};
}

async function firstPage(port, failed) {
  for (const end = Date.now() + START_MS; Date.now() < end; await sleep(200)) {
    if (failed.error) throw new Error(`${failed.error.message}; fix: install chromium or set CHROME`);
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const page = list.find(t => t.type === 'page');
      if (page) return page;
    } catch {}
  }
  throw new Error(`no Chromium page on port ${port} within ${START_MS} ms; fix: check that chromium starts headless`);
}

async function connect(page) {
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail; });
  let id = 0; const waiting = new Map();
  ws.onmessage = m => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); waiting.delete(d.id); };
  // a closed socket or a call past its deadline fails what waits on it
  const drop = why => { for (const answer of waiting.values()) answer({error: {message: why}}); waiting.clear(); };
  ws.onclose = () => drop('the socket to Chromium closed');
  ws.onerror = () => drop('the socket to Chromium failed');
  const send = (method, params = {}) => new Promise((ok, fail) => {
    const sent = ++id;
    const late = setTimeout(() => { waiting.delete(sent); fail(new Error(`${method}: no answer in ${CALL_MS} ms`)); }, CALL_MS);
    waiting.set(sent, d => { clearTimeout(late); d.error ? fail(new Error(`${method}: ${d.error.message}`)) : ok(d.result); });
    try { ws.send(JSON.stringify({id: sent, method, params})); }
    catch (error) { clearTimeout(late); waiting.delete(sent); fail(new Error(`${method}: ${error.message}`)); }
  });
  return {ws, send};
}


const mouse = (send, type, x, y, buttons = 0) => send('Input.dispatchMouseEvent',
  {type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', buttons, clickCount: type === 'mouseMoved' ? 0 : 1});

// Each case: [label, step], a step being page script or a function of `send`.
// GONE names, for the cases where the flag moves while #a is out, the
// flag #a and #p1 must not show once #a is back.
const GONE = {
  'hover, the pointer moves away while #a is out': 'hover',
  'active, the button comes up while #a is out': 'active',
  'focus, #b takes focus while #a is out': 'focus',
};
const CASES = {
  'hover, the pointer moves away while #a is out': [
    ['pointer on #a', s => mouse(s, 'mouseMoved', 5, 5)],
    ['#a moved out', 'out()'],
    ['pointer moved to (5, 60)', s => mouse(s, 'mouseMoved', 5, 60)],
    ['#a put back', 'back()'],
  ],
  'hover, #a put back before the pointer moves': [
    ['pointer on #a', s => mouse(s, 'mouseMoved', 5, 5)],
    ['#a moved out', 'out()'],
    ['#a put back', 'back()'],
    ['pointer moved to (5, 60)', s => mouse(s, 'mouseMoved', 5, 60)],
  ],
  'active, the button comes up while #a is out': [
    ['pointer on #a', s => mouse(s, 'mouseMoved', 5, 5)],
    ['pressed on #a', s => mouse(s, 'mousePressed', 5, 5, 1)],
    ['#a moved out', 'out()'],
    ['released at (5, 5)', s => mouse(s, 'mouseReleased', 5, 5)],
    ['#a put back', 'back()'],
  ],
  'active, #a put back before the button comes up': [
    ['pointer on #a', s => mouse(s, 'mouseMoved', 5, 5)],
    ['pressed on #a', s => mouse(s, 'mousePressed', 5, 5, 1)],
    ['#a moved out', 'out()'],
    ['#a put back', 'back()'],
    ['released at (5, 5)', s => mouse(s, 'mouseReleased', 5, 5)],
  ],
  'focus, #b takes focus while #a is out': [
    ['#a focused', 'a_.focus()'],
    ['#a moved out', 'out()'],
    ['#b focused', "document.getElementById('b').focus()"],
    ['#a put back', 'back()'],
  ],
  'focus, #a put back before focus moves': [
    ['#a focused', 'a_.focus()'],
    ['#a moved out', 'out()'],
    ['#a put back', 'back()'],
    ['#b focused', "document.getElementById('b').focus()"],
  ],
};

async function run(send, name, steps) {
  const evaluate = async expression => {
    const got = await send('Runtime.evaluate', {expression, returnByValue: true, awaitPromise: true});
    if (got.exceptionDetails) throw new Error(`${name}: ${expression}: ${got.exceptionDetails.text}`);
    return got.result.value;
  };
  await send('Page.navigate', {url: 'data:text/html,' + encodeURIComponent(PAGE)});
  await sleep(500);
  // the pointer starts over nothing
  await mouse(send, 'mouseMoved', 5, 60);
  for (const [label, step] of steps) {
    if (typeof step === 'string') await evaluate(step); else await step(send);
    await evaluate(`note(${JSON.stringify(label)})`);
  }
  const log = await evaluate("log.join('\\n')");
  if (GONE[name]) refuseFlag(name, log, GONE[name]);
  return `-- ${name}\n` + log;
}

// Throws unless both "#a put back" lines show #a and #p1 without `flag`
// (`focus` also refuses `focus-within`).
function refuseFlag(name, log, flag) {
  const lines = log.split('\n').filter(line => line.startsWith('#a put back'));
  if (lines.length !== 2) throw new Error(`${name}: ${lines.length} "#a put back" lines, 2 wanted`);
  for (const line of lines) {
    for (const id of ['a', 'p1']) {
      const held = line.match(new RegExp(`\\b${id}\\[([^\\]]*)\\]`));
      if (!held) throw new Error(`${name}: no ${id}[...] in "${line}"`);
      if (held[1].includes(flag)) {
        throw new Error(`${name}: #${id} shows :${flag} once #a is back ("${line}"); ` +
          'crates/elements/src/flag_detached_tests.rs and docs/plans/flag-holders.md 2a say it does not: ' +
          'this Chromium differs from 157.0.8103.0, so decide which the tests follow');
      }
    }
  }
}

const dir = await mkdtemp(join(tmpdir(), 'detached-flags-'));
let browser, socket;
try {
  // a case renamed without its check would be read unchecked
  for (const name of Object.keys(GONE)) if (!CASES[name]) throw new Error(`GONE names "${name}", which is no case`);
  const started = await launch(dir);
  browser = started.browser;
  const {ws, send} = await connect(started.page);
  socket = ws;
  await send('Page.enable');
  await send('Emulation.setFocusEmulationEnabled', {enabled: true});
  console.log((await send('Browser.getVersion')).product + '\n');
  for (const [name, steps] of Object.entries(CASES)) console.log(await run(send, name, steps) + '\n');
} catch (error) {
  console.error(`chromium-detached-flags: ${error.message}; rerun: node scripts/chromium-detached-flags.mjs`);
  process.exitCode = 1;
} finally {
  // open, it would keep node alive after a failure
  socket?.close();
  // it may have gone already; the profile is removed either way
  try { if (browser?.pid) process.kill(-browser.pid); } catch {}
  // the killed Chromium may still be writing its profile
  await rm(dir, {recursive: true, force: true, maxRetries: 10, retryDelay: 200});
}
