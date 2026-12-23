'use strict';
// The window of a session. All decisions are made and kept by the Rust side; this only shows them and sends what the user wants.
const $ = id => document.getElementById(id);
const tauri = window.__TAURI__;
const VIEWS = ['stack', 'aligned', 'calibrated', 'processed'];
const DOING = { blink: 'Sorting the stacks', align: 'Aligning', calibrate: 'Sharpening', finish: 'Colouring', render: 'Making the video' };
const REDO = {
  blink: 'Starts with the stacks', align: 'Starts with the alignment', calibrate: 'Starts with the sharpening',
  finish: 'Starts with the colouring', render: 'Only the video is made again',
};
const WHY = { dark: 'Too dark', dim: 'Dim', patchy: 'Patchy', bump: 'The mount was moved', 'no limb': 'No solar edge' };

let s = null;            // the session as the Rust side describes it
let at = 0;              // the frame shown
let from = null;         // the other end of the selection, or null
let view = 'processed', contrast = false, playing = false;
let undo = [];           // earlier verdicts, the latest last
let work = { running: false, runs: 0 };
let edition = 0;         // changes when the pictures may have changed

async function call(name, args = {}) {
  if (tauri) return tauri.core.invoke('call', { name, args });
  const r = await fetch('/call/' + name, { method: 'POST', body: JSON.stringify(args) });
  if (!r.ok) throw await r.text();
  return r.json();
}
function fail(e) { $('error').hidden = false; $('error').firstElementChild.textContent = String(e.message || e); }
const attempt = f => async (...a) => { try { $('error').hidden = true; await f(...a); } catch (e) { fail(e); } };

// ---- pictures -------------------------------------------------------------------------------------------------------------------
const blobs = new Map(), bitmaps = new Map();
function pictureOf(i) {                                    // which picture stands for a frame in the present view
  const f = s.frames[i], v = view === 'stack' || f.has[view] ? view : 'stack';
  return { v, key: `${s.date}/${i}/${v}`, query: contrast && v !== 'processed' ? '?contrast' : '' };
}
function blob(i) {
  const p = pictureOf(i), key = p.key + p.query + '#' + edition;
  if (!blobs.has(key)) {
    const url = (tauri ? tauri.core.convertFileSrc('', 'frame') : '/frame/') + p.key + p.query;
    const slow = AbortSignal.timeout(15000);
    const b = fetch(url, { signal: slow }).then(async r => { if (!r.ok) throw await r.text(); return r.blob(); })
      .catch(e => { throw slow.aborted ? 'The picture does not arrive. Is the drive it is on connected and awake?' : e; });
    b.catch(() => blobs.delete(key));
    blobs.set(key, b);
    if (blobs.size > 1600) blobs.delete(blobs.keys().next().value);
  }
  return [key, blobs.get(key)];
}
function bitmap(i) {
  const [key, b] = blob(i);
  let m = bitmaps.get(key);
  if (!m) {
    m = { ready: null, promise: b.then(createImageBitmap).then(x => (m.ready = x)) };
    m.promise.catch(() => bitmaps.delete(key));
    bitmaps.set(key, m);
    if (bitmaps.size > 40) {
      const [k, o] = bitmaps.entries().next().value;
      bitmaps.delete(k); o.promise.then(x => x.close(), () => {});
    }
  }
  return m;
}
let shown = null, filling = 0;
async function show() {
  const i = at, m = bitmap(i);
  if (!m.ready) $('picture').classList.add('old');         // the picture of another frame must not pass for this one
  try { await m.promise; } catch (e) { if (i === at) { shown = null; paint(); fail(e); } return; }
  if (i === at && bitmap(i) === m) paint(m.ready);
}
function paint(b) {
  if (b !== shown || bitmap(at).ready === b) $('picture').classList.remove('old');
  const c = $('picture'), g = c.getContext('2d'), r = devicePixelRatio, w = c.clientWidth * r, h = c.clientHeight * r;
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  g.clearRect(0, 0, w, h);
  if (!b) return;
  const k = Math.min(w / b.width, h / b.height), x = (w - b.width * k) / 2, y = (h - b.height * k) / 2;
  g.imageSmoothingQuality = 'high';
  g.drawImage(b, x, y, b.width * k, b.height * k);
  shown = b;
}
async function fill() {                                    // fetches the kept frames after the present one, so that playing does not wait
  const mine = ++filling, order = kept();
  const k = Math.max(0, order.findIndex(i => i >= at));
  const todo = order.slice(k).concat(order.slice(0, k));
  await Promise.all(Array.from({ length: 5 }, async () => {
    while (todo.length && mine === filling) { try { await blob(todo.shift())[1]; } catch { return; } }
  }));
}

// ---- playing -------------------------------------------------------------------------------------------------------------------
const kept = () => s.frames.flatMap((f, i) => f.verdict.keep ? [i] : []);
function play(on) {
  playing = on && kept().length > 1;
  $('play').classList.toggle('on', playing);
  $('play').setAttribute('aria-label', playing ? 'Pause' : 'Play');
  if (!playing) { fill(); return refresh(); }
  from = null;
  let due = performance.now();
  const order = kept();
  let n = order.findIndex(i => i >= at); if (n < 0) n = 0;
  const step = now => {
    if (!playing) return;
    for (let a = 1; a <= 6; a++) bitmap(order[(n + a) % order.length]);
    const next = (n + 1) % order.length, m = bitmap(order[next]);
    if (now >= due && m.ready) {
      n = next; at = order[n]; paint(m.ready); label(); timeline();
      due = Math.max(due + 1000 / s.fps, now - 1000 / s.fps);
    }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}
function go(i, extend) {
  if (playing) play(false);
  if (extend) from ??= at; else from = null;
  at = Math.max(0, Math.min(s.frames.length - 1, i));
  if (from === at) from = null;
  refresh();
}

// ---- deciding ------------------------------------------------------------------------------------------------------------------
const selected = () => { const [a, b] = [Math.min(at, from ?? at), Math.max(at, from ?? at)]; return Array.from({ length: b - a + 1 }, (_, k) => a + k); };
const toss = attempt(async () => {
  if (playing) return play(false);                         // the eye is later than the video: stop first, then choose the frame
  const frames = selected(), keep = !frames.some(i => s.frames[i].verdict.keep);
  const change = frames.filter(i => s.frames[i].verdict.keep !== keep);
  const old = change.map(i => ({ frame: i, verdict: s.frames[i].verdict }));
  const now = await call('decide', { date: s.date, frames: change, keep });
  undo.push(old);
  take(now);
});
const back = attempt(async () => {
  const old = undo.at(-1);
  if (!old) return;
  const now = await call('restore_verdicts', { date: s.date, verdicts: old });
  undo.pop(); at = old[0].frame; from = old.length > 1 ? old.at(-1).frame : null;
  take(now);
});

// ---- the parts of the window ---------------------------------------------------------------------------------------------------
const time = c => `${c.slice(0, 2)}:${c.slice(2, 4)}:${c.slice(4)}`;
// The reasons are written for a log; these are the same ones for a narrow list. The full text is in the tooltip.
function brief(r) {
  const n = r.match(/([\d.]+) %/)?.[1], x = r.match(/noise ([\d.]+) times/)?.[1];
  if (/^bump/.test(r)) return `picture ${n} % larger without it`;
  if (/level .* median/.test(r)) return `${n} % of the usual light`;
  if (/sharpness .* median/.test(r)) return `${n} % of the usual sharpness`;
  if (x) return `${x} times the usual noise`;
  if (/^patchy|tiles|patchwork/.test(r)) return `tiles differ by ${n} %`;
  return r.replace(/^[^:]*: /, '');
}
const best = () => [...new Set([...s.tune_on, ...s.sharpest.slice(0, 3)])];
const isMarked = f => f.verdict.keep && !f.verdict.by_user && f.grade && f.grade !== 'good';
function el(tag, props = {}, ...kids) { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; }
const base = p => p.split('/').slice(-2).join('/');
const gb = b => (b / 1e9).toFixed(1) + ' GB';

function label() {
  const f = s.frames[at], n = selected().length, w = $('what'), t = $('toss');
  $('clock').textContent = time(f.clock);
  const p = pictureOf(at).v;
  const rank = s.sharpest.indexOf(at) + 1;
  let text = `frame ${at + 1} of ${s.frames.length}` + (rank ? `, ${rank === 1 ? 'the sharpest' : `number ${rank} in sharpness`}` : '');
  if (n > 1) { const a = selected(); text = `${n} frames selected, ${time(s.frames[a[0]].clock)} to ${time(s.frames[a.at(-1)].clock)}`; }
  else if (!f.verdict.keep) text = 'Left out' + (f.verdict.by_user ? ' by you' : `: ${(WHY[f.verdict.reason.split(':')[0]] || 'other').toLowerCase()}, ${brief(f.verdict.reason)}`);
  else if (isMarked(f)) text = `${f.grade[0].toUpperCase()}${f.grade.slice(1)}, kept: ${brief(f.note)}`;
  if (n === 1 && p !== view) text += ' (showing the stack)';
  w.textContent = text;
  w.className = n > 1 ? '' : !f.verdict.keep ? 'out' : isMarked(f) ? 'marked' : '';
  t.textContent = selected().some(i => s.frames[i].verdict.keep) ? 'Leave out' : 'Take back';
  t.disabled = work.running;
  document.querySelectorAll('.tune').forEach(b => { b.disabled = work.running || !f.has[b.dataset.program === 'imppg' ? 'aligned' : 'calibrated']; });
  const c = $('time'); c.setAttribute('aria-valuemax', s.frames.length); c.setAttribute('aria-valuenow', at + 1); c.setAttribute('aria-valuetext', `${time(f.clock)}, ${text}`);
}
let top95 = 1, usual = 1;
function timeline() {
  const c = $('time'), g = c.getContext('2d'), r = devicePixelRatio, w = c.clientWidth, h = c.clientHeight, n = s.frames.length;
  if (c.width !== w * r || c.height !== h * r) { c.width = w * r; c.height = h * r; }
  g.setTransform(r, 0, 0, r, 0, 0);
  g.fillStyle = '#121212'; g.fillRect(0, 0, w, h);
  const d = w / n, line = h - 32, gap = d > 3 ? 1 : 0;
  if (from !== null) { const a = selected(); g.fillStyle = '#34465a'; g.fillRect(a[0] * d, 0, a.length * d, h - 15); }
  g.font = '11px -apple-system, system-ui, sans-serif'; g.textBaseline = 'bottom';
  let hour = '', label = -99;
  s.frames.forEach((f, i) => {
    const x = i * d;
    if (f.clock.slice(0, 2) !== hour) {
      hour = f.clock.slice(0, 2);
      if (x - label > 40 && x < w - 34) { g.fillStyle = '#2c2c2c'; g.fillRect(x, 0, 1, h - 15); g.fillStyle = '#a6a6a6'; g.fillText(`${f.clock.slice(0, 2)}:${f.clock.slice(2, 4)}`, x, h); label = x; }
    }
    if (f.verdict.keep) {
      const v = Math.max(3, Math.min(1, f.sharp / top95) * (line - 10));
      g.fillStyle = isMarked(f) ? '#e3b341' : '#8f8f8f';
      g.fillRect(x, line - v, d - gap, v);
    } else { g.fillStyle = '#f0705a'; g.fillRect(x, line + 3, Math.max(2, d - gap), 11); }
  });
  g.fillStyle = '#7ab8ff';
  for (const i of best()) { g.beginPath(); g.arc((i + .5) * d, 3, 2.5, 0, 7); g.fill(); }
  for (const t of s.flips) {
    const i = s.frames.findIndex(f => f.clock === t); if (i < 0) continue;
    g.fillStyle = '#e8e8e8'; for (let y = 0; y < line; y += 6) g.fillRect(i * d, y, 1, 3);
    g.fillText('meridian flip', i * d + 5 > w - 80 ? i * d - 72 : i * d + 5, 13);
  }
  g.fillStyle = '#fff'; g.fillRect(Math.min(w - 2, (at + .5) * d - 1), 0, 2, h - 15);
}
function list(box, frames, text) {
  box.replaceChildren(...frames.map(i => {
    const f = s.frames[i], b = el('button', { className: 'item', title: (f.verdict.keep ? f.note : f.verdict.reason) || text(f), onclick: () => go(i) }, el('time', { textContent: time(f.clock) }), el('span', { textContent: text(f) }));
    b.dataset.frame = i; return b;
  }));
}
function side() {
  const out = s.frames.flatMap((f, i) => f.verdict.keep ? [] : [i]), marked = s.frames.flatMap((f, i) => isMarked(f) ? [i] : []);
  $('n-out').textContent = `${out.length} of ${s.frames.length}`; $('n-marked').textContent = marked.length || '';
  const groups = new Map();
  for (const i of out) { const v = s.frames[i].verdict, k = v.by_user ? 'By you' : WHY[v.reason.split(':')[0]] || 'Other'; groups.set(k, [...(groups.get(k) || []), i]); }
  $('out').replaceChildren(...[...groups].flatMap(([k, v]) => {
    const b = el('div'); list(b, v, f => f.verdict.by_user ? f.verdict.reason : brief(f.verdict.reason)); return [el('h3', { textContent: k }), b];
  }));
  if (!out.length) $('out').replaceChildren(el('p', { textContent: 'Every frame is in the video.' }));
  list($('marked'), marked, f => brief(f.note));
  if (!marked.length) $('marked').replaceChildren(el('p', { textContent: 'No frame looked worse than the others.' }));
  $('sharp').replaceChildren(...[['Middle of the day, best to tune on', s.tune_on], ['Whole day', s.sharpest.slice(0, 3)]].flatMap(([k, v]) => {
    const b = el('div'); list(b, v, f => `sharpness ${Math.round(f.sharp / usual * 100)} % of the usual`); return [el('h3', { textContent: k }), b];
  }));
  const { now, aligned } = s.size;
  $('size').textContent = `${Math.round((aligned || now).w)} × ${Math.round((aligned || now).h)} pixels`;
  const gain = Math.round(s.realign_gain * 100);
  $('realign').hidden = gain < 1 || !aligned || s.stale !== 'render' && s.stale !== null;
  $('realign').textContent = `Align again for ${gain} % more picture`;
  const dl = [['Sharpening', base(s.looks.imppg)], ['Colour', s.looks.pixinsight ? base(s.looks.pixinsight) : 'built-in orange']];
  $('looks').replaceChildren(...dl.flatMap(([a, b]) => [el('dt', { textContent: a }), el('dd', { textContent: b, title: b })]));
  $('disk').replaceChildren(...s.disk.map(d => el('tr', {}, el('td', { textContent: d.folder }), el('td', { textContent: gb(d.bytes) }))));
  const can = freeable();
  $('free').textContent = asking ? `Move ${gb(can)} to the Trash` : can ? `Free ${gb(can)}…` : 'Nothing to free';
  $('free').disabled = !can || work.running; $('free-no').hidden = $('free-note').hidden = !asking;
}
let asking = false;
const freeable = () => s.disk.filter(d => d.stage !== 'finish').reduce((a, d) => a + d.bytes, 0);
function current() { document.querySelectorAll('.item').forEach(b => b.setAttribute('aria-current', +b.dataset.frame === at)); }
function head() {
  const busy = work.running;
  document.body.classList.toggle('empty', !s);
  document.querySelectorAll('.views button').forEach(b => {
    const v = b.dataset.view; b.setAttribute('aria-checked', v === view); b.tabIndex = v === view ? 0 : -1;
    b.disabled = !s || v !== 'stack' && !s.frames.some(f => f.has[v]);
  });
  $('contrast').setAttribute('aria-pressed', contrast); $('contrast').disabled = !s || pictureOf(at).v === 'processed';
  $('progress').hidden = !busy; $('progress').value = work.part || 0;
  $('run').disabled = busy || !s || !s.stale; $('run').hidden = !s; $('open').hidden = !s || !s.video; $('open').disabled = busy;
  $('state').textContent = busy ? `${DOING[work.stage] || 'Starting'}, ${Math.round((work.part || 0) * 100)} %` + (s && s.date === work.date ? '' : ` (${work.date})`)
    : !s ? '' : s.stale ? REDO[s.stale] : `The video is up to date: ${kept().length} frames, ${(kept().length / s.fps).toFixed(0)} s`;
  $('state').classList.toggle('busy', busy); $('run').title = $('state').textContent;
  $('undo').disabled = !undo.length || busy; $('realign').disabled = $('choose').disabled = busy;
}
function refresh() { head(); if (!s) return; label(); timeline(); current(); show(); }
function take(v) {                                         // a new state of the same session, or another session
  s = v; at = Math.min(at, s.frames.length - 1);
  const h = s.frames.map(f => f.sharp).sort((a, b) => a - b); top95 = h[Math.floor(h.length * .95)] || 1; usual = h[Math.floor(h.length / 2)] || 1;
  if (view !== 'stack' && !s.frames.some(f => f.has[view])) view = [...VIEWS].reverse().find(x => x === 'stack' || s.frames.some(f => f.has[x]));
  $('start').hidden = true; $('picture').hidden = false; document.querySelector('aside').hidden = document.querySelector('footer').hidden = false;
  side(); refresh();
}
function blank(day) {
  s = null; $('start').hidden = false; $('picture').hidden = true; document.querySelector('aside').hidden = document.querySelector('footer').hidden = true;
  if (day) document.querySelector('#start input').value = day;
  head();
}
async function open(day) {
  playing = false; $('play').classList.remove('on'); undo = []; from = null; asking = false; edition++; blobs.clear(); view = 'processed';
  const v = await call('session', { date: day });
  at = Math.max(0, v.frames.findIndex(f => f.verdict.keep));
  take(v); fill();
}
let today = '';
async function days(pick) {
  const l = await call('sessions'); today = l.today;
  $('days').replaceChildren(...l.days.map(d => new Option(new Date(d + 'T12:00').toLocaleDateString(undefined, { day: 'numeric', month: 'long', year: 'numeric' }), d)), new Option('Another day…', ''));
  const d = pick && l.days.includes(pick) ? pick : pick === undefined ? l.days[0] : '';
  $('days').value = d || '';
  if (d) await open(d); else blank(today);
}

// ---- running --------------------------------------------------------------------------------------------------------------------
const run = attempt(async (day, start) => { if (playing) play(false); await call('run', { date: day, from: start }); poll(); });
let timer = 0;
async function poll() {
  clearTimeout(timer);
  let w; try { w = await call('work'); } catch (e) { return fail(e); }
  const ended = w.runs !== work.runs && !w.running; work = w;
  document.querySelector('#start button').disabled = w.running;
  $('notes').textContent = w.running && !s ? w.notes.at(-1) || 'Reading the stacks…' : '';
  if (ended) {
    if (!s) await days(w.date).catch(fail);
    else if (s.date === w.date) { edition++; await call('session', { date: s.date }).then(take, fail); fill(); }
    const plain = w.notes.find(n => n.includes('the built-in colouring'));
    if (w.error) fail(w.error); else if (plain && s && s.looks.pixinsight) fail(`The PixInsight look could not be used. ${plain}`);
  }
  head(); if (s) label();
  if (w.running) timer = setTimeout(poll, 300);
}

// ---- what the user does -----------------------------------------------------------------------------------------------------------
function look(v) { if (!s || v !== 'stack' && !s.frames.some(f => f.has[v])) return; view = v; const p = playing; if (p) play(false); refresh(); fill(); if (p) play(true); }
function toggleContrast() { if (pictureOf(at).v === 'processed') return; contrast = !contrast; refresh(); fill(); }
$('days').onchange = attempt(async () => { if ($('days').value) await open($('days').value); else blank(today); });
document.querySelectorAll('.views button').forEach(b => (b.onclick = () => look(b.dataset.view)));
$('contrast').onclick = toggleContrast;
$('play').onclick = () => play(!playing);
$('toss').onclick = toss; $('undo').onclick = back;
$('run').onclick = () => run(s.date); $('realign').onclick = () => run(s.date, 'align');
$('open').onclick = attempt(async () => { if (tauri) await tauri.core.invoke('open_video', { date: s.date }); else throw 'Only the app can open the video'; });
$('choose').hidden = !tauri;
$('choose').onclick = attempt(async () => { const file = await tauri.core.invoke('choose_look'); if (file) take(await call('look', { date: s.date, file })); });
const tune = attempt(async program => {
  if (playing) play(false);
  if (!tauri) throw 'Only the app can open other programs';
  await tauri.core.invoke('tune', { date: s.date, frame: at, program });
});
document.querySelectorAll('.tune').forEach(b => (b.onclick = () => tune(b.dataset.program)));
// settings saved over the session's own file, or a change made on the command line, show when the user comes back
addEventListener('focus', async () => {
  if (!s || work.running || playing) return;
  const now = await call('session', { date: s.date }).catch(() => null);
  if (now && s && now.date === s.date && JSON.stringify(now) !== JSON.stringify(s)) { edition++; take(now); }
});
$('free').onclick = attempt(async () => {
  if (!asking) { asking = true; return side(); }
  asking = false; const v = await call('drop', { date: s.date, stages: ['blink', 'align', 'calibrate'] }); edition++; take(v);
});
$('free-no').onclick = () => { asking = false; side(); };
$('error').lastElementChild.onclick = () => ($('error').hidden = true);
document.querySelector('#start form').onsubmit = e => { e.preventDefault(); run(document.querySelector('#start input').value); };
const t = $('time'), hit = e => Math.floor((e.clientX - t.getBoundingClientRect().left) / t.clientWidth * s.frames.length);
t.onpointerdown = e => {
  t.setPointerCapture(e.pointerId); go(hit(e), e.shiftKey); const first = from ?? at;
  t.onpointermove = m => { const i = Math.max(0, Math.min(s.frames.length - 1, hit(m))); if (i !== at) { at = i; from = i === first ? null : first; refresh(); } };
};
t.onpointerup = t.onpointercancel = () => (t.onpointermove = null);
addEventListener('keydown', e => {
  if (!s || /^(INPUT|SELECT)$/.test(e.target.tagName)) return;
  const key = e.key.toLowerCase();
  if ((e.metaKey || e.ctrlKey) && key === 'z') { e.preventDefault(); return back(); }
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (key === 'arrowleft' || key === 'arrowright') go(at + (key === 'arrowleft' ? -1 : 1), e.shiftKey);
  else if (key === ' ' && !(e.target.tagName === 'BUTTON' && e.target.id !== 'play')) play(!playing);
  else if (key === 'x' || key === 'delete' || key === 'backspace') { if (!work.running) toss(); }
  else if (key === 'c') toggleContrast();
  else if (key === 's') { const b = best(); go(b[(b.indexOf(at) + 1) % b.length]); }
  else if (key === 'i' || key === 'p') { const b = document.querySelector(`.tune[data-program=${key === 'i' ? 'imppg' : 'pixinsight'}]`); if (!b.disabled) b.click(); }
  else if (key === 'escape') { from = null; refresh(); }
  else if (key >= '1' && key <= '4') look(VIEWS[key - 1]);
  else return;
  e.preventDefault();
});
new ResizeObserver(() => { if (s) { paint(shown); timeline(); } }).observe($('viewer'));
days().catch(e => { blank(); fail(e); }).then(poll);
