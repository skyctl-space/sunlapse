'use strict';
// The window of a session. All decisions are made and kept by the Rust side; this only shows them and sends what the user wants.
const $ = id => document.getElementById(id), all = q => [...document.querySelectorAll(q)];
const tauri = window.__TAURI__;
const VIEWS = ['stack', 'aligned', 'calibrated', 'processed'];
const NAMES = { stack: 'Stack', aligned: 'Aligned', calibrated: 'Sharpened', processed: 'Finished' };
const TIPS = { stack: 'The picture as recorded', aligned: 'On the limb, cropped', calibrated: 'Sharpened, with its tone curve', processed: 'Colored, as it goes into the video' };
const STAGES = ['blink', 'align', 'calibrate', 'finish', 'render'], STAGE_OF = { aligned: 'align', calibrated: 'calibrate', processed: 'finish' };
const DOING = { blink: 'Sorting the stacks', align: 'Aligning', calibrate: 'Sharpening', finish: 'Coloring', render: 'Making the video' };
const WHY = { bump: 'The mount moved', dark: 'Too dark', dim: 'Dim', patchy: 'Patchy', 'no limb': 'No clear edge', 'too small': 'Would make the picture smaller' };
const WORDS = { sharpening: 'Sharpening', color: 'Color' }, KIND = { calibrated: 'sharpening', processed: 'color' };
const MAC = /Mac/.test(navigator.platform), WIN = /^Win/.test(navigator.platform);
const FILES = MAC ? 'the Finder' : WIN ? 'the Explorer' : 'the file manager', BIN = WIN ? 'Recycle Bin' : 'Trash', CMD = MAC ? 'Cmd' : 'Ctrl';

let s = null;            // the session as the Rust side describes it
let also = new Map();    // settings key -> the frames that have a picture with these settings outside the stage's folder
let at = 0;              // the frame shown
let from = null;         // the other end of the selection, or null
let view = 'processed', compare = 'after', holding = false, contrast = false, playing = false;
let zoom = 0, centre = [.5, .5], splitAt = .5; // 0 is the whole picture, 1 every pixel of it, 2 twice as large
let tab = 'frames', fps = 12;
let mem = {};            // what is remembered until the next time: see keep()
let out = { what: 'video', stage: 'sharpened', tiff: false, part: false, logo: false, width: 1920, height: 1080, zoom: 1, x: .5, y: .5, fps: null, mark: null }; // what is exported; places are parts of the whole
let undo = [];           // {text, run}, the latest last
let work = { running: false, runs: 0 };
let edition = 0;         // changes when pictures may have been made again with the same settings
let turn = 0;            // counts changes, so that an answer from before a change is not taken for the present state
let draft = null;        // the adjustments as they are in the panel: {sharpening, color}
let base = {};           // for each kind with changes that are not saved yet: what it was before them

// ---- talking to the Rust side ---------------------------------------------------------------------------------------------------
async function call(name, args = {}) {
  if (tauri) return tauri.core.invoke('call', { name, args });
  const r = await fetch('/call/' + name, { method: 'POST', body: JSON.stringify(args) });
  if (!r.ok) throw await r.text();
  return r.json();
}
function shell(name, args) { if (!tauri) throw 'Only the app can do this'; return tauri.core.invoke(name, args); }
function fail(e) { $('error').hidden = false; $('error').firstElementChild.textContent = String(e.message || e); }
const attempt = f => async (...a) => { try { $('error').hidden = true; return await f(...a); } catch (e) { fail(e); } };
async function change(name, args) { turn++; const v = await call(name, { date: s.date, ...args }); turn++; take(v); return v; }
async function reload() {
  if (!s) return;
  const mine = turn, v = await call('session', { date: s.date });
  if (mine === turn && s && v.date === s.date) take(v);
}

/** Remembers something for the next time the window opens. */
const later4 = {}; let keeper = 0;
function keep(key, value) {
  mem[key] = later4[key] = value; clearTimeout(keeper);
  keeper = setTimeout(async () => { const changes = { ...later4 }; for (const k in changes) delete later4[k]; await call('remember', { changes }).catch(() => {}); }, 250);
}

// ---- words ----------------------------------------------------------------------------------------------------------------------
const time = c => c.length === 6 ? `${c.slice(0, 2)}:${c.slice(2, 4)}:${c.slice(4)}` : `No. ${c}`; // pictures without times are numbered
const count = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const day = (d, year) => new Date(d + 'T12:00').toLocaleDateString('en-GB', { day: 'numeric', month: 'long', ...(year ? { year: 'numeric' } : {}) });
/** A day by its date, or by the name of the folder it was made from. */
const called = (d, year) => /^\d{4}-\d\d-\d\d$/.test(d) ? day(d, year) : d;
function when(t, words) {
  const d = new Date(t * 1000), hm = d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  if (d.toDateString() === new Date().toDateString()) return words ? `today at ${hm}` : hm;
  return d.toLocaleDateString('en-GB', { day: 'numeric', month: words ? 'long' : 'short' }) + (words ? ' at ' : ' ') + hm;
}
const about = x => x < 50 ? 'less than a minute' : `about ${Math.round(x / 60) || 1} min`;
const gb = b => (b / 1e9).toFixed(1) + ' GB', mb = b => Math.round(b / 1e6) + ' MB';
const pixels = z => `${Math.floor(z.w)} × ${Math.floor(z.h)}`;
const big = t => t[0].toUpperCase() + t.slice(1);
// The reasons are written for a log; these are the same ones for a narrow list. The full text is in the tooltip.
function brief(r) {
  const n = r.match(/([\d.]+) %/)?.[1], x = r.match(/noise ([\d.]+) times/)?.[1];
  if (/^bump/.test(r)) return `picture ${n} % larger without it`;
  if (/^too small/.test(r)) return `only ${r.match(/\d+ x \d+/)[0].replace('x', '×')} pixels`;
  if (/level .* median/.test(r)) return `${n} % of the usual light`;
  if (/sharpness .* median/.test(r)) return `${n} % of the usual sharpness`;
  if (x) return `${x} times the usual noise`;
  if (/^patchy|tiles|patchwork/.test(r)) return `tiles differ by ${n} %`;
  return r.replace(/^[^:]*: /, '');
}
const cause = f => WHY[f.verdict.reason.split(':')[0]] || 'Other reasons';
const isMarked = f => f.verdict.keep && !f.verdict.by_user && f.grade && f.grade !== 'good';
const why = f => !f.verdict.keep ? (f.verdict.by_user ? 'left out by you' : brief(f.verdict.reason)) : isMarked(f) ? brief(f.note) : '';

// ---- small helpers ---------------------------------------------------------------------------------------------------------------
function el(tag, props = {}, ...kids) {
  const { data, aria, ...rest } = props, e = Object.assign(document.createElement(tag), rest);
  for (const k in data) e.dataset[k] = data[k];
  for (const k in aria) e.setAttribute('aria-' + k, aria[k]);
  e.append(...kids.filter(k => k != null && k !== false)); return e;
}
function icon(name, cls = '') {
  const v = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  v.setAttribute('class', 'i ' + cls); v.setAttribute('aria-hidden', 'true'); u.setAttribute('href', '#i-' + name); v.append(u); return v;
}
/** Puts new content in a box without losing the place of the keyboard. */
function refill(box, ...kids) {
  const id = box.contains(document.activeElement) ? document.activeElement.dataset.id : null, y = box.scrollTop;
  box.replaceChildren(...kids.filter(Boolean)); box.scrollTop = y;
  if (id) [...box.querySelectorAll('[data-id]')].find(b => b.dataset.id === id)?.focus({ preventScroll: true });
}
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const sleep = ms => new Promise(r => setTimeout(r, ms));
/** A copy with the numbers as they were typed: the Rust side has 32 bits for them, which makes 1.7 a 1.7000000476837158. */
const plain = x => JSON.parse(JSON.stringify(x), (_, v) => typeof v === 'number' ? +v.toPrecision(7) : v);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// ---- which picture --------------------------------------------------------------------------------------------------------------
const made = (i, show, key) => !!key && (s.frames[i][show] === key || !!also.get(key)?.has(i));
/** The panel has settings that are not saved yet, for this step. */
const unsaved = show => (show === 'calibrated' || show === 'processed') && !!(base.sharpening && !same(base.sharpening, draft.sharpening) || show === 'processed' && base.color && !same(base.color, draft.color));
/** The settings are others than those of the video, for this step. */
const adjusted = show => !!s.keys.video && (unsaved(show) || (show === 'calibrated' || show === 'processed') && (s.next.sharpening || show === 'processed' && s.next.color));
/** The same, or the frames were aligned again since. */
const pending = show => adjusted(show) || !!s.keys.video && (show === 'calibrated' || show === 'processed') && s.keys.video[show] !== s.keys.new[show];
const isNew = (i, show) => pending(show) && !unsaved(show) && made(i, show, s.keys.new[show]);
const adjusting = () => tab === 'sharpening' || tab === 'color', exporting = () => tab === 'export';
const comparable = i => !!KIND[view] && !exporting() && s.frames[i].verdict.keep && adjusted(view) && made(i, view, s.keys.video[view]) && !(facts.stack && s.size.aligned);
const mode = () => holding ? 'before' : compare;
/** The picture there is in the files, the one with the new settings first. */
function filed(i, which = mode()) {
  const f = s.frames[i], lost = { show: 'stack', key: '-', lost: true };
  if (view === 'stack') return { show: 'stack', key: '-' };
  if (view === 'aligned') return f.aligned ? { show: 'aligned', key: f.aligned } : lost;
  const want = [s.keys.new[view], s.keys.video?.[view]];
  if (which === 'before') want.reverse();
  const key = want.find(k => made(i, view, k)) || f[view];
  return key ? { show: view, key } : lost;
}
/** The picture with the settings in the panel, made for this frame alone. Its key is the whole question. */
const live = (i, show = view) => ({ show: 'live', key: JSON.stringify({ date: s.date, joined: s.colors?.joined, frame: s.frames[i].name, show, sharpening: draft.sharpening, color: show === 'processed' ? draft.color : {}, ...(partly() && { shown }) }) });
let shown = 'both';                                        // the disc or what is outside, alone, while one adjusts it
const partly = () => shown !== 'both' && tab === 'sharpening' && s.subject === 'sun' && !!draft.sharpening?.outside;
const broken = new Set();        // the ones that could not be made
function source(i, which = mode()) {
  if (exporting()) { const f = filed(i, 'before'), p = s.frames[i].processed; return f.lost && p ? { show: 'processed', key: p } : f; } // it is made of the video as it is
  const f = filed(i, which);
  if (!KIND[view] || playing || which === 'before' && comparable(i)) return f;
  if (partly()) { const p = live(i); return broken.has(p.key) ? f : p; }
  if (!unsaved(view) && (f.key === s.keys.new[view] || s.keys.video && !adjusted(view) && !f.lost)) return f;
  const p = live(i); return broken.has(p.key) ? f : p;
}
const address = (i, p, how) => `${tauri ? tauri.core.convertFileSrc('', 'frame') : '/frame/'}${encodeURIComponent(s.date)}/${encodeURIComponent(s.frames[i].name)}/${p.show}/${p.key}${how ? '?' + how : ''}`;

const caches = { preview: { blobs: new Map(), maps: new Map(), keep: [1600, 48] }, full: { blobs: new Map(), maps: new Map(), keep: [40, 14] } };
function drop(m, n, end = () => {}) { while (m.size > n) { const [k, v] = m.entries().next().value; m.delete(k); end(v); } }
function blob(i, p, full) {
  const c = caches[full ? 'full' : 'preview'], now = p.show === 'live';
  const url = now ? p.key + (full ? ' full' : '') : address(i, p, [full && 'full', contrast && !KIND[p.show] && 'contrast'].filter(Boolean).join('&')), key = url + '#' + edition;
  if (!c.blobs.has(key)) {
    const slow = AbortSignal.timeout(now ? 60000 : 15000), get = u => fetch(u, { signal: slow });
    const b = (now ? call('live', { ...JSON.parse(p.key), full }).then(v => { learn(i, v); return get(address(i, { show: 'live', key: v.id })); }) : get(url)).then(async r => { if (!r.ok) throw await r.text(); return r.blob(); })
      .catch(e => { throw slow.aborted ? 'The picture does not arrive. Is the drive it is on connected and awake?' : e; });
    b.catch(() => c.blobs.delete(key));
    c.blobs.set(key, b); drop(c.blobs, c.keep[0]);
  }
  return [key, c.blobs.get(key), c];
}
function bitmap(i, p, full) {
  const [key, b, c] = blob(i, p, full);
  let m = c.maps.get(key);
  if (m) c.maps.delete(key);                               // the ones used last are kept longest
  else {
    m = { ready: null, promise: b.then(createImageBitmap).then(x => (m.ready = x)) };
    m.promise.catch(() => c.maps.delete(key));
  }
  c.maps.set(key, m); drop(c.maps, c.keep[1], o => o.promise.then(x => x.close(), () => {}));
  return m;
}
/** What is drawn for a frame: its picture and, for the comparison, the one of the video. */
function layers(i, full = !!zoom && !exporting()) {
  const p = source(i), two = mode() === 'split' && comparable(i);
  return { i, view, p, main: bitmap(i, p, full), old: two ? bitmap(i, source(i, 'before'), full) : null };
}
const ready = l => l.main.ready && (!l.old || l.old.ready);

let facts = { i: -1, stack: false };                       // about the frame that was made last: from its stack or aligned, and its histograms
function learn(i, v) {
  const color = v.before_color.even.length ? v.before_color : facts.i === i ? facts.color : null;
  facts = { i, stack: v.stack, sharpening: v.before_tone, color };
  if (i === at) editor?.draw();
}
let drawn = null, busy = false, again = false, sharper = 0, making = false;
async function show() {                                    // one at a time; what was asked for meanwhile comes next, and only the last of it
  again = true;
  if (busy) return;
  busy = true;
  while (again && s) {
    again = false;
    const l = layers(at); let slow = 0;
    if (!ready(l)) {
      if (l.p.show !== 'live') { if (drawn?.i !== at || drawn.view !== view) $('picture').style.opacity = .35; } // the picture of another frame must not pass for this one
      else {
        if (drawn?.i !== at || drawn.view !== view) {      // what is there of this frame, while it is made with the new settings
          const p = filed(at), f = { i: at, view, p, main: bitmap(at, p, !!zoom), old: null };
          await f.main.promise.catch(() => {});
          if (playing || !s) break;
          if (!again && f.main.ready) { drawn = f; paint(); }
        }
        slow = setTimeout(() => { making = true; if (s) badge(); }, 700);
      }
    }
    let bad = null;
    try { await Promise.all([l.main.promise, l.old?.promise]); } catch (e) { bad = e; }
    clearTimeout(slow); if (making) { making = false; if (s) badge(); }
    if (bad) {
      if (l.p.show === 'live') { broken.add(l.p.key); again = true; fail(bad); } else if (l.i === at && !again) { drawn = null; paint(); fail(bad); }
      continue;
    }
    if (playing || !s) break;
    drawn = l; paint();
    clearTimeout(sharper);
    if (!again) sharper = setTimeout(async () => {         // standing still: every pixel there is, and what the panel needs
      const f = layers(at, true);
      try { await Promise.all([f.main.promise, f.old?.promise]); } catch { return; }
      if (f.i === at && !playing && drawn === l) { drawn = f; paint(); }
      if (s && adjusting() && (facts.i !== at || !facts[tab])) blob(at, live(at, tab === 'color' ? 'processed' : 'calibrated'), false)[1].catch(() => {});
    }, 160);
  }
  busy = false;
}
const sized = l => l.p.show === 'stack' || l.p.show === 'live' && facts.stack || l.p.show === 'processed' && !s.size.aligned ? s.size.stack : s.size.aligned || s.size.now;
/** Where the picture goes, in CSS pixels. */
function place(l, zoomed = zoom) {
  const c = $('picture'), w = c.clientWidth, h = c.clientHeight, b = l.main.ready;
  if (exporting()) {                                       // the picture and the frame on it, both whole
    const [fx, fy, fw, fh] = cropOf(b.width, b.height), x = Math.min(0, fx), y = Math.min(0, fy), W = Math.max(b.width, fx + fw) - x, H = Math.max(b.height, fy + fh) - y;
    const k = Math.min((w - 36) / W, (h - 36) / H); return [(w - W * k) / 2 - x * k, (h - H * k) / 2 - y * k, b.width * k, b.height * k];
  }
  if (!zoomed) { const k = Math.min(w / b.width, h / b.height); return [(w - b.width * k) / 2, (h - b.height * k) / 2, b.width * k, b.height * k]; }
  const W = Math.floor(sized(l).w) * zoomed, H = W * b.height / b.width, put = (view, all, mid) => all <= view ? (view - all) / 2 : clamp(view / 2 - mid * all, view - all, 0);
  return [put(w, W, centre[0]), put(h, H, centre[1]), W, H];
}
function paint() {
  const c = $('picture'), g = c.getContext('2d'), r = devicePixelRatio, w = Math.round(c.clientWidth * r), h = Math.round(c.clientHeight * r);
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, h);
  $('split').hidden = !drawn?.old; $('crop').hidden = !exporting() || !drawn || !ready(drawn) || !framing() && !marked();
  if (!drawn || !ready(drawn)) return;
  g.imageSmoothingQuality = 'high';
  const [px, py, pw, ph] = place(drawn);
  if (exporting()) { const [x, y, fw, fh] = cropOf(pw, ph); g.fillStyle = '#000'; g.fillRect(px + x, py + y, fw, fh); frame(px + x, py + y, fw, fh); }
  g.drawImage(drawn.main.ready, px, py, pw, ph);
  if (drawn.old) {
    g.save(); g.beginPath(); g.rect(0, 0, c.clientWidth * splitAt, c.clientHeight); g.clip();
    g.clearRect(0, 0, w, h); g.drawImage(drawn.old.ready, ...place(drawn)); g.restore();
  }
  const f = s.frames[drawn.i];
  c.style.opacity = drawn.i !== at ? .35 : !f.verdict.keep ? .5 : 1;
  c.classList.toggle('zoom', !!zoom && !exporting());
}
let filling = 0;
async function fill() {                                    // fetches the kept frames after the present one, so that playing does not wait
  const mine = ++filling, order = kept(), k = Math.max(0, order.findIndex(i => i >= at)), todo = order.slice(k).concat(order.slice(0, k));
  await Promise.all(Array.from({ length: 4 }, async () => {
    while (todo.length && mine === filling && s) { const i = todo.shift(); try { await blob(i, filed(i), false)[1]; } catch { return; } }
  }));
}

// ---- playing -------------------------------------------------------------------------------------------------------------------
const kept = () => s.frames.flatMap((f, i) => f.verdict.keep ? [i] : []);
function play(on) {
  playing = on && kept().length > 1;
  $('play').classList.toggle('on', playing);
  $('play').setAttribute('aria-label', playing ? 'Pause' : 'Play');
  if (!playing) { refresh(); fill(); return; }
  from = null; toast(); clearTimeout(sharper); refresh();
  let due = performance.now(), n = 0;
  const order = kept(), mine = order;
  play.order = mine;
  n = order.findIndex(i => i >= at); if (n < 0) n = 0;
  const step = now => {
    if (!playing || play.order !== mine) return;
    for (let a = 1; a <= (zoom && !exporting() ? 4 : 6); a++) layers(order[(n + a) % order.length]);
    const next = (n + 1) % order.length, l = layers(order[next]);
    if (now >= due && ready(l)) {
      n = next; at = order[n]; drawn = l; paint(); label(); timeline();
      due = Math.max(due + 1000 / speed(), now - 1000 / speed());
    }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}
function go(i, extend) {
  if (playing) play(false);
  if (extend) from ??= at; else from = null;
  at = clamp(i, 0, s.frames.length - 1);
  if (from === at) from = null;
  if (!extend) toast();
  refresh();
}

// ---- deciding ------------------------------------------------------------------------------------------------------------------
const selected = () => { const a = Math.min(at, from ?? at), b = Math.max(at, from ?? at); return Array.from({ length: b - a + 1 }, (_, k) => a + k); };
const decide = attempt(async (frames, keep) => {
  if (playing) play(false);
  const list = frames.filter(i => s.frames[i].verdict.keep !== keep);
  if (!list.length) return;
  const old = list.map(i => ({ frame: s.frames[i].name, verdict: s.frames[i].verdict })), first = s.frames[list[0]];
  await change('decide', { frames: list.map(i => s.frames[i].name), keep });
  const text = `${list.length === 1 ? time(first.clock) : count(list.length, 'frame')} ${keep ? 'taken back' : 'left out'}`;
  undo.push({ text, run: async () => { await change('restore_verdicts', { verdicts: old }); at = Math.max(0, s.frames.findIndex(f => f.name === old[0].frame)); from = null; } });
  if (list.length > 1) from = null;
  toast(text + (keep && smaller() ? `. The whole picture gets smaller, ${pixels(s.size.now)}` : ''));
  refresh();
});
const minuteOption = m => el('option', { value: String(m), textContent: `up to ${count(m, 'minute')} away` });
$('average').querySelector('select').append(...[1, 2, 3, 5].map(minuteOption));
$('average').querySelector('select').onchange = attempt(async e => {
  if (playing) play(false);
  const old = s.average.minutes, minutes = +e.target.value, text = minutes ? `Every picture will be averaged with those up to ${count(minutes, 'minute')} away` : 'Every picture will stay alone';
  await change('average', { minutes });
  undo.push({ text, run: () => change('average', { minutes: old }) });
  toast(text); refresh();
});
const joinColors = attempt(async () => {
  if (playing) play(false);
  const on = !s.colors.joined, text = on ? 'Red and blue will be laid on green' : 'The colors will stay as recorded';
  await change('colors', { on });
  undo.push({ text, run: () => change('colors', { on: !on }) });
  toast(text); refresh();
});
const derotate = attempt(async () => {
  if (playing) play(false);
  const on = !s.field.back, text = on ? 'Every frame will be turned back' : 'The frames will stay as recorded';
  await change('derotate', { on });
  undo.push({ text, run: () => change('derotate', { on: !on }) });
  toast(text); refresh();
});
function toss() {
  if (playing) return play(false);                         // the eye is later than the video: stop first, then choose the frame
  const f = selected(); decide(f, !f.some(i => s.frames[i].verdict.keep));
}
const back = attempt(async () => { await flush(); const u = undo.at(-1); if (!u) return; toast(); await u.run(); undo.splice(undo.indexOf(u), 1); refresh(); });
let fading = 0;
function toast(text) {
  clearTimeout(fading); $('toast').hidden = !text; $('toast').firstElementChild.textContent = text || '';
  if (text) fading = setTimeout(() => toast(), 9000);
}
const smaller = () => s.size.aligned && s.size.now.w * s.size.now.h < s.size.aligned.w * s.size.aligned.h * .995;

// ---- adjusting -----------------------------------------------------------------------------------------------------------------
let saver = 0, pressed = false, words = '', saving = Promise.resolve();
/** Changes the settings of the open panel. They are seen at once, and saved when the hand is still. */
function edit(what, f) {
  if (exporting()) { f(out); keep('export', plain(out)); sync(); paint(); return; }
  if (playing) play(false);
  base[tab] ??= plain(draft[tab]); f(draft[tab]); words = what;
  if (!KIND[view] || tab === 'color') view = tab === 'color' ? 'processed' : 'calibrated';
  if (compare === 'before') compare = 'after';
  sync(); tools(); badge(); show(); later();
}
function later() { clearTimeout(saver); if (!pressed && Object.keys(base).length) saver = setTimeout(save, 400); }
const save = attempt(() => (saving = saving.then(async () => {
  clearTimeout(saver);
  const was = base, changed = Object.keys(was).filter(k => !same(was[k], draft[k])), text = words;
  if (!changed.length) { base = {}; return; }
  const old = { ...plain(draft), ...was }, args = Object.fromEntries(changed.map(k => [k, plain(draft[k])]));
  base = {};
  // what is changed while this is on its way counts from here
  try { await change('adjust', args); } catch (e) { take(s); throw e; }
  undo.push({ text, run: () => change('adjust', old) }); refresh();
})));
const flush = async () => { await save(); await saving.catch(() => {}); };
const state = () => exporting() ? out : draft[tab];         // what the controls of the open panel change
/** Takes other settings into use as a whole, and shows them on the frame on the screen. */
const newLook = attempt(async (name, args, text) => {
  if (playing) play(false);
  await flush();
  const old = plain(draft), was = [s.looks.sharpening.now, s.looks.color.now];
  await change(name, args);
  const other = ['sharpening', 'color'].find((k, i) => s.looks[k].now !== was[i]);
  if (!other) { toast(); return refresh(); }
  undo.push({ text, run: () => change('adjust', old) });
  if (adjusting() && !same(old, draft) && same(old[tab], draft[tab])) setTab(other); else if (!KIND[view]) view = 'processed';
  compare = 'after'; from = null;
  refresh();
});
const choose = attempt(async () => { const file = tauri ? await shell('choose_look') : prompt('Settings file'); if (file) await newLook('look', { file }, 'the imported settings'); });

// ---- the header ----------------------------------------------------------------------------------------------------------------
const nameOf = path => path.split(/[\\/]/).pop();
const runsHere = () => work.running && !work.export && !work.trying && s && work.date === s.date;
function news() {                                          // what is decided but not in the video
  const n = s.next, p = [];
  if (n.sharpening) p.push('new sharpening');
  if (n.color) p.push('new color');
  if (n.field) p.push(!s.field.turned ? 'another alignment' : s.field.back ? 'the field turned back' : 'the field left turning');
  if (n.left_out) p.push(count(n.left_out, 'frame') + ' left out');
  if (n.taken_back) p.push(n.taken_back + ' taken back');
  return p.length ? p.join(', ') : n.stale ? 'some changes' : '';
}
function head() {
  const running = work.running, fresh = s && news(); if (s) videos();
  document.body.classList.toggle('empty', !s);
  $('day').firstElementChild.textContent = s ? called(s.date, true) : 'Choose a day'; $('day').title = s?.pictures?.folder || '';
  $('going').hidden = $('stop').hidden = !running; $('doing-more').hidden = !s; $('next').hidden = running; $('run').hidden = running || !s; $('video').hidden = !s;
  $('doing-more').hidden ||= !!work.export || work.trying; $('bar').hidden = !!work.trying;
  $('stop').disabled = stopping; $('stop').textContent = stopping ? 'Stopping…' : 'Stop';
  if (running) {
    const part = work.part || 0, n = Math.round(part * work.frames);
    $('bar').setAttribute('aria-valuenow', Math.round(part * 100)); $('bar').firstElementChild.style.transform = `scaleX(${part})`;
    const t = [work.trying ? 'PixInsight is working on one frame' : work.export ? `Exporting ${nameOf(work.export)}, ${Math.round(part * 100)} %` : work.doing ? `${work.doing}, ${Math.round(part * 100)} %` : work.step ? `${work.stage === 'finish' && s?.date === work.date && s.looks.color.settings.pixinsight ? 'Coloring in PixInsight' : DOING[work.stage]}${work.stage === 'render' || !work.frames ? '' : ` ${n} of ${work.frames}`}` : `Reading the stacks, ${Math.round(part * 100)} %`];
    if (work.step) t.push(`step ${work.step} of ${work.steps}`);
    if (work.left != null) t.push(`${about(work.left)} left`);
    $('doing').textContent = (s?.date === work.date ? '' : called(work.date) + ': ') + t.join(', ');
  } else if (s) {
    const n = kept().length, stopped = work.stopped && !work.export && !work.trying && work.date === s.date && fresh && stoppedAt === turn;
    $('next').replaceChildren(...(stopped ? ['Stopped. Finished frames are kept, the next video goes on from there. ']
      : !s.video ? [s.frames.some(f => f.processed) ? 'No video yet. ' : `Adjust the picture, then make the video of ${count(n, 'frame')}. `] : !fresh ? [el('span', { className: 'soft', textContent: `The video is up to date: ${count(n, 'frame')}, ${Math.round(n / s.fps)} s` })]
      : [`Not in the video yet: ${fresh}. `]), ...(s.next.stale ? [el('span', { className: 'soft num', textContent: big(about(s.next.seconds)) })] : []));
    $('next').title = $('next').textContent;
  } else $('next').textContent = '';
  const idle = !s || !s.next.stale;
  $('run').disabled = idle || n2() < 2; $('run').title = idle ? 'Nothing has changed since the video was made' : n2() < 2 ? 'A video needs at least two frames' : '';
  $('run').textContent = s && !s.video ? 'Make video' : 'Update video';
}
const n2 = () => s ? kept().length : 0;

// ---- the picture's bar ---------------------------------------------------------------------------------------------------------
/** How a step of the shown frame stands: words, color, icon. */
function status(show) {
  const f = s.frames[at], V = s.keys.video, same = [V && f.in_video ? 'as in the video' : 'ready', 'soft', 'check'];
  if (show === 'stack') return ['as recorded', 'soft', 'check'];
  if (!f.verdict.keep) return ['left out', 'coral', 'old'];
  const has = show === 'aligned' ? !!f.aligned : !unsaved(show) && made(at, show, s.keys.new[show]);
  // a run has the settings it began with; with others chosen since, it does not make this
  const mine = runsHere() && work.stage && !unsaved(show) && work.looks.sharpening === s.looks.sharpening.now && (show !== 'processed' || work.looks.color === s.looks.color.now);
  if (mine) {
    const d = STAGES.indexOf(STAGE_OF[show]) - STAGES.indexOf(work.stage);
    if (d === 0) return [`${Math.round((work.part || 0) * work.frames)} of ${work.frames}`, 'blue', 'busy'];
    if (d > 0 && (!has || work.stage === 'align' || work.stage === 'blink')) return ['waiting', 'soft', 'wait'];
  }
  if (show === 'aligned') return has ? same : V ? ['not made yet', 'amber', 'old'] : ['not made yet', 'soft', 'wait'];
  if (adjusted(show)) return ['new', 'blue', 'new'];
  if (has) return same;
  return V && made(at, show, V[show]) ? ['old alignment', 'amber', 'old'] : ['preview', 'blue', 'new'];
}
const steps = Object.fromEntries(VIEWS.map((v, k) => {
  const name = el('span', {}, el('b', { textContent: NAMES[v] })), b = el('button', { onclick: () => look4(v) }, name, el('small', { className: 'num' }));
  if (k) $('steps').append(icon('next'));
  $('steps').append(b); return [v, b];
}));
function tools() {
  for (const v of VIEWS) {
    const b = steps[v], [text, color, sign] = status(v), state = text + color;
    b.setAttribute('aria-pressed', v === view);
    if (b.dataset.state === state) continue;
    b.dataset.state = state; b.title = `${TIPS[v]} (${VIEWS.indexOf(v) + 1}): ${text}`;
    b.lastElementChild.textContent = text; b.lastElementChild.className = 'num ' + color;
    b.firstElementChild.lastElementChild.tagName !== 'B' && b.firstElementChild.lastElementChild.remove();
    b.firstElementChild.append(icon(sign, color));
    b.setAttribute('aria-label', `${NAMES[v]}, ${text}`);
  }
  $('contrast').hidden = view !== 'aligned' && view !== 'stack'; $('contrast').setAttribute('aria-pressed', contrast);
  $('compare').hidden = !comparable(at);
  all('#compare button').forEach(b => b.setAttribute('aria-pressed', b.dataset.v === mode()));
  all('#size [data-v]').forEach(b => b.setAttribute('aria-pressed', zoom === +b.dataset.v));
  $('zoom-now').textContent = zoom && zoom !== 1 ? Math.round(zoom * 100) + ' %' : '';
}
function badge() {
  const f = s.frames[at], b = $('badge'), p = source(at);
  let text = '', color = '';
  if (making) [text, color] = ['Making this picture…', 'blue'];
  else if (!f.verdict.keep) [text, color] = [f.verdict.by_user ? 'Left out by you' : `Left out: ${cause(f).toLowerCase()}, ${brief(f.verdict.reason)}`, 'coral'];
  else if (view === 'processed' && p.show === 'live' && draft.color.pixinsight) [text, color] = [painter() === 'alone' ? (s.colored ? 'As recorded: PixInsight has not worked on this frame yet' : 'Gray: PixInsight has not colored this frame yet') : 'Not finished: PixInsight comes after this', 'amber'];
  else if (partly() && p.show === 'live') [text, color] = [shown === 'disc' ? 'Only the disc is shown' : 'Only what is outside the disc is shown', 'blue'];
  else if (p.lost) [text, color] = [`There is no ${NAMES[view].toLowerCase()} picture of this frame yet. This is the stack.`, 'amber'];
  else if (adjusted(view)) {
    if (p.show !== 'live' && p.key !== s.keys.new[view]) text = 'As in the video';
    else if (mode() === 'after') [text, color] = ['Not in the video yet', 'blue'];
  }
  b.hidden = !text || playing; b.className = color;
  if (b.textContent !== text) b.textContent = text;
}

// ---- below the picture ---------------------------------------------------------------------------------------------------------
function label() {
  const f = s.frames[at], sel = selected(), n = sel.length, w = $('say'), t = $('toss');
  $('clock').textContent = time(f.clock);
  let text = `frame ${at + 1} of ${s.frames.length}`, color = 'soft';
  if (n > 1) [text, color] = [`${n} frames selected, ${time(s.frames[sel[0]].clock)} to ${time(s.frames[sel.at(-1)].clock)}`, 'blue'];
  else if (!f.verdict.keep) [text, color] = ['left out', 'coral'];
  else if (isMarked(f)) [text, color] = [`${f.grade}, still in the video: ${why(f)}`, 'amber'];
  if (n === 1 && f.exposures > 1) text += `, ${f.exposures} exposures`;
  if (n === 1 && s.tune_on.includes(at)) text += ', sharp, good to adjust on';
  w.textContent = text; w.className = 'cut ' + color;
  const some = sel.some(i => s.frames[i].verdict.keep);
  t.textContent = (some ? 'Leave out' : 'Take back') + (n > 1 ? ` ${n} frames` : ''); t.classList.toggle('many', n > 1 && some);
  $('unselect').hidden = n < 2;
  const c = $('time'); c.setAttribute('aria-valuemax', s.frames.length); c.setAttribute('aria-valuenow', at + 1); c.setAttribute('aria-valuetext', `${time(f.clock)}, ${text}`);
}
let top95 = 1;
function timeline() {
  const c = $('time'), g = c.getContext('2d'), r = devicePixelRatio, w = c.clientWidth, h = c.clientHeight, n = s.frames.length;
  if (c.width !== Math.round(w * r) || c.height !== Math.round(h * r)) { c.width = Math.round(w * r); c.height = Math.round(h * r); }
  g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, h);
  const d = w / n, line = 52, thin = d > 3 ? d - 1 : d * .8, rows = KIND[view] ? view : s.next.sharpening ? 'calibrated' : 'processed';
  if (from !== null) { const a = selected(); g.fillStyle = '#3d5874'; g.fillRect(a[0] * d, 0, a.length * d, h); }
  g.font = '11px -apple-system, system-ui, sans-serif'; g.textBaseline = 'bottom';
  let hour = '', last = -99;
  const ten = [5, 10, 20, 50, 100, 200, 500, 1000].find(k => k * d > 60) || 5000, numbered = !!s.pictures?.numbered;
  s.frames.forEach((f, i) => {
    const x = i * d, part = numbered ? Math.floor((i + 1) / ten) : f.clock.slice(0, 2);
    if (part !== hour) {
      hour = part;
      if (x - last > 40 && x < w - 34) { g.fillStyle = '#ababab'; g.fillText(numbered ? i + 1 : `${f.clock.slice(0, 2)}:${f.clock.slice(2, 4)}`, x + 1, h); last = x; }
    }
    if (f.verdict.keep) {
      const v = Math.max(3, Math.min(1, f.sharp / top95) * 40);
      g.fillStyle = isMarked(f) ? '#f0c04a' : '#8f8f8f'; g.fillRect(x, line - v, thin, v);
      if (isMarked(f)) { g.beginPath(); g.arc(x + thin / 2, 7, 2.4, 0, 7); g.fill(); }
      if (isNew(i, rows)) { g.fillStyle = '#4f9cf0'; g.fillRect(x - (d < 3 ? .3 : 0), line + .5, Math.max(d, 1.6), 2.5); }
    } else { g.fillStyle = '#f0705a'; g.fillRect(x, line + 4, Math.max(2, thin), 6); }
  });
  g.fillStyle = '#7ab8ff';
  for (const i of s.tune_on) { g.beginPath(); g.arc(i * d + thin / 2, 4, 2.6, 0, 7); g.fill(); }
  for (const t of s.flips) {
    const i = s.frames.findIndex(f => f.clock === t); if (i < 0) continue;
    const x = i * d + 6 > w - 80 ? i * d - 72 : i * d + 6;
    g.fillStyle = '#121212cc'; g.fillRect(x - 2, 1, 70, 13);
    g.fillStyle = '#cfcfcf'; for (let y = 0; y < h; y += 6) g.fillRect(i * d, y, 1, 3);
    g.fillText('meridian flip', x, 14);
  }
  g.fillStyle = '#fff'; g.fillRect(clamp((at + .5) * d - 1, 0, w - 2), 0, 2, h);
  $('legend-new').hidden = !(pending('processed') || pending('calibrated'));
}

// ---- the list of frames --------------------------------------------------------------------------------------------------------
const small = i => s.frames[i].verdict.keep && s.frames[i].processed ? { show: 'processed', key: s.frames[i].processed } : { show: 'stack', key: '-' };
let listed = '', current = null;
function list() {
  const sign = s.date + s.skipped.length + (s.pictures?.by || '') + s.frames.map(f => +f.verdict.keep + +f.verdict.by_user * 2 + (f.aligned || '').slice(0, 2)).join();
  if (sign !== listed) {
    listed = sign; current = null;
    const groups = [], add = (name, frames, keep) => frames.length && groups.push({ name, frames, keep });
    const those = test => s.frames.flatMap((f, i) => test(f) ? [i] : []);
    add('Left out by you', those(f => !f.verdict.keep && f.verdict.by_user), true);
    add('To check, still in the video', those(isMarked), false);
    for (const g of [...Object.values(WHY), 'Other reasons']) add(g, those(f => !f.verdict.keep && !f.verdict.by_user && cause(f) === g), true);
    refill($('list'), ...groups.flatMap(g => [
      el('div', { className: 'group' }, el('h3', {}, g.name + ' ', el('span', { className: 'soft num', textContent: g.frames.length })),
        el('button', { className: 'flat', textContent: g.keep ? 'Take back all' : 'Leave out all', data: { id: 'all ' + g.name }, onclick: () => decide(g.frames, g.keep) })),
      ...g.frames.map(i => {
        const f = s.frames[i];
        return el('div', { className: 'item' },
          el('button', { className: 'row', title: (f.verdict.keep ? f.note : f.verdict.reason) || '', data: { id: 'f' + i, frame: i }, onclick: () => go(i) },
            seen(el('img', { alt: '', decoding: 'async', data: { src: address(i, small(i), 'thumb') } })), el('span', { className: 'num', textContent: time(f.clock) }), el('span', { className: 'why soft cut', textContent: why(f) })),
          el('button', { textContent: g.keep ? 'Take back' : 'Leave out', tabIndex: -1, aria: { label: `${g.keep ? 'Take back' : 'Leave out'} ${time(f.clock)}` }, onclick: () => decide([i], g.keep) }));
      })]), ...(s.skipped.length ? [el('div', { className: 'group' }, el('h3', {}, 'Files not used ', el('span', { className: 'soft num', textContent: s.skipped.length }))),
        ...s.skipped.slice(0, 200).map(([name, reason]) => el('p', { className: 'unused', title: `${name}: ${reason}` }, el('span', { className: 'cut', textContent: name }), el('span', { className: 'soft', textContent: reason })))] : []), !groups.length && el('p', { className: 'soft', textContent: 'Every frame is in the video, and none looked worse than the others.' }));
  }
  const row = $('list').querySelector(`.row[data-frame="${at}"]`);
  if (row !== current) {
    current?.removeAttribute('aria-current'); current = row;
    if (row) {
      row.setAttribute('aria-current', 'true');
      const a = row.getBoundingClientRect(), b = $('list').getBoundingClientRect();
      if (b.height && (a.top < b.top + 40 || a.bottom > b.bottom - 8)) $('list').scrollTop += a.top - b.top - b.height / 3;
    }
  }
  const out = s.frames.filter(f => !f.verdict.keep).length, z = s.size, gain = Math.round(s.realign_gain * 100);
  $('n-out').textContent = `${out} out`;
  $('size-line').firstElementChild.replaceChildren(el('span', { className: 'num', textContent: `Picture ${pixels(z.aligned || z.now)}. ` }),
    smaller() ? `With the frames taken back it gets smaller, ${pixels(z.now)}, for the whole video.` : 'Every kept frame fills it.');
  order();
  const turning = s.field.turned >= 1 || s.field.back;
  $('field').hidden = $('derotate').hidden = !turning; $('derotate').disabled = work.running;
  if (turning) {
    $('field').textContent = `The camera’s view turned by ${s.field.turned}° over the day, as with an alt-azimuth mount. ${s.field.back ? 'Every frame is turned back.' : 'The frames stay as recorded.'}`;
    $('derotate').textContent = s.field.back ? 'Let it turn, as recorded' : 'Turn every frame back';
  }
  const c = s.colors, far = c && Math.max(c.red, c.blue) >= .1;
  $('colors').hidden = $('join').hidden = !far; $('join').disabled = work.running;
  if (far) {
    $('colors').textContent = `The air pulled the colors apart: red lies ${c.red.toFixed(1)} and blue ${c.blue.toFixed(1)} pixels beside green. ${c.joined ? 'They are laid on each other in every frame.' : 'They stay as recorded.'}`;
    $('join').textContent = c.joined ? 'Leave them as recorded' : 'Lay them on each other';
  }
  const m = s.average, sel = $('average').querySelector('select'); $('average').hidden = !m; sel.disabled = work.running;
  if (m) { if (![...sel.options].some(o => +o.value === m.minutes)) sel.append(minuteOption(m.minutes)); sel.value = String(m.minutes); }
  $('realign').hidden = s.next.field || gain < 1 || !z.aligned || work.running; $('realign').textContent = `Align again for ${gain} % more picture`;
  $('realign').title = 'Makes every frame again, ' + about(s.disk.again);
}

/** A small picture is fetched when its row comes into view: hundreds of them at once would keep the large one waiting. */
const looker = new IntersectionObserver(l => { for (const e of l) if (e.isIntersecting) { e.target.src = e.target.dataset.src; looker.unobserve(e.target); } }, { root: $('list'), rootMargin: '300px' });
const seen = img => (looker.observe(img), img);

const BODIES = { sun: 'the Sun', moon: 'the Moon', planet: 'a planet' };
const SORTS = { header: 'time in the headers', clock: 'time in the names', name: 'name', file: 'date of the files' };
/** How the pictures of a folder were put in order, and what else could be taken. */
function order() {
  const p = s.pictures; $('order').hidden = !p; if (!p) return;
  const by = $('order-by'), min = $('order-minutes'), turning = p.whole && s.subject === 'sun';
  if (by.dataset.can !== p.can.join()) { by.dataset.can = p.can.join(); by.replaceChildren(...p.can.map(c => el('option', { value: c, textContent: SORTS[c] }))); }
  by.value = p.by; $('order-of').value = s.subject; by.disabled = min.disabled = $('order-of').disabled = work.running;
  $('order-note').hidden = !p.numbered; $('order-note').textContent = `The pictures do not tell their times, so they are numbered.${turning && !p.minutes ? ' With an alt-azimuth mount, tell how many minutes are between two of them: then the turning of the Sun can be taken back.' : ''}`;
  $('order-time').hidden = !p.numbered || !turning; if (document.activeElement !== min) min.value = p.minutes ?? '';
}
/** How the stacks were made from videos, and with what they could be made again. */
const howName = h => `${Math.round(h.keep * 100)} % of the frames${h.patches ? ', in patches' : ''}`, ways = $('videos').querySelector('select');
function videos() {
  const v = s.videos, box = $('videos'); box.hidden = !v; if (!v) return;
  const [text, label, button] = box.children, state = JSON.stringify(v);
  label.hidden = button.hidden = !v.count; button.disabled = ways.disabled = work.running;
  if (box.dataset.state === state) return;
  box.dataset.state = state; box.title = v.folder;
  text.textContent = v.how ? `Stacked from videos with ${howName(v.how)}.${v.count ? '' : ' The videos are not there now.'}` : `There are also ${count(v.count, 'video')} of this day.`;
  const unlike = h => !v.how || h.keep === v.how.keep ? '' : h.keep < v.how.keep ? ' (crisper, more noise)' : ' (softer, less noise)';
  ways.replaceChildren(...(v.how ? [] : [el('option', { value: 'null', textContent: 'what suits them' })]),
    ...v.ways.filter(h => !same(h, v.how)).map(h => el('option', { value: JSON.stringify(h), textContent: howName(h).replace(' of the frames', '') + unlike(h) })));
}
const restack = attempt(async () => {
  const how = JSON.parse(ways.value), date = s.date;
  await flush(); const d = await call('restack', { date, how });
  if (d.session) return open(d.date);
  cameFrom = date; blank(); await poll(); if (!s) starts();
});
$('videos').querySelector('button').onclick = restack;
const reorder = attempt(async () => {
  const p = s.pictures, v = $('order-minutes').valueAsNumber, by = $('order-by').value, minutes = v > 0 ? v : null, of = $('order-of').value;
  if (by === p.by && minutes === p.minutes && of === s.subject) return order();
  await start('order', { date: s.date, by: by === p.can[0] ? null : by, minutes, ...(of !== s.subject && { subject: of }) });
});
$('order-of').append(...Object.entries(BODIES).map(([value, textContent]) => el('option', { value, textContent })));
$('order-of').onchange = $('order-by').onchange = $('order-minutes').onchange = reorder;
$('order-minutes').onkeydown = e => { if (e.key === 'Enter') e.target.blur(); };

// ---- the panels -----------------------------------------------------------------------------------------------------------------
let syncs = [], editor = null, looked = '';                // what follows the draft in the open panel
const sync = () => syncs.forEach(f => f());
const point = (n, digits) => String(+n.toFixed(digits));
/** A slider with a number next to it. The slider has the usual range, the number takes everything that is possible. */
function knob(label, what, get, put, { min = 0, max = 5, step = .01, least = min, most = max, digits = 2, tip = '' } = {}) {
  const id = what + ' ' + label, range = el('input', { type: 'range', min, max, step, tabIndex: -1, aria: { hidden: true } });
  const number = el('input', { type: 'number', min: least, max: most, step, aria: { label: `${what}, ${label.toLowerCase()}` }, data: { id } });
  const set = v => edit(`${what}, ${label.toLowerCase()}`, d => put(d, v));
  range.oninput = () => set(+(+range.value).toFixed(digits));
  number.oninput = () => { const v = number.valueAsNumber; number.toggleAttribute('data-bad', !(v >= least && v <= most)); if (v >= least && v <= most) set(v); };
  number.onblur = () => { number.removeAttribute('data-bad'); sync(); };
  number.onkeydown = e => { if (e.key === 'Enter') number.select(); };
  { const v = get(state()); if (v != null) number.value = point(v, 4); } // while one types in it, only this fills it when the panel is made again
  syncs.push(() => { const v = get(state()); if (v == null) return; range.value = v; range.style.setProperty('--at', clamp((v - min) / (max - min), 0, 1)); if (document.activeElement !== number) number.value = point(v, 4); });
  return el('label', { className: 'knob', title: tip }, el('span', { textContent: label }), range, number);
}
function tick(label, what, get, put, tip = '') {
  const box = el('input', { type: 'checkbox', data: { id: what + ' ' + label } });
  box.onchange = () => { edit(what, d => put(d, box.checked)); look(); };
  syncs.push(() => { box.checked = get(state()); });
  return el('label', { className: 'tick', title: tip }, box, label);
}
/** A part of the panel, which can be folded. */
function part(title, side, ...kids) {
  const key = 'folded ' + title, shut = !!mem[key];
  const fold = () => { keep(key, shut ? null : true); looked = ''; look(); };
  return el('section', { className: 'part' }, el('div', { className: 'name' }, el('h2', {}, el('button', { className: 'fold', data: { id: key }, aria: { expanded: !shut }, onclick: fold }, icon('down'), title)), !shut && side), ...(shut ? [] : kids));
}
const plus = (text, id, run, title = '') => el('button', { className: 'flat', textContent: text, title, data: { id }, onclick: run });
const cross = (label, run) => el('button', { className: 'flat cross', title: label, aria: { label }, data: { id: label }, onclick: run }, icon('cross'));

/** Runs one at a time, and of those that come meanwhile only the last. */
function latest(f) { let on = false, next = null; return async (...a) => { next = a; if (on) return; on = true; while (next) { const n = next; next = null; try { await f(...n); } catch { /* the next one tells */ } } on = false; }; }
const heights = new Map(), LINE = 158;
async function curveOf(tone, wide) {
  const key = JSON.stringify(tone) + wide;
  if (!heights.has(key)) { heights.set(key, await call('curve', { tone, wide, n: LINE })); drop(heights, 60); }
  return heights.get(key);
}
const svg = (tag, props = {}) => { const e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const k in props) e.setAttribute(k, props[k]); return e; };
const held = {};                                           // which point was chosen last, for each curve
/** The curve of the open panel: its points are dragged, a click on a free place adds one. */
function curves(name, what, get, others) {
  const W = 326, H = 200, P = 9, box = svg('svg', { viewBox: `0 0 ${W} ${H}`, class: 'curve', role: 'group', 'aria-label': what }), kind = tab;
  const wide = () => mem['wide ' + kind] ?? kind === 'sharpening';
  const X = x => P + (wide() ? x ** .4 : x) * (W - 2 * P), Y = y => H - P - y * (H - 2 * P), inX = u => (v => wide() ? v ** 2.5 : v)(clamp((u - P) / (W - 2 * P), 0, 1)), inY = v => clamp((H - P - v) / (H - 2 * P), 0, 1);
  const grid = svg('path', { class: 'grid' }), bars = svg('path', { class: 'bars' }), was = svg('path', { class: 'was' }), rest = others.map(o => svg('path', { class: 'line rest ' + o })), line = svg('path', { class: 'line ' + name }), dots = svg('g');
  box.append(bars, grid, was, ...rest, line, dots);
  const tone = () => get(draft[kind]), shown = () => { const n = tone().points.length; return tone().gamma != null && n > 1 ? [0, n - 1] : [...Array(n).keys()]; };
  const path = h => 'M' + h.map((y, i) => `${(P + i / LINE * (W - 2 * P)).toFixed(1)} ${Y(y).toFixed(1)}`).join('L');
  const lines = latest(async () => {
    const old = s.looks[kind].of_video, w = wide();
    line.setAttribute('d', path(await curveOf(tone(), w)));
    for (const [i, o] of others.entries()) rest[i].setAttribute('d', path(await curveOf(draft[kind][o], w)));
    was.setAttribute('d', old && !same(plain(get(old)), tone()) ? path(await curveOf(get(old), w)) : '');
  });
  const inBox = el('input', { type: 'number', min: 0, max: 1, step: .005, aria: { label: 'Brightness in' }, data: { id: what + ' in' } }), outBox = el('input', { type: 'number', min: 0, max: 1, step: .005, aria: { label: 'Brightness out' }, data: { id: what + ' out' } });
  const gone = el('button', { className: 'flat', textContent: 'Remove point', data: { id: what + ' remove' }, onclick: () => remove(held[name]) });
  const place = (i, x, y) => edit(what, d => {
    const p = get(d).points, near = .0005, a = i ? p[i - 1][0] + near : 0, b = i < p.length - 1 ? p[i + 1][0] - near : 1;
    p[i] = [+clamp(x, Math.min(a, b), Math.max(a, b)).toFixed(4), +clamp(y, 0, 1).toFixed(4)];
  });
  const remove = i => { if (i == null || tone().points.length < 3 || !shown().includes(i)) return; held[name] = null; edit(what, d => get(d).points.splice(i, 1)); };
  const hold = i => { held[name] = i; draw(); };
  inBox.oninput = () => { const v = inBox.valueAsNumber; if (held[name] != null && v >= 0 && v <= 1) place(held[name], v, tone().points[held[name]][1]); };
  outBox.oninput = () => { const v = outBox.valueAsNumber; if (held[name] != null && v >= 0 && v <= 1) place(held[name], tone().points[held[name]][0], v); };
  inBox.onblur = outBox.onblur = () => draw();
  function draw() {
    const p = tone().points, show = shown(), h = name !== 'saturated' && facts.i === at && facts[kind]?.[wide() ? 'wide' : 'even'];
    if (!show.includes(held[name])) held[name] = null;
    bars.setAttribute('d', h ? `M${P} ${H - P}` + h.map((v, i) => `L${(P + (i + .5) / h.length * (W - 2 * P)).toFixed(1)} ${Y(Math.log1p(v * 2000) / Math.log1p(2000) * .96).toFixed(1)}`).join('') + `L${W - P} ${H - P}Z` : '');
    grid.setAttribute('d', [0, .25, .5, .75, 1].map(v => `M${X(v).toFixed(1)} ${P}V${H - P}M${P} ${Y(v)}H${W - P}`).join(''));
    while (dots.childElementCount > show.length) dots.lastChild.remove();
    while (dots.childElementCount < show.length) dots.append(svg('circle', { r: 5, tabindex: 0, role: 'slider', 'aria-valuemin': 0, 'aria-valuemax': 1 }));
    show.forEach((i, k) => {
      const c = dots.children[k]; c.setAttribute('cx', X(p[i][0])); c.setAttribute('cy', Y(p[i][1])); c.classList.toggle('held', i === held[name]);
      c.dataset.point = i; c.dataset.id = `${what} point ${i}`; c.setAttribute('aria-label', `Point ${k + 1} of ${show.length}`); c.setAttribute('aria-valuenow', p[i][1]); c.setAttribute('aria-valuetext', `in ${p[i][0]}, out ${p[i][1]}`);
    });
    const now = held[name] == null ? null : p[held[name]];
    for (const [b, k] of [[inBox, 0], [outBox, 1]]) { b.disabled = !now; if (document.activeElement !== b || !now) b.value = now ? point(now[k], 4) : ''; }
    gone.disabled = !now || p.length < 3;
    lines();
  }
  const where = e => { const r = box.getBoundingClientRect(); return [(e.clientX - r.left) / r.width * W, (e.clientY - r.top) / r.height * H]; };
  const nearest = (u, v) => shown().map(i => [Math.hypot(X(tone().points[i][0]) - u, Y(tone().points[i][1]) - v), i]).sort((a, b) => a[0] - b[0])[0];
  box.onpointerdown = e => {
    if (e.button) return;
    e.preventDefault();
    const [u, v] = where(e), [far, k] = nearest(u, v); let i = k, du = 0, dv = 0;
    if (far <= 11) { du = X(tone().points[i][0]) - u; dv = Y(tone().points[i][1]) - v; hold(i); }
    else if (tone().gamma != null || tone().points.length > 63) return;
    else {
      const x = +inX(u).toFixed(4), all = tone().points; i = all.findIndex(p => p[0] > x); if (i < 0) i = all.length;
      if (all.some(p => Math.abs(p[0] - x) < .0005)) return;
      held[name] = i; edit(what, d => get(d).points.splice(i, 0, [x, +inY(v).toFixed(4)]));
    }
    dots.children[shown().indexOf(i)]?.focus({ preventScroll: true });
    box.setPointerCapture(e.pointerId);
    box.onpointermove = m => { const [a, b] = where(m); place(i, inX(a + du), inY(b + dv)); };
  };
  box.onpointerup = box.onpointercancel = () => (box.onpointermove = null);
  box.ondblclick = e => { const [far, i] = nearest(...where(e)); if (far <= 11) remove(i); };
  dots.addEventListener('focusin', e => { if (+e.target.dataset.point !== held[name]) hold(+e.target.dataset.point); });
  box.onkeydown = e => {
    const i = held[name], step = e.shiftKey ? 10 : 1, move = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (i == null || !move && !['Delete', 'Backspace', 'Escape', 'x'].includes(e.key) || e.metaKey || e.ctrlKey) return;
    e.preventDefault(); e.stopPropagation();
    if (e.key === 'Escape') { document.activeElement.blur(); hold(null); } else if (move) { const p = tone().points[i]; place(i, inX(X(p[0]) + move[0]), inY(Y(p[1]) + move[1])); } else remove(i);
  };
  const join = el('select', { aria: { label: 'Kind of curve' }, data: { id: what + ' join' }, onchange: e => { const v = e.target.value; edit(what, d => { const t = get(d); if (v === 'gamma') t.gamma ??= 1; else { delete t.gamma; t.join = v; } }); look(); } },
    ...[['smooth', 'Smooth'], ['straight', 'Straight lines'], ['akima', 'Smooth, tighter'], ['gamma', 'Gamma']].map(([value, textContent]) => el('option', { value, textContent })));
  const stretch = el('input', { type: 'checkbox', checked: wide(), data: { id: what + ' wide' }, onchange: e => { keep('wide ' + kind, e.target.checked); draw(); } });
  draw();                                                  // the points have to be there when the keyboard's place is given back
  syncs.push(() => { join.value = tone().gamma != null ? 'gamma' : tone().join; draw(); });
  editor = { draw };
  return [box, el('div', { className: 'pointline' }, el('label', {}, 'In', inBox), el('label', {}, 'Out', outBox), gone),
    tone().gamma != null && knob('Gamma', what, d => get(d).gamma, (d, v) => (get(d).gamma = v), { min: .2, max: 4, least: .05, most: 20 }),
    el('div', { className: 'curveline' }, join, el('label', { className: 'tick', title: 'Gives the lower part more room in this drawing. The curve stays the same.' }, stretch, name === 'saturated' ? 'Widen the pale part' : 'Widen the dark part'))];
}
const flat = () => ({ points: [[0, 0], [1, 1]], join: 'smooth' });
const line3 = (x, y) => ({ points: [[0, 0], [x, y], [1, 1]], join: 'akima' });
const TINTS = { 'As recorded': () => [flat(), flat(), flat()], 'H-alpha orange': () => [line3(.27, .49), flat(), line3(.48, .3)], 'Calcium blue': () => [line3(.5, .27), line3(.5, .4), line3(.4, .62)], Yellow: () => [line3(.4, .55), line3(.45, .47), line3(.6, .28)], };
const OUTSIDE = () => ({ sigma: 1.5, iterations: 20, mask: { sigma: 2, amount: 1.6 }, glow: 1, light: 7, faint: 20 });
function outsidePart(d) {
  const what = 'Outside', o = d => d.outside, on = !!d.outside;
  return part('Outside the disc', tick('Adjust it on its own', what, d => !!d.outside, (d, on) => { if (on) d.outside = OUTSIDE(); else { delete d.outside; shown = 'both'; } }, 'The prominences and the sky get their own sharpening and brightness. Everything above then changes only the disc'),
    ...(!on ? [] : [
      el('div', { className: 'paint' }, el('span', { className: 'soft', textContent: 'Show' }), el('div', { className: 'seg', role: 'group', aria: { label: 'Show' } },
        ...[['both', 'Both', 'The whole picture'], ['disc', 'Disc', 'Only the disc, while you adjust. The video always has both'], ['outside', 'Outside', 'Only what is outside the disc, while you adjust. The video always has both']]
          .map(([w, textContent, title]) => el('button', { textContent, title, aria: { pressed: w === shown }, data: { id: 'shown ' + w }, onclick: () => { shown = w; if (playing) play(false); if (view !== 'calibrated') { view = 'calibrated'; tools(); } look(); badge(); show(); } })))),
      knob('Brightness', what, d => o(d)?.light, (d, v) => (o(d).light = v), { min: .1, max: 30, most: 1000, step: .1, digits: 1, tip: 'How many times brighter than the disc it is shown' }),
      knob('Faint parts', what, d => o(d)?.faint, (d, v) => (o(d).faint = v), { max: 200, most: 1000, step: 1, digits: 0, tip: 'How much more the faintest parts are lightened than the bright ones' }),
      knob('Glow off', what, d => o(d)?.glow, (d, v) => (o(d).glow = v), { max: 1, tip: 'How much of the glow around the disc is taken off: 0 nothing, 1 all of it' }),
      knob('Sigma', what, d => o(d)?.sigma, (d, v) => (o(d).sigma = v), { most: 20, tip: 'Deconvolution: how wide the blur is that is taken out, in pixels' }),
      knob('Iterations', what, d => o(d)?.iterations, (d, v) => (o(d).iterations = Math.round(v)), { max: 150, most: 500, step: 1, digits: 0, tip: 'Deconvolution: how far it goes. 0 leaves it out' }),
      knob('Detail size', what, d => o(d)?.mask.sigma, (d, v) => (o(d).mask.sigma = v), { most: 100, tip: 'Unsharp mask: the size of the details, in pixels' }),
      knob('Detail', what, d => o(d)?.mask.amount, (d, v) => (o(d).mask.amount = v), { most: 100, tip: 'Unsharp mask: 1 does nothing, more sharpens, less blurs' }),
    ]));
}
const LAYERS = 6, waves = () => ({ layers: Array.from({ length: LAYERS }, (_, j) => ({ amount: [1, 2, 3, 2, 1, 1][j], noise: j < 2 ? 1 : 0 })), keep_edge: true });
/** The details by size: a slider for how strong, and a number for the noise limit. */
function waveletPart(d) {
  const what = 'Wavelets', on = !!d.wavelets;
  const layer = (_, j) => {
    const size = 2 ** j, name = `${size} px`, row = knob(name, what, d => d.wavelets?.layers[j]?.amount, (d, v) => (d.wavelets.layers[j].amount = v), { max: 15, most: 100, step: .1, digits: 2, tip: `Details about ${size} ${size === 1 ? 'pixel' : 'pixels'} wide: 1 leaves them, more makes them stronger, 0 takes them out` });
    const limit = knob('Noise limit ' + name, what, d => d.wavelets?.layers[j]?.noise, (d, v) => (d.wavelets.layers[j].noise = v), { max: 10, most: 20, step: .5, digits: 2 }).querySelector('input[type=number]');
    limit.title = 'Holds back what is not larger than so many times the noise. 0 lets everything pass';
    row.classList.add('wave'); row.append(limit);
    return row;
  };
  return part('Wavelets', tick('Use them', what, d => !!d.wavelets, (d, on) => { if (on) d.wavelets = waves(); else delete d.wavelets; }, 'Makes details stronger or weaker by their size'),
    ...(!on ? [el('p', { className: 'soft', textContent: 'Sharpen by the size of the details. Good for planets.' })] : [
      el('div', { className: 'knob wave heads' }, el('span', { textContent: 'Detail size' }), el('span', { textContent: 'Strength' }), el('span', { textContent: 'Noise limit' })),
      ...d.wavelets.layers.map(layer),
      tick('Protect the edge', what, d => !!d.wavelets?.keep_edge, (d, v) => (d.wavelets.keep_edge = v), 'No dark ring around the disc, and no bright rim in it'),
    ]));
}
const sharpeningParts = d => [
  part('Noise', null, knob('Reduction', 'Noise', d => d.denoise ?? 0, (d, v) => { if (v > 0) d.denoise = v; else delete d.denoise; }, { max: 3, most: 5, step: .05, tip: 'Averages places that look the same, before anything is sharpened. 0 leaves the noise, 1 is usual' })),
  part('Deconvolution', null,
    knob('Sigma', 'Deconvolution', d => d.sigma, (d, v) => (d.sigma = v), { most: 20, tip: 'How wide the blur is that is taken out, in pixels' }),
    knob('Iterations', 'Deconvolution', d => d.iterations, (d, v) => (d.iterations = Math.round(v)), { max: 150, most: 500, step: 1, digits: 0, tip: 'How far it goes. 0 leaves it out' }),
    tick('Prevent ringing', 'Prevent ringing', d => d.prevent_ringing, (d, v) => (d.prevent_ringing = v), 'Avoids dark rims around parts that are fully white')),
  waveletPart(d),
  part('Unsharp masks', plus('Add', 'add mask', () => { edit('a new mask', d => d.masks.push({ sigma: 1.3, amount: 1 })); look(); }),
    ...d.masks.map((m, i) => { const what = `Mask ${i + 1}`; return el('div', { className: 'sub' },
      el('div', { className: 'name' }, el('h3', { textContent: what }), tick('Other amount in the dark', what, d => !!d.masks[i]?.adaptive, (d, on) => { if (on) d.masks[i].adaptive = { dark: 1, threshold: .1, width: .05 }; else delete d.masks[i].adaptive; }), cross(`Remove mask ${i + 1}`, () => { edit(what + ' removed', d => d.masks.splice(i, 1)); look(); })),
      knob('Sigma', what, d => d.masks[i]?.sigma, (d, v) => (d.masks[i].sigma = v), { most: 100, tip: 'The size of the details, in pixels' }),
      knob('Amount', what, d => d.masks[i]?.amount, (d, v) => (d.masks[i].amount = v), { most: 100, tip: '1 does nothing, more sharpens, less blurs' }),
      ...(m.adaptive ? [knob('In the dark', what, d => d.masks[i]?.adaptive?.dark, (d, v) => (d.masks[i].adaptive.dark = v), { most: 100, tip: 'The amount for parts darker than the limit' }),
        knob('Limit', what, d => d.masks[i]?.adaptive?.threshold, (d, v) => (d.masks[i].adaptive.threshold = v), { max: 1, step: .005, digits: 3, tip: 'The brightness, 0 to 1, where one amount goes over into the other' }),
        knob('Transition', what, d => d.masks[i]?.adaptive?.width, (d, v) => (d.masks[i].adaptive.width = v), { max: .5, most: 1, step: .005, digits: 3, tip: 'How gradual that is' })] : [])); }),
    !d.masks.length && el('p', { className: 'soft', textContent: d.wavelets ? 'None. The deconvolution and the wavelets sharpen.' : 'None. The deconvolution is all that sharpens.' })),
  part('Tone curve', plus('Reset', 'reset tone', () => { held.tone = null; edit('the tone curve', d => (d.tone = flat())); look(); }), ...curves('tone', 'Tone curve', d => d.tone, []),
    (s.hdr && s.subject !== 'sun' || d.dark > 0) && knob('Lift the dark', 'Tone curve', d => d.dark ?? 0, (d, v) => { if (v > 0) d.dark = v; else delete d.dark; }, { max: 1000, most: 100000, step: 1, digits: 0, tip: 'Before the curve: brings up what only the long exposures show. 0 leaves it dark' })),
  s.subject === 'sun' && outsidePart(d),
  part('Brightness before sharpening', null,
    tick('Stretch every frame to the same range', 'Stretch', d => !!d.normalize, (d, on) => { if (on) d.normalize = { min: 0, max: 1 }; else delete d.normalize; }, 'The darkest pixel of a frame gets the first value, the brightest the second'),
    ...(d.normalize ? [knob('Darkest', 'Stretch', d => d.normalize?.min, (d, v) => (d.normalize.min = v), { min: -.5, max: .5, least: -10, most: 10 }), knob('Brightest', 'Stretch', d => d.normalize?.max, (d, v) => (d.normalize.max = v), { min: .5, max: 2, least: -10, most: 10 })] : [])),
];
let channel = 'all';
const CHANNELS = { all: 'All', red: 'Red', green: 'Green', blue: 'Blue', saturated: 'Sat' };
const TITLES = { all: 'The three colors alike', saturated: 'Saturation: how strong a color becomes for how strong it is' };
const colorParts = d => [painters(), ...(painter() ? [processPart()] : []), ...(painter() === 'alone' ? [] : ownColor(d))];
const ownColor = d => [
  s.colored && part('White balance', el('div', { className: 'side' },
      s.balance && plus('Auto', 'auto white balance', () => edit('the white balance', d => (d.balance = [...s.balance])), s.subject === 'planet' ? 'Gives the planet its real color, if its name is in the names of the files or folders. Otherwise it takes out the green cast of the camera' : 'Takes out the green cast of the camera, measured in all frames'),
      plus('As recorded', 'no white balance', () => edit('the white balance', d => (d.balance = [1, 1, 1])))),
    ...['Red', 'Green', 'Blue'].map((c, i) => knob(c, 'White balance', d => d.balance?.[i] ?? 1, (d, v) => (d.balance = Object.assign([...(d.balance ?? [1, 1, 1])], { [i]: v })), { min: .3, max: 2.5, least: .05, most: 20, tip: `What the ${c.toLowerCase()} of every frame is multiplied by` })),
    knob('Saturation', 'White balance', d => d.saturation ?? 1, (d, v) => (d.saturation = v), { max: 3, most: 5, tip: '1 keeps the colors as strong as they are, 0 makes the picture gray' }),
    (s.sky || d.sky) && tick('Black sky', 'White balance', d => !!d.sky, (d, on) => { if (on) d.sky = [...s.sky]; else delete d.sky; }, 'Takes the light of the sky off, as it is in red, green and blue')),
  part('Color curves', el('select', { aria: { label: 'Start from a color' }, data: { id: 'tint' }, onchange: e => { const [red, green, blue] = TINTS[e.target.value](); edit('the color curves', d => Object.assign(d, { all: flat(), red, green, blue })); look(); } },
      el('option', { textContent: 'Start from…', value: '', selected: true, disabled: true }), ...Object.keys(TINTS).map(t => el('option', { textContent: t, value: t }))),
    el('div', { className: 'curvetabs' }, el('div', { className: 'seg', role: 'group', aria: { label: 'Curve' } }, ...Object.entries(CHANNELS).map(([c, t]) => el('button', { className: c, textContent: t, title: TITLES[c] ?? '', aria: { pressed: c === channel }, data: { id: 'channel ' + c }, onclick: () => { channel = c; look(); } }))),
      plus('Reset', 'reset ' + channel, () => { held[channel] = null; edit('the color curves', d => (d[channel] = flat())); look(); })),
    ...curves(channel, `${channel === 'saturated' ? 'Saturation' : CHANNELS[channel]} curve`, d => d[channel], channel === 'saturated' ? [] : ['red', 'green', 'blue'].filter(c => c !== channel))),
  part('Local contrast', plus('Add', 'add contrast', () => { edit('a new local contrast', d => d.contrast.push({ radius: 60, limit: 1.5, amount: .2 })); look(); }),
    ...d.contrast.map((c, i) => { const what = `Contrast ${i + 1}`; return el('div', { className: 'sub' },
      el('div', { className: 'name' }, el('h3', { textContent: what }), cross(`Remove contrast ${i + 1}`, () => { edit(what + ' removed', d => d.contrast.splice(i, 1)); look(); })),
      knob('Radius', what, d => d.contrast[i]?.radius, (d, v) => (d.contrast[i].radius = v), { min: 8, max: 300, least: 1, most: 500, step: 1, digits: 0, tip: 'The size of the surroundings each pixel is compared with, in pixels' }),
      knob('Amount', what, d => d.contrast[i]?.amount, (d, v) => (d.contrast[i].amount = v), { max: 1, tip: 'How much of it is mixed in' }),
      knob('Limit', what, d => d.contrast[i]?.limit, (d, v) => (d.contrast[i].limit = v), { min: 1, max: 10, most: 64, step: .1, digits: 1, tip: 'How strong the contrast may get in even areas. Less keeps noise down' })); }),
    !d.contrast.length && el('p', { className: 'soft', textContent: 'None. Add one to bring out faint structure.' })),
];
// ---- color with PixInsight ---------------------------------------------------------------------------------------------------------
let wish = '', howTo = null;                               // what was chosen before there is a process icon; whether the steps are open
/** What colors the picture: SunLapse (''), a process icon of PixInsight ('alone'), or one after the other ('after'). */
const painter = () => { const p = draft.color.pixinsight; return p ? p.alone ? 'alone' : 'after' : wish; };
function paintWith(w) {
  const p = draft.color.pixinsight, last = p || mem.process?.date === s.date && mem.process.process;
  if (p) keep('process', { date: s.date, process: plain(p) }); // to come back to it
  wish = last ? '' : w; if (view !== 'processed') view = 'processed';
  if (last && (p || w)) edit(w ? 'coloring with PixInsight' : 'coloring without PixInsight', d => { if (w) d.pixinsight = { ...last, alone: w === 'alone' }; else delete d.pixinsight; });
  look();
}
const chooseIcons = attempt(async () => {
  const file = await pickPath('icons', 'Choose the file with your process icons'); if (!file) return;
  if (playing) play(false);
  await flush(); const old = plain(draft.color), alone = painter() !== 'after';
  await change('process', { file, alone }); wish = ''; howTo = null; view = 'processed'; compare = 'after';
  undo.push({ text: 'the process icon', run: () => change('adjust', { color: old }) }); refresh();
});
const tryOne = attempt(async () => { view = 'processed'; compare = 'after'; await start('try', { date: s.date, frame: s.frames[at].name }); });
const openThere = attempt(async () => { await flush(); await shell('open_in_pixinsight', { date: s.date, frame: s.frames[at].name, alone: painter() !== 'after' }); });
const painters = () => el('div', { className: 'paint' }, el('span', { className: 'soft', textContent: 'Color with' }), el('div', { className: 'seg', role: 'group', aria: { label: 'Color with' } },
  ...[['', 'SunLapse', 'The curves and the local contrast here'], ['alone', 'PixInsight', 'A process icon of yours makes the color'], ['after', 'Both', 'First the curves here, then a process icon of yours']]
    .map(([w, textContent, title]) => el('button', { textContent, title, aria: { pressed: w === painter() }, data: { id: 'paint ' + w }, onclick: () => w !== painter() && paintWith(w) }))));
function processPart() {
  const w = painter(), p = draft.color.pixinsight, icons = s.looks.color.process?.icons || [], b = t => el('b', { textContent: t });
  const one = el('button', { textContent: 'Try on this frame', data: { id: 'try' }, onclick: tryOne });
  syncs.push(() => {
    const has = !unsaved('processed') && made(at, 'processed', s.keys.new.processed), on = work.running && work.trying;
    one.disabled = !p || !s.pixinsight || work.running || has; one.textContent = on ? 'Trying…' : 'Try on this frame';
    one.title = !p ? 'Choose a process icon first' : has ? 'This frame has it already' : work.running && !on ? 'Wait until the work that is going on is done' : 'Runs the icon on this frame alone. PixInsight takes a while to start';
  });
  return part('Process icon', el('button', { className: 'flat', textContent: p ? 'Change…' : 'Choose…', title: 'A file with process icons (.xpsm)', data: { id: 'icons' }, onclick: chooseIcons }),
    !s.pixinsight && el('p', { className: 'amber' }, 'PixInsight was not found. ', el('button', { className: 'link', textContent: 'Choose it in the settings', data: { id: 'where' }, onclick: settings })),
    p && el('div', { className: 'icon' }, el('span', { className: 'cut', textContent: p.from, title: p.from }), icons.length > 1
      ? el('select', { aria: { label: 'Process icon' }, data: { id: 'process' }, onchange: e => { edit('the process icon', d => (d.pixinsight.icon = e.target.value)); look(); } }, ...icons.map(i => el('option', { textContent: i, value: i, selected: i === p.icon })))
      : el('span', { className: 'soft cut', textContent: p.icon })),
    el('p', { className: 'soft', textContent: w === 'after' ? 'It gets every frame with the color made below.' : s.colored ? 'It gets every frame sharpened, in the color it was recorded with.' : 'It gets every frame sharpened and gray, and makes the color.' }),
    el('div', { className: 'two' }, el('button', { textContent: 'Open in PixInsight', title: 'Opens this frame there, as the icon will get it', disabled: !s.pixinsight, data: { id: 'open there' }, onclick: openThere }), one),
    el('details', { className: 'how', open: howTo ?? !p, ontoggle: e => (howTo = e.target.open === !p ? null : e.target.open) }, el('summary', { data: { id: 'how' } }, icon('down'), 'How to make a process icon'),
      el('ol', {}, el('li', {}, b('Open in PixInsight'), ' takes this frame there.'),
        el('li', {}, 'Process it as you like. Work on the picture itself, not on a preview, and without masks: every frame comes alone.'),
        el('li', {}, 'Right-click the picture and choose ', b('Load History Explorer'), '. Drag the small triangle at the lower left of that window onto the workspace. This makes one icon with all your steps.'),
        el('li', {}, 'In the menu, ', b('Process, Process Icons, Save Process Icons'), '.'),
        el('li', {}, b(p ? 'Change' : 'Choose'), ' that file here, and try it on a frame.'))));
}
/** The versions of these settings, what they came from, and where they are used. */
function versions(k) {
  const v = s.looks[k], list = [...(k === 'color' && (v.now === 0 || v.video === 0) ? [{ number: 0 }] : []), ...v.versions], one = list.find(x => x.number === v.now);
  const few = list.length > 4 ? [...new Set([...list.filter(x => x.number === v.video || x.number === v.now), ...list.slice(-3)])].slice(-4).sort((a, b) => a.number - b.number) : list;
  const pick = n => newLook('use', { [k]: n }, `${WORDS[k].toLowerCase()} ${n}`), rest = list.filter(x => !few.includes(x));
  const full = x => x.number ? `${x.number}, ${x.from ? `from ${x.from}` : 'made here'}, ${when(x.loaded, true)}${x.icon ? `, icon ${x.icon}` : ''}` : 'The orange of version 0.1';
  const video = s.video && v.video === v.now, about = !one ? '' : !one.number ? 'the orange of version 0.1' : one.from ? `from ${one.from}` : s.video ? '' : 'saved as you change them';
  return el('div', { className: 'versions' },
    list.length > 1 && el('div', {}, el('div', { className: 'seg', role: 'group', aria: { label: `${WORDS[k]}, version` } }, ...few.map(x => el('button', { aria: { pressed: x.number === v.now }, title: full(x), data: { id: 'version ' + x.number }, onclick: () => pick(x.number) }, `${x.number || '0.1'} `, el('small', { textContent: s.video && x.number === v.video ? 'video' : x.loaded ? when(x.loaded) : '' })))),
      rest.length > 0 && el('select', { aria: { label: 'Older versions' }, data: { id: 'older' }, onchange: e => pick(+e.target.value) }, el('option', { textContent: 'Older', value: '', selected: true, disabled: true }), ...rest.reverse().map(x => el('option', { value: x.number, textContent: full(x) })))),
    el('div', {}, el('p', { className: 'cut', title: one ? full(one) : '' }, s.video && el('span', { className: video ? '' : 'blue', textContent: video ? 'In the video' : 'Not in the video yet' }), about && el('span', { className: 'soft', textContent: s.video ? `, ${about}` : big(about) })),
      one?.number > 0 && el('button', { className: 'flat', textContent: 'Show file', title: `Show it in ${FILES}`, data: { id: 'show' }, onclick: attempt(async () => { await flush(); await shell('reveal', { date: s.date, what: k }); }) }),
      el('button', { className: 'flat', textContent: 'Import…', title: k === 'color' ? 'Settings saved by SunLapse' : 'Settings saved by SunLapse, or by ImPPG (.xml)', data: { id: 'import' }, onclick: choose })),
    v.icons.length > 1 && el('label', { className: 'icon' }, el('span', { className: 'soft', textContent: 'Process icon' }), el('select', { data: { id: 'icon' }, onchange: e => newLook('icon', { icon: e.target.value }, 'the process icon') }, ...v.icons.map(i => el('option', { textContent: i, value: i, selected: i === v.icon })))),
    v.error && el('p', { className: 'amber', textContent: `These settings could not be read, so the usual ones are shown. ${big(v.error)}.` }),
    v.left_out?.length > 0 && el('p', { className: 'amber', textContent: `Not taken over: ${v.left_out.join(', ')}.` }));
}
function look() {
  for (const k of ['sharpening', 'color']) $('note-' + k).textContent = s.next[k] ? 'new' : '';
  if (tab === 'frames') { $('export-end').hidden = true; return; }
  if (exporting()) return exportPanel();
  const n = s.looks, d = draft[tab];
  $('export-end').hidden = true; $('revert-line').hidden = !(s.next.sharpening || s.next.color) || n.sharpening.video == null || n.color.video == null;
  all('#best button').forEach(b => b.setAttribute('aria-current', +b.dataset.frame === at));
  // the panel is built again only when its parts are others; a value moves in the slider that is there
  const sign = JSON.stringify([s.date, tab, n[tab], s.video?.at, channel, s.tune_on, d.masks?.map(m => !!m.adaptive), !!d.normalize, !!d.outside, d.wavelets?.layers.length, shown, d.dark > 0, d.contrast?.length, (d.tone || d[channel]).gamma != null, new Date().toDateString(), painter(), draft.color.pixinsight, s.pixinsight].map((x, i) => i === 2 ? { ...x, settings: 0, of_video: 0 } : x));
  if (sign !== looked && !pressed) {
    looked = sign; syncs = []; editor = null;
    refill($('best'), el('span', { className: 'soft', textContent: 'Sharp frames' }), ...s.tune_on.map(i => el('button', { className: 'num', textContent: time(s.frames[i].clock), title: 'Shows this frame, one of the sharpest of the day (S)', data: { id: 'best' + i, frame: i }, aria: { current: i === at }, onclick: () => go(i) })));
    refill($('knobs'), versions(tab), ...(tab === 'sharpening' ? sharpeningParts(d) : colorParts(d)));
  }
  sync();
}
/** Frames per second. In the Export tab the day plays as fast as the copy will. */
const speed = () => exporting() ? out.fps ?? s?.fps ?? 24 : fps;
function speeds() {
  all('#speeds button').forEach(b => { b.setAttribute('aria-pressed', +b.textContent === speed()); b.title = `${b.textContent} frames per second` + (exporting() ? ', here and in the copy' : ' while you look. The speed of a video is chosen in Export.'); });
}
function setTab(t) {
  if (exporting() !== (t === 'export')) drawn = null;     // the picture is placed in another way
  tab = t; keep('tab', t); looked = '';
  for (const x of TABS) { $('tab-' + x).setAttribute('aria-selected', x === t); $('tab-' + x).tabIndex = x === t ? 0 : -1; }
  $('frames').hidden = t !== 'frames'; $('adjust').hidden = t === 'frames'; $('adjust').setAttribute('aria-labelledby', 'tab-' + t); document.body.classList.toggle('exporting', t === 'export'); $('knobs').scrollTop = 0; speeds();
  if (!s) return;
  current = null;
  // each panel with the picture that it changes
  const v = view; if (t === 'sharpening') view = 'calibrated'; else if (t === 'export') view = exportView(); else if (t !== 'frames') view = 'processed';
  if (playing && (v !== view || t === 'export')) play(false); else refresh();
}
const TABS = ['frames', 'sharpening', 'color', 'export'];

// ---- the menus ------------------------------------------------------------------------------------------------------------------
let opened = null;
function menu(b, box, fillIn) {
  b.onclick = attempt(async () => {
    if (opened) { const same = opened[1] === box; shut(); if (same) return; }
    opened = [b, box]; b.setAttribute('aria-expanded', 'true');
    if (fillIn) await fillIn();
    if (opened?.[1] !== box) return;
    box.hidden = false; box.querySelector('button:not(:disabled)')?.focus({ preventScroll: true });
  });
}
function shut(focus) { if (!opened) return; const [b, box] = opened; opened = null; box.hidden = true; b.setAttribute('aria-expanded', 'false'); asking = false; if (focus) b.focus(); }
addEventListener('pointerdown', e => { if (opened && !opened[1].contains(e.target) && !opened[0].contains(e.target)) shut(); });
let asking = false;
async function dayRows(pick) {
  const days = await call('days'), here = s?.date;
  return days.map(d => el('button', { className: 'row dayrow', aria: { current: d.date === here }, disabled: !d.session && work.running, title: !d.session && work.running ? 'One video at a time: wait, or stop the present one' : d.folder || '', onclick: () => pick(d) },
    el('span', { className: 'cut', textContent: called(d.date, d.date.slice(0, 4) !== new Date().getFullYear() + '') }), el('span', { className: 'soft num', textContent: count(d.stacks, 'stack') }),
    el('span', { className: d.session ? 'soft num' : 'blue', textContent: d.video ? 'video ' + when(d.video) : d.session ? 'no video yet' : 'new' })));
}
const pickDay = attempt(async d => { shut(); await flush(); if (d.session) await open(d.date); else { blank(); await start('prepare', { date: d.date }); } });
/** A day of pictures that SkyCtl did not make. */
const openFolder = attempt(async () => {
  shut(); const folder = await pickPath('folder', WIN ? 'Choose a folder with stacks' : 'Choose a folder with stacks or videos'); if (!folder) return;
  await flush(); const d = await call('folder', { folder });
  if (d.session) return open(d.date);
  blank(); await poll(); if (!s) starts();
});
$('open-folder').onclick = $('start-folder').onclick = openFolder;
const OPENS = 'FITS, TIFF or PNG, from any stacking program' + (WIN ? '' : '; or videos (SER), which are stacked first');
$('start-folder').title = OPENS; if (!WIN) $('start-folder').textContent = $('open-folder').firstElementChild.textContent = 'Open a folder of stacks or videos…';
menu($('day'), $('day-menu'), async () => {
  $('open-folder').disabled = work.running; $('open-folder').title = work.running ? 'One video at a time: wait, or stop the present one' : OPENS;
  const rows = await dayRows(pickDay);
  $('days').replaceChildren(...(rows.length ? rows : [el('p', { className: 'soft', style: 'padding:4px 10px 8px', textContent: 'No connected drive has days of SkyCtl.' })]));
  disk();
});
function disk() {
  $('disk').hidden = !s; if (!s) return;
  const all = s.disk.stages.reduce((a, d) => a + d.bytes, 0), can = s.disk.stages.filter(d => d.stage !== 'finish').reduce((a, d) => a + d.bytes, 0), rest = all - can + s.disk.videos;
  const text = `This day uses ${gb(all + s.disk.videos)}. The videos and finished pictures are ${gb(rest)} of it.`;
  const free = attempt(async () => { asking = false; await change('drop', { stages: ['blink', 'align', 'calibrate'] }); edition++; disk(); });
  refill($('disk'), el('div', {}, el('p', { textContent: text }), can > 0 && !asking && el('button', { textContent: `Free ${gb(can)}…`, disabled: work.running, title: work.running ? 'The video that is being made needs these files' : '', onclick: () => { asking = true; disk(); } })),
    can > 0 && el('p', { className: 'soft', textContent: `Without these files a frame takes longer to adjust, and needs its stack. They can be made again from the stacks, which takes ${about(s.disk.again)}. Space is free once the ${BIN} is emptied.` }),
    can > 0 && asking && el('div', {}, el('button', { className: 'pri', textContent: `Move ${gb(can)} to the ${BIN}`, onclick: free }), el('button', { textContent: 'Keep them', onclick: () => { asking = false; disk(); } })));
}
menu($('video'), $('video-menu'), () => {
  const v = s.video, box = $('video-menu'), fresh = !s.next.stale, p = box.querySelector('p');
  p.textContent = v ? `Made ${when(v.at, true)}` + (fresh ? ', up to date.' : '. Your latest changes are not in it.') : 'There is no video yet.'; p.className = v && !fresh ? 'amber' : 'soft';
  const [full, show, copy] = box.querySelectorAll('button');
  full.disabled = show.disabled = copy.disabled = !v;
  full.lastElementChild.textContent = v ? mb(v.size) : '';
  full.firstElementChild.textContent = 'Play' + (s.size.aligned ? `, ${pixels(s.size.aligned)}` : '');
});
all('#video-menu button').forEach(b => (b.onclick = attempt(async () => {
  shut(true); if (b.dataset.do === 'export') setTab('export'); else await (b.dataset.do === 'show' ? shell('reveal', { date: s.date, what: 'video' }) : shell('open_video', { date: s.date, exported: false }));
})));
menu($('help'), $('help-menu'));

// ---- the settings ------------------------------------------------------------------------------------------------------------------
let set = null, before = '';
const size = b => b >= 1e12 ? (b / 1e12).toFixed(1) + ' TB' : Math.round(b / 1e9) + ' GB';
const pickPath = (what, title) => tauri ? shell('choose_path', { what, title }) : prompt(title);
async function put(key, value) {
  $('set-error').hidden = true;
  try { set = await call('set', { key, value }); } catch (e) { $('set-error').hidden = false; $('set-error').textContent = big(String(e.message || e)) + '.'; }
  settingRows();
}
function settingRows() {
  const { stacks, sessions, ffmpeg, pixinsight } = set, setup = sessions.state === 'unset';
  const ask = (key, what, title) => el('button', { textContent: 'Choose…', aria: { label: title }, data: { id: 'set ' + key }, onclick: async () => { const p = await pickPath(what, title); if (p) await put(key, p); } });
  const clear = (key, text) => el('button', { textContent: text, data: { id: 'clear ' + key }, onclick: () => put(key, null) });
  const help = () => el('button', { textContent: 'How to get it', data: { id: 'help' }, onclick: attempt(() => openPage('install')) });
  const path = (p, more) => el('p', { className: 'path' }, p, more && el('span', { className: 'soft num', textContent: ' ' + more }));
  const row = (good, title, use, lines, ...buttons) => el('div', { className: 'set' }, icon(good ? 'check' : 'old', good ? 'soft' : 'amber'),
    el('div', {}, el('h2', {}, title, el('span', { className: 'soft', textContent: use })), ...lines), el('div', { className: 'do' }, ...buttons.filter(Boolean)));
  const say = (text, color = 'soft') => el('p', { className: color, textContent: text });
  const there = stacks.found.filter(f => f.there), out = p => el('button', { className: 'link', textContent: 'Remove', aria: { label: `Do not look in ${p}` }, data: { id: 'out ' + p }, onclick: () => put('archives', p) });
  const program = (key, v, name, title, use, bad) => row(v.state === 'ok', title, use, [v.path && path(v.path), ...bad], ask(key, 'program', `Choose ${name}`), v.chosen && clear(key, 'Find it again'), v.state !== 'ok' && help());
  refill($('set-rows'),
    row(there.length || !stacks.chosen, 'Stacks', ', recorded by SkyCtl', [...there.map(f => el('div', { className: 'found' }, path(f.path, f.days ? `${count(f.days, 'day')}, the last ${day(f.last)}` : 'no days'), f.added && out(f.path))),
      ...stacks.found.filter(f => f.added && !f.there).map(f => el('div', { className: 'found' }, path(f.path, 'not there now'), out(f.path))),
      stacks.chosen ? !there.length && say(`${stacks.chosen} is not there now. Connect its drive, or choose another folder.`, 'amber')
        : there.length ? say('Every connected drive with a folder “skyctl” or “rustflare” is looked at. A day on two of them is taken from the one with more stacks.')
          : say('No connected drive has them. Connect the one SkyCtl records on, or choose the folder with “stacks” in it. Stacks of other programs need no setting: open their folder from the list of days.')].filter(Boolean),
      ask('source', 'folder', 'Choose SkyCtl’s data folder'), el('button', { textContent: 'Add a folder…', title: 'For days that you copied from SkyCtl’s drive to another place. Days that you made from them find their stacks there', data: { id: 'add' }, onclick: async () => { const p = await pickPath('folder', 'Add a copy of SkyCtl’s data folder'); if (p) await put('archives', p); } }), stacks.chosen && clear('source', 'Look at all drives')),
    row(sessions.state === 'ok', 'Videos and working files', '', [sessions.path && path(sessions.path, sessions.free != null ? `${size(sessions.free)} free` : ''),
      { ok: say('One folder for each day. A day of 400 stacks takes about 10 GB, most of which can be freed afterwards.'), unset: say('Choose a folder. A day of 400 stacks takes about 10 GB, so an external drive is best.', 'amber'),
        offline: say('Its drive is not connected.', 'amber'), internal: say('This is on the computer’s own disk, which a few days would fill (10 GB each). Choose an external drive, or allow it.', 'amber') }[sessions.state]].filter(Boolean),
      ask('sessions', 'folder', 'Choose where the videos and working files go'), sessions.state === 'internal' && el('button', { textContent: 'Use it anyway', data: { id: 'internal' }, onclick: () => put('allow_internal_disk', true) })),
    ffmpeg.own ? row(true, 'ffmpeg', ', makes the video file', [say('Comes with SunLapse.')])
      : program('ffmpeg', ffmpeg, 'ffmpeg', 'ffmpeg', ', makes the video file', ffmpeg.state === 'ok' ? [] : [say('It was not found, and no video can be made without it.', 'amber')]),
    row(pixinsight.state === 'ok' || !pixinsight.chosen, 'PixInsight', ', only if you want its color', [pixinsight.path && path(pixinsight.path),
      pixinsight.state !== 'ok' && say(pixinsight.chosen ? `${pixinsight.chosen} is not there now.` : 'Not found, and not needed: SunLapse colors by itself.', pixinsight.chosen ? 'amber' : 'soft'),
      say('In Color, a process icon of yours can run on every frame.')].filter(Boolean), ask('pixinsight', 'program', 'Choose PixInsight'), pixinsight.chosen && clear('pixinsight', 'Find it again')),
    row(true, 'New versions', '', [updates(), say('GitHub is asked when SunLapse starts, and once a day. Nothing is installed before you say so.')]));
  $('set-title').textContent = setup ? 'Set up SunLapse' : 'Settings';
  $('set-text').textContent = setup ? 'It needs a folder for the videos and the files they are made of.' : ''; $('set-text').hidden = !setup;
  $('set-end').firstElementChild.textContent = `Kept in ${set.file}`; $('set-end').firstElementChild.title = set.file;
}
function updates() {
  const tests = el('input', { type: 'checkbox', checked: !!mem.tests, disabled: mem.updates === false, data: { id: 'set tests' }, onchange: () => { keep('tests', tests.checked || null); lookForUpdate(); } });
  const box = el('input', { type: 'checkbox', checked: mem.updates !== false, data: { id: 'set updates' }, onchange: () => { keep('updates', box.checked ? null : false); tests.disabled = !box.checked; if (box.checked) itself(); else $('update').hidden = true; } });
  return el('div', { className: 'ticks' }, el('label', { className: 'tick' }, box, 'Look for new versions'), el('label', { className: 'tick', title: 'They have what comes next, earlier and less tried' }, tests, 'Also test versions'));
}
const settings = attempt(async () => {
  if ($('settings').open) return;
  shut(); if (playing) play(false);
  set = await call('settings'); before = JSON.stringify(set); $('set-error').hidden = true;
  settingRows(); $('settings').showModal();
});
$('settings').addEventListener('close', attempt(async () => {
  const old = JSON.parse(before);
  if (JSON.stringify(set) === before) return;
  if (old.sessions.path !== set.sessions.path || old.sessions.state !== set.sessions.state) await begin(); else if (s) await reload(); else await starts();
}));
$('set-end').lastElementChild.onclick = () => $('settings').close();
$('gear').onclick = $('start-settings').onclick = settings; $('gear').title = `Settings (${CMD}+,)`;
$('video-menu').querySelector('[data-do=show]').textContent = MAC ? 'Show in Finder' : `Show in ${FILES}`;
$('key-undo').textContent = CMD + '+Z'; $('key-settings').textContent = CMD + '+,'; $('key-wheel').textContent = CMD;

// ---- the whole window ----------------------------------------------------------------------------------------------------------
function refresh() {
  head(); if (!s) return;
  $('undo').disabled = !undo.length; $('undo').title = undo.length ? `Undo: ${undo.at(-1).text} (${CMD}+Z)` : 'Nothing to undo';
  tools(); badge(); label(); timeline(); if (!playing) { list(); look(); show(); remember(); }
}
function remember() {                                      // where the user is, for the next time
  const frame = s.frames[at]?.name; if (mem.day === s.date && mem.view === view && mem.frames?.[s.date] === frame) return;
  const { [s.date]: _, ...rest } = mem.frames || {};
  keep('frames', Object.fromEntries([...Object.entries(rest).slice(-40), [s.date, frame]])); keep('day', s.date); keep('view', view);
}
function take(v) {                                         // a new state of the same session, or another session
  const here = s?.date === v.date ? s.frames[at]?.name : null, moved = here && v.frames[at]?.name !== here ? v.frames.findIndex(f => f.name === here) : -1;
  if (moved >= 0) { at = moved; from = null; }             // in another order, it is still the same frame
  s = v; if (!Object.keys(base).length) draft = plain({ sharpening: v.looks.sharpening.settings, color: v.looks.color.settings });
  also = new Map(Object.entries(v.also).map(([k, l]) => [k, new Set(l)]));
  at = Math.min(at, s.frames.length - 1);
  if (from !== null) from = Math.min(from, s.frames.length - 1);
  const h = s.frames.map(f => f.sharp).sort((a, b) => a - b); top95 = h[Math.floor(h.length * .95)] || 1;
  refresh();
}
function blank() { if (playing) play(false); s = null; undo = []; head(); starts(); }
async function starts() {                                  // the window before a day is chosen, or while its stacks are read
  const text = $('start-text'), title = $('start').querySelector('h1');
  if (work.running) { title.textContent = `${work.doing ? 'Stacking the videos of' : 'Reading'} ${called(work.date)}`; text.textContent = work.doing === 'Trying settings' ? 'A few of the videos are stacked in twelve ways, to find out how many of their frames to keep. This can take some minutes.' : work.doing ? 'Every video becomes one picture. The videos stay as they are. If you stop, the pictures made so far are kept.' : 'Every stack is measured. Then the day opens here on a sharp frame, for you to adjust the sharpening and the color before anything is made.'; $('start-days').replaceChildren(); $('start-settings').hidden = $('start-folder').hidden = true; return; }
  title.textContent = 'Make a timelapse of a day'; text.textContent = 'The days that SkyCtl recorded, on the drives that are connected now, and the folders you opened before.';
  const rows = await dayRows(pickDay).catch(e => { fail(e); return []; });
  if (s || work.running) return;
  const c = await call('settings').catch(() => null);
  if (s || work.running) return;
  $('start-settings').hidden = !c || c.ready && rows.length > 0; $('start-folder').hidden = !c?.ready;
  if (c?.sessions.state === 'unset') text.textContent = 'First choose where the videos and their files go.';
  else if (c && !c.ready) text.textContent = 'Something is missing before a video can be made. The settings show what.';
  else if (!rows.length) text.textContent = 'Open the folder with the stacks of a day, from any stacking program. The days that SkyCtl recorded are listed here when their drive is connected.';
  $('start-days').replaceChildren(...rows);
}
async function open(date) {
  if (playing) play(false);
  await flush();
  const v = await call('session', { date });
  undo = []; base = {}; from = null; asking = false; wish = ''; howTo = null; edition++; broken.clear(); facts = { i: -1 }; compare = 'after'; drawn = null; looked = listed = ''; turn++; toast();
  for (const c of Object.values(caches)) c.blobs.clear();
  const fresh = !v.video && !v.frames.some(f => f.processed), last = v.frames.findIndex(f => f.name === mem.frames?.[date]);
  view = !fresh && VIEWS.includes(mem.view) ? mem.view : 'processed';
  at = last >= 0 ? last : fresh ? v.tune_on[0] ?? 0 : Math.max(0, v.frames.findIndex(f => f.verdict.keep));
  take(v);
  if (fresh && last < 0) setTab('sharpening');             // nothing is made yet: it begins with the adjustments
  else if (exporting() || KIND[view] !== tab && adjusting()) setTab(tab);
  fill(); if (!mem.toured) tour(0);
}

// ---- running --------------------------------------------------------------------------------------------------------------------
let cameFrom = null;                                       // the day to go back to if its videos are not stacked again
let stopping = false, stoppedAt = -1, timer = 0, refreshed = 0;
async function start(name, args) { if (playing) play(false); await flush(); await call(name, args); await poll(); if (!s) starts(); }
const run = attempt((date, from) => start('run', { date, from }));
async function poll() {
  clearTimeout(timer);
  let w; try { w = await call('work'); } catch (e) { return fail(e); }
  const ended = w.runs !== work.runs && !w.running, was = work;
  work = w;
  if (ended) {
    stopping = false; stoppedAt = turn;                    // the note about it stays until something else is changed
    if (w.export) { looked = ''; if (s) refresh(); }
    else if (edition++, !s) { const back = cameFrom; cameFrom = null; await (w.steps || w.opening && !w.error && !w.stopped ? open(w.date) : back ? open(back) : starts()); }
    else if (s.date === w.date) { await reload().catch(fail); fill(); }
    if (w.error) fail(w.error);
  }
  else if (w.running && !s && w.steps) await open(w.date).catch(fail);
  else if (w.running && !s && was.doing !== w.doing) starts();
  else if (runsHere() && !playing && (was.stage !== w.stage || performance.now() - refreshed > 4000)) { refreshed = performance.now(); await reload().catch(() => {}); }
  head(); if (s && !playing) { tools(); badge(); look(); if (drawn) paint(); }
  if (w.running) timer = setTimeout(poll, 250);
}

// ---- what the user does -----------------------------------------------------------------------------------------------------------
function look4(v) { if (v === view) return; const p = playing; view = v; if (v === 'calibrated' || v === 'processed') contrast = false; refresh(); if (p) play(true); else fill(); }
let aimed = null;
/** Shows the picture k times as large as it is, keeping the place under the pointer where it is. 0 is the whole picture. */
function zoomTo(k, e) {
  if (exporting()) return;
  if (k && drawn && ready(drawn)) {
    const b = $('picture').getBoundingClientRect(), [x, y, w, h] = place(drawn), now = w / sized(drawn).w, fit = place(drawn, 0)[2] / sized(drawn).w;
    k = clamp(k, Math.min(fit, 1), 8); if (k < now && k <= fit * 1.01) k = 0;
    const p = e ? [e.clientX - b.left, e.clientY - b.top] : [b.width / 2, b.height / 2], time = performance.now();
    // while one goes on zooming at a place, it is the same point of the picture, also where the edge did not let it stay under the pointer
    let at = [clamp((p[0] - x) / w, 0, 1), clamp((p[1] - y) / h, 0, 1)];
    if (aimed && time - aimed.time < 500 && Math.hypot(p[0] - aimed.p[0], p[1] - aimed.p[1]) < 3) at = aimed.at;
    aimed = { p, at, time };
    if (k) { const W = sized(drawn).w * k, H = W * h / w; middle([at[0] + (b.width / 2 - p[0]) / W, at[1] + (b.height / 2 - p[1]) / H], W, H); }
  }
  zoom = k; tools(); if (!playing) { paint(); show(); }
}
/** Sets what is in the middle of the view, as far as the picture goes. */
function middle(c, w, h) { const half = [$('picture').clientWidth / 2 / w, $('picture').clientHeight / 2 / h]; centre = c.map((c, i) => half[i] >= .5 ? .5 : clamp(c, half[i], 1 - half[i])); }
const nowAt = () => drawn && ready(drawn) ? place(drawn)[2] / sized(drawn).w : 1;
const closer = (k, e) => exporting() ? cropBy(k) : zoomTo(nowAt() * k, e);
const setCompare = c => { compare = c; tools(); badge(); show(); };
function hold(on) { if (holding === on) return; holding = on; if (s && comparable(at)) { tools(); badge(); show(); } }
$('contrast').onclick = () => { contrast = !contrast; refresh(); fill(); };
all('#compare button').forEach(b => (b.onclick = () => setCompare(b.dataset.v)));
all('#size button').forEach(b => (b.onclick = () => b.dataset.by ? closer(+b.dataset.by) : zoomTo(+b.dataset.v)));
$('play').onclick = () => play(!playing);
$('toss').onclick = toss; $('undo').onclick = $('toast').lastElementChild.onclick = back;
$('unselect').onclick = () => { from = null; refresh(); };
$('run').onclick = () => run(s.date); $('derotate').onclick = derotate; $('join').onclick = joinColors; $('realign').onclick = () => run(s.date, 'align');
$('stop').onclick = attempt(async () => { stopping = true; head(); await call('stop'); });
$('revert').onclick = () => newLook('use', { sharpening: s.looks.sharpening.video, color: s.looks.color.video }, 'the settings of the video');
$('error').lastElementChild.onclick = () => ($('error').hidden = true);
for (const f of [3, 6, 12, 24]) $('speeds').append(el('button', { textContent: f, onclick: () => { if (exporting()) edit('', o => { o.fps = f; }); else { keep('fps', fps = f); speeds(); } } }));
const problems = () => s.frames.flatMap((f, i) => isMarked(f) || !f.verdict.keep && !f.verdict.by_user ? [i] : []);
function nextOf(l, back) { if (l.length) go(back ? l.filter(i => i < at).at(-1) ?? l.at(-1) : l.find(i => i > at) ?? l[0]); }
$('problem').onclick = () => nextOf(problems()); $('prev').onclick = () => nextOf(problems(), true);
TABS.forEach(t => ($('tab-' + t).onclick = () => setTab(t)));
$('tabs').onkeydown = e => { if (/^Arrow(Left|Right)$/.test(e.key)) { e.preventDefault(); e.stopPropagation(); setTab(TABS[(TABS.indexOf(tab) + (e.key === 'ArrowLeft' ? TABS.length - 1 : 1)) % TABS.length]); $('tab-' + tab).focus(); } };
$('list').onkeydown = e => {                               // up and down go through the list
  if (!/^Arrow(Up|Down)$/.test(e.key)) return;
  const rows = [...$('list').querySelectorAll('.row')], r = rows[clamp(rows.indexOf(document.activeElement.closest('.item')?.firstElementChild) + (e.key === 'ArrowUp' ? -1 : 1), 0, rows.length - 1)];
  e.preventDefault(); if (r) { r.focus({ preventScroll: true }); go(+r.dataset.frame); }
};
const t = $('time'), hit = e => clamp(Math.floor((e.clientX - t.getBoundingClientRect().left) / t.clientWidth * s.frames.length), 0, s.frames.length - 1);
t.onpointerdown = e => {                                   // a drag moves through the day; with Shift it selects
  if (e.button) return;
  t.setPointerCapture(e.pointerId); if (playing) play(false);
  const start = hit(e), old = from ?? at;                  // Shift and a click: up to there. Shift and a drag: what was dragged over
  const move = m => { const i = hit(m); if (i === at && m !== e) return; at = i; const first = e.shiftKey ? (m === e ? old : start) : null; from = first === i ? null : first; toast(); refresh(); };
  move(e); t.onpointermove = move;
};
t.onpointerup = t.onpointercancel = () => (t.onpointermove = null);
const pic = $('picture'); let grab = null;
pic.onpointerdown = e => { if (zoom && drawn && !e.button) { const [, , w, h] = place(drawn); grab = [e.clientX + centre[0] * w, e.clientY + centre[1] * h, w, h]; pic.setPointerCapture(e.pointerId); } };
pic.onpointermove = e => {
  pic.last = e; if (!grab) return;
  const [x, y, w, h] = grab; middle([(x - e.clientX) / w, (y - e.clientY) / h], w, h); if (!playing) paint();
};
pic.onpointerup = pic.onpointercancel = () => (grab = null); pic.onpointerleave = () => (pic.last = null);
const viewer = $('viewer'), twice = e => { if (!exporting() && !e.target.closest('button,#crop')) zoomTo(zoom ? 0 : 1, e); };
viewer.ondblclick = twice;
// two fingers on a trackpad: a Mac tells the size, Windows sends a wheel with Ctrl
let pinch = 0;
let onLogo = false;
viewer.addEventListener('gesturestart', e => { e.preventDefault(); onLogo = exporting() && e.target === mark; pinch = onLogo ? out.mark.size : exporting() ? zoomOut() : nowAt(); });
viewer.addEventListener('gesturechange', e => { e.preventDefault(); if (s && pinch) onLogo ? logoTo(pinch * e.scale) : exporting() ? cropBy(pinch * e.scale / zoomOut()) : zoomTo(pinch * e.scale, e); });
viewer.addEventListener('gestureend', e => { e.preventDefault(); pinch = 0; });
viewer.addEventListener('wheel', e => {
  if (!s) return;
  e.preventDefault(); const unit = e.deltaMode ? 16 : 1;
  if ((e.ctrlKey || e.metaKey) && exporting() && e.target === mark) return pinch ? null : logoTo(out.mark.size * Math.exp(-clamp(e.deltaY * unit, -30, 30) * .01));
  if (e.ctrlKey || e.metaKey) return pinch ? null : closer(Math.exp(-clamp(e.deltaY * unit, -30, 30) * .01), e);
  if (exporting() || !zoom || !drawn || !ready(drawn)) return;
  const [, , w, h] = place(drawn); middle([centre[0] + e.deltaX * unit / w, centre[1] + e.deltaY * unit / h], w, h); if (!playing) paint();
}, { passive: false });
const touches = new Map(); let apart = 0;                  // two fingers on the screen itself
viewer.addEventListener('pointerdown', e => { if (e.pointerType === 'touch') { touches.set(e.pointerId, e); apart = 0; if (touches.size > 1) grab = null; } }, true);
viewer.addEventListener('pointermove', e => {
  if (!touches.has(e.pointerId)) return;
  touches.set(e.pointerId, e); if (touches.size !== 2) return;
  const [a, b] = [...touches.values()], d = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
  if (apart) closer(d / apart, { clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2 });
  apart = d; e.stopPropagation();
}, true);
for (const n of ['pointerup', 'pointercancel']) addEventListener(n, e => { touches.delete(e.pointerId); apart = 0; }, true);
const line = $('split').querySelector('input');
const setSplit = x => { splitAt = clamp(x, .02, .98); line.value = splitAt * 100; $('split').style.setProperty('--x', splitAt * 100 + '%'); paint(); };
line.onpointerdown = e => { e.preventDefault(); line.focus({ preventScroll: true }); line.setPointerCapture(e.pointerId); const b = pic.getBoundingClientRect(); line.onpointermove = m => setSplit((m.clientX - b.left) / b.width); };
line.onpointerup = line.onpointercancel = () => (line.onpointermove = null); line.oninput = () => setSplit(line.value / 100);
// a click leaves the keys with the window: Space plays, it does not press the last button again
addEventListener('click', e => { const b = e.target.closest?.('button'); if (e.detail && b && document.activeElement === b) b.blur(); });
// a slider is saved when it is let go
$('adjust').addEventListener('pointerdown', () => (pressed = true));
for (const e of ['pointerup', 'pointercancel', 'blur']) addEventListener(e, () => { if (!pressed) return; pressed = false; later(); });
// the same for boxes and menus that were used with the mouse
let mouse = false; addEventListener('pointerdown', () => (mouse = true), true); addEventListener('keydown', () => (mouse = false), true);
$('adjust').addEventListener('change', e => { if (mouse && (e.target.type === 'checkbox' || e.target.tagName === 'SELECT')) e.target.blur(); });
addEventListener('blur', () => hold(false));
addEventListener('keyup', e => { if (e.key.toLowerCase() === 'b') hold(false); });
addEventListener('keydown', e => {
  const key = e.key.toLowerCase(), on = e.target, typing = on.tagName === 'SELECT' || on.tagName === 'INPUT' && on.type === 'number';
  if ($('settings').open || $('about').open) return;
  if ((e.metaKey || e.ctrlKey) && key === ',') { e.preventDefault(); return settings(); }
  if (key === 'escape') { if (typing) on.blur(); if (opened) shut(true); else if (step4 >= 0) tour(-1); else if (!$('error').hidden) $('error').hidden = true; else if (s) { from = null; toast(); refresh(); } return; }
  if (!s) return;
  if ((e.metaKey || e.ctrlKey) && key === 'z') { e.preventDefault(); if (typing) on.blur(); return back(); }
  if (typing) return;
  if ((e.metaKey || e.ctrlKey) && !e.altKey && '+=-0'.includes(key)) { e.preventDefault(); return key === '0' ? exporting() ? cropBy(0) : zoomTo(0) : closer(key === '-' ? .8 : 1.25, pic.last); }
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (on === line && /^(arrow|home|end|page)/.test(key)) return;
  if (opened?.[1].contains(on) && /^arrow(up|down)$/.test(key)) {
    const b = [...opened[1].querySelectorAll('button:not(:disabled)')]; e.preventDefault(); return b[(b.indexOf(on) + (key === 'arrowup' ? -1 : 1) + b.length) % b.length]?.focus();
  }
  const last = s.frames.length - 1, moves = { arrowleft: at - 1, arrowright: at + 1, pageup: at - 10, pagedown: at + 10, home: 0, end: last };
  if (key in moves) go(moves[key], e.shiftKey);
  else if (key === ' ') { if (on.tagName === 'BUTTON' && on.id !== 'play' || on.type === 'checkbox') return; if (!e.repeat) play(!playing); }
  else if (key === 'x' || key === 'delete' || key === 'backspace') { if (!e.repeat) toss(); }
  else if (key === 'n') nextOf(problems(), e.shiftKey);
  else if (key === 's') nextOf([...s.tune_on].sort((a, b) => a - b), e.shiftKey);
  else if (key === 'c') { if (!$('contrast').hidden) $('contrast').click(); }
  else if (key === 'z') zoomTo(zoom ? 0 : 1, pic.last);
  else if (key === '+' || key === '=') closer(1.25, pic.last);
  else if (key === '-' || key === '_') closer(.8, pic.last);
  else if (key === '0') exporting() ? cropBy(0) : zoomTo(0);
  else if (key === 'b') hold(true);
  else if (key >= '1' && key <= '4') { if (!exporting()) look4(VIEWS[key - 1]); }
  else return;
  e.preventDefault();
});
new ResizeObserver(() => { tourPlace(); if (s) { paint(); timeline(); current = null; list(); } }).observe($('viewer'));
async function begin(first) {                                   // the day of the last time, or what is needed before there is one
  try {
    if (first) {
      mem = await call('remember');
      if (TABS.includes(mem.tab)) tab = mem.tab;
      if (mem.fps > 0) fps = mem.fps;
      if (mem.export) out = { ...out, ...mem.export };
      setTab(tab);
    }
    const l = await call('sessions');
    if (l.days.length) return await open(l.days.includes(mem.day) ? mem.day : l.days[0]);
    blank(); if (first && !(await call('settings')).ready) await settings();
  } catch (e) { blank(); fail(e); }
}
addEventListener('DOMContentLoaded', () => begin(true).then(poll)); // the other scripts are there then
