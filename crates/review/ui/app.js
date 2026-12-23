'use strict';
// The window of a session. All decisions are made and kept by the Rust side; this only shows them and sends what the user wants.
const $ = id => document.getElementById(id), all = q => [...document.querySelectorAll(q)];
const tauri = window.__TAURI__;
const VIEWS = ['stack', 'aligned', 'calibrated', 'processed'];
const NAMES = { stack: 'Stack', aligned: 'Aligned', calibrated: 'Sharpened', processed: 'Finished' };
const TIPS = { stack: 'The picture as recorded', aligned: 'On the limb, cropped', calibrated: 'After ImPPG', processed: 'Coloured, as it goes into the video' };
const STAGES = ['blink', 'align', 'calibrate', 'finish', 'render'], STAGE_OF = { aligned: 'align', calibrated: 'calibrate', processed: 'finish' };
const DOING = { blink: 'Sorting the stacks', align: 'Aligning', calibrate: 'Sharpening', finish: 'Colouring', render: 'Making the video' };
const WHY = { bump: 'The mount moved', dark: 'Too dark', dim: 'Dim', patchy: 'Patchy', 'no limb': 'No solar edge' };
const APPS = { imppg: 'ImPPG', pixinsight: 'PixInsight' };
const MAC = /Mac/.test(navigator.platform), WIN = /^Win/.test(navigator.platform);
const FILES = MAC ? 'the Finder' : WIN ? 'the Explorer' : 'the file manager', BIN = WIN ? 'Recycle Bin' : 'Trash', CMD = MAC ? 'Cmd' : 'Ctrl';
const RECIPE = 'In PixInsight, drag the triangle of your finished process to the desktop, name the icon sunlapse, and use Process, Process Icons, Save. Then choose that file here.';

let s = null;            // the session as the Rust side describes it
let also = new Map();    // settings key -> the frames that have a picture with these settings outside the stage's folder
let at = 0;              // the frame shown
let from = null;         // the other end of the selection, or null
let view = 'processed', compare = 'after', holding = false, contrast = false, playing = false;
let zoom = false, centre = [.5, .5], splitAt = .5;
let tab = localStorage.tab === 'look' ? 'look' : 'frames', fps = +localStorage.fps || 12;
let undo = [];           // {text, run}, the latest last
let work = { running: false, runs: 0, try: { running: false, tries: 0 } };
let edition = 0;         // changes when pictures may have been made again with the same settings
let hint = null;         // {program, text}
let turn = 0;            // counts changes, so that an answer from before a change is not taken for the present state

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

// ---- words ----------------------------------------------------------------------------------------------------------------------
const time = c => `${c.slice(0, 2)}:${c.slice(2, 4)}:${c.slice(4)}`;
const count = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const day = (d, year) => new Date(d + 'T12:00').toLocaleDateString('en-GB', { day: 'numeric', month: 'long', ...(year ? { year: 'numeric' } : {}) });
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
  if (/level .* median/.test(r)) return `${n} % of the usual light`;
  if (/sharpness .* median/.test(r)) return `${n} % of the usual sharpness`;
  if (x) return `${x} times the usual noise`;
  if (/^patchy|tiles|patchwork/.test(r)) return `tiles differ by ${n} %`;
  return r.replace(/^[^:]*: /, '');
}
const cause = f => WHY[f.verdict.reason.split(':')[0]] || 'Other reasons';
const isMarked = f => f.verdict.keep && !f.verdict.by_user && f.grade && f.grade !== 'good';
const why = f => !f.verdict.keep ? (f.verdict.by_user ? 'left out by you' : brief(f.verdict.reason)) : isMarked(f) ? brief(f.note) : '';
const colourName = n => n ? `colour ${n}` : 'built-in orange';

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

// ---- which picture --------------------------------------------------------------------------------------------------------------
const made = (i, show, key) => !!key && (s.frames[i][show] === key || !!also.get(key)?.has(i));
/** The settings are others than those of the video, for this step. */
const pending = show => !!s.keys.video && (show === 'calibrated' || show === 'processed') && s.keys.video[show] !== s.keys.new[show];
const isNew = (i, show) => pending(show) && made(i, show, s.keys.new[show]);
const comparable = i => isNew(i, view) && made(i, view, s.keys.video[view]);
const mode = () => holding ? 'before' : compare;
function source(i, which = mode()) {
  const f = s.frames[i], lost = { show: 'stack', key: '-', lost: true };
  if (view === 'stack') return { show: 'stack', key: '-' };
  if (view === 'aligned') return f.aligned ? { show: 'aligned', key: f.aligned } : lost;
  const want = [s.keys.new[view], s.keys.video?.[view]];
  if (which === 'before') want.reverse();
  const key = want.find(k => made(i, view, k)) || f[view];
  return key ? { show: view, key } : lost;
}
const address = (i, p, how) => `${tauri ? tauri.core.convertFileSrc('', 'frame') : '/frame/'}${s.date}/${encodeURIComponent(s.frames[i].name)}/${p.show}/${p.key}${how ? '?' + how : ''}`;

const caches = { preview: { blobs: new Map(), maps: new Map(), keep: [1600, 48] }, full: { blobs: new Map(), maps: new Map(), keep: [40, 14] } };
function drop(m, n, end = () => {}) { while (m.size > n) { const [k, v] = m.entries().next().value; m.delete(k); end(v); } }
function blob(i, p, full) {
  const c = caches[full ? 'full' : 'preview'];
  const url = address(i, p, [full && 'full', contrast && p.show !== 'processed' && 'contrast'].filter(Boolean).join('&')), key = url + '#' + edition;
  if (!c.blobs.has(key)) {
    const slow = AbortSignal.timeout(15000);
    const b = fetch(url, { signal: slow }).then(async r => { if (!r.ok) throw await r.text(); return r.blob(); })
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
function layers(i, full = zoom) {
  const p = source(i), two = mode() === 'split' && comparable(i);
  return { i, p, main: bitmap(i, p, full), old: two ? bitmap(i, source(i, 'before'), full) : null };
}
const ready = l => l.main.ready && (!l.old || l.old.ready);

let drawn = null, busy = false, again = false, sharper = 0;
async function show() {                                    // one at a time; what was asked for meanwhile comes next, and only the last of it
  again = true;
  if (busy) return;
  busy = true;
  while (again && s) {
    again = false;
    const l = layers(at);
    if (!ready(l)) $('picture').style.opacity = .35;       // the picture of another frame must not pass for this one
    try { await Promise.all([l.main.promise, l.old?.promise]); } catch (e) { if (l.i === at && !again) { drawn = null; paint(); fail(e); } continue; }
    if (playing || !s) break;
    drawn = l; paint();
    clearTimeout(sharper);
    if (!again && !zoom) sharper = setTimeout(async () => { // standing still: every pixel there is
      const f = layers(at, true);
      try { await Promise.all([f.main.promise, f.old?.promise]); } catch { return; }
      if (f.i === at && !playing && drawn === l) { drawn = f; paint(); }
    }, 160);
  }
  busy = false;
}
/** Where the picture goes, in CSS pixels. */
function place(l) {
  const c = $('picture'), w = c.clientWidth, h = c.clientHeight, b = l.main.ready, size = l.p.show === 'stack' ? s.size.stack : s.size.aligned || s.size.now;
  if (!zoom) { const k = Math.min(w / b.width, h / b.height); return [(w - b.width * k) / 2, (h - b.height * k) / 2, b.width * k, b.height * k]; }
  const W = Math.floor(size.w), H = W * b.height / b.width, put = (view, all, mid) => all <= view ? (view - all) / 2 : clamp(view / 2 - mid * all, view - all, 0);
  return [put(w, W, centre[0]), put(h, H, centre[1]), W, H];
}
function paint() {
  const c = $('picture'), g = c.getContext('2d'), r = devicePixelRatio, w = Math.round(c.clientWidth * r), h = Math.round(c.clientHeight * r);
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, h);
  $('split').hidden = !drawn?.old;
  if (!drawn || !ready(drawn)) return;
  g.imageSmoothingQuality = 'high';
  g.drawImage(drawn.main.ready, ...place(drawn));
  if (drawn.old) {
    g.save(); g.beginPath(); g.rect(0, 0, c.clientWidth * splitAt, c.clientHeight); g.clip();
    g.clearRect(0, 0, w, h); g.drawImage(drawn.old.ready, ...place(drawn)); g.restore();
  }
  const f = s.frames[drawn.i];
  c.style.opacity = drawn.i !== at ? .35 : !f.verdict.keep ? .5 : waiting(view) ? .45 : 1;
  c.classList.toggle('zoom', zoom);
}
let filling = 0;
async function fill() {                                    // fetches the kept frames after the present one, so that playing does not wait
  const mine = ++filling, order = kept(), k = Math.max(0, order.findIndex(i => i >= at)), todo = order.slice(k).concat(order.slice(0, k));
  await Promise.all(Array.from({ length: 4 }, async () => {
    while (todo.length && mine === filling && s) { const i = todo.shift(); try { await blob(i, source(i), false)[1]; } catch { return; } }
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
    for (let a = 1; a <= (zoom ? 4 : 6); a++) layers(order[(n + a) % order.length]);
    const next = (n + 1) % order.length, l = layers(order[next]);
    if (now >= due && ready(l)) {
      n = next; at = order[n]; drawn = l; paint(); label(); timeline();
      due = Math.max(due + 1000 / fps, now - 1000 / fps);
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
function toss() {
  if (playing) return play(false);                         // the eye is later than the video: stop first, then choose the frame
  const f = selected(); decide(f, !f.some(i => s.frames[i].verdict.keep));
}
const back = attempt(async () => { const u = undo.at(-1); if (!u) return; toast(); await u.run(); undo.splice(undo.indexOf(u), 1); refresh(); });
let fading = 0;
function toast(text) {
  clearTimeout(fading); $('toast').hidden = !text; $('toast').firstElementChild.textContent = text || '';
  if (text) fading = setTimeout(() => toast(), 9000);
}
const smaller = () => s.size.aligned && s.size.now.w * s.size.now.h < s.size.aligned.w * s.size.aligned.h * .995;

// ---- settings ------------------------------------------------------------------------------------------------------------------
const trying = () => work.try.running && s && work.try.date === s.date && work.try.frame === s.frames[at].name;
/** This step of the shown frame is about to be made again. */
const waiting = show => trying() && (show === 'processed' || show === 'calibrated' && work.try.stage !== 'finish');
const lacks = i => s.frames[i].verdict.keep && s.frames[i].aligned && !made(i, 'processed', s.keys.new.processed);
const tryHere = attempt(async () => {
  if (playing) play(false);
  if (!lacks(at)) return refresh();
  compare = 'after';
  await call('try', { date: s.date, frame: s.frames[at].name });
  poll();
});
const using = () => ({ imppg: s.looks.imppg.now, pixinsight: s.looks.pixinsight.now });
/** Takes settings into use and shows them on the frame on the screen. */
const newLook = attempt(async (name, args) => {
  if (playing) play(false);
  const old = using();
  hint = null; await change(name, args);
  const now = using();
  if (now.imppg === old.imppg && now.pixinsight === old.pixinsight) {
    if (name === 'reload') hint = { program: args.program, text: 'Read again. Nothing in the file has changed since it was loaded.' };
    return refresh();
  }
  if (old.imppg != null && old.pixinsight != null) undo.push({ text: 'the settings', run: async () => { await change('use', old); await tryHere(); } });
  if (view !== 'calibrated') view = 'processed';
  compare = 'after'; from = null;
  if (!s.frames[at].verdict.keep || !s.frames[at].aligned) at = s.tune_on[0] ?? at;
  await tryHere(); refresh();
});
const choose = attempt(async () => { const file = tauri ? await shell('choose_look') : prompt('Settings file'); if (file) await newLook('look', { file }); });
const base = p => p.split(/[\\/]/).at(-1), folder = p => p.split(/[\\/]/).slice(-3, -1).join('/');
const tune = attempt(async program => {
  if (playing) play(false);
  const f = s.frames[at], look = s.looks[program], own = look.file ? base(look.file) : '';
  const { running, opened } = await shell('tune', { date: s.date, frame: f.name, program });
  hint = { program, text: !opened
    ? `This ${APPS[program]} cannot be given a file. It is started, and the picture of ${time(f.clock)} is shown in ${FILES}: open it with File, Open. Load ${own || 'your settings'} there too, save over that file when you are done, then press Reload.`
    : program === 'imppg'
    ? `${time(f.clock)} is open in ImPPG. ${running ? `It was already running, so load ${own} there first.` : `It has the settings of ${own}.`} Save over that file when you are done, then press Reload.`
    : `${time(f.clock)} is open in PixInsight, sharpened with the settings above. ${look.versions.length ? 'Save the process icon to this file (Process, Process Icons, Save), then press Reload.' : RECIPE}` };
  setTab('look');
});
let watching = false;
async function watch() {                                   // the user's own files: a change is told, and loaded only when they say so
  if (!s || watching || document.hidden || playing) return;
  watching = true;
  try {
    const d = s.date, w = await call('watch', { date: d });
    if (s?.date === d && ['imppg', 'pixinsight'].some(p => s.looks[p].changed !== w[p])) {
      for (const p of ['imppg', 'pixinsight']) { if (w[p] && s.looks[p].changed !== w[p]) hint = null; s.looks[p].changed = w[p]; }
      look();
    }
  } catch { /* the drive may be asleep; the next picture tells */ } finally { watching = false; }
}
setInterval(watch, 2000);

// ---- the header ----------------------------------------------------------------------------------------------------------------
const runsHere = () => work.running && s && work.date === s.date;
function news() {                                          // what is decided but not in the video
  const n = s.next, p = [];
  if (n.sharpening) p.push('new sharpening');
  if (n.colour) p.push('new colour');
  if (n.left_out) p.push(count(n.left_out, 'frame') + ' left out');
  if (n.taken_back) p.push(n.taken_back + ' taken back');
  return p.length ? p.join(', ') : n.stale ? 'some changes' : '';
}
function head() {
  const running = work.running, fresh = s && news();
  document.body.classList.toggle('empty', !s);
  $('day').firstElementChild.textContent = s ? day(s.date, true) : 'Choose a day';
  $('going').hidden = $('stop').hidden = !running; $('next').hidden = running; $('run').hidden = running || !s; $('video').hidden = !s;
  $('stop').disabled = stopping; $('stop').textContent = stopping ? 'Stopping…' : 'Stop';
  if (running) {
    const part = work.part || 0, n = Math.round(part * work.frames);
    $('bar').setAttribute('aria-valuenow', Math.round(part * 100)); $('bar').firstElementChild.style.transform = `scaleX(${part})`;
    const t = [work.step ? `${DOING[work.stage]}${work.stage === 'render' || !work.frames ? '' : ` ${n} of ${work.frames}`}` : `Reading the stacks, ${Math.round(part * 100)} %`];
    if (work.step) t.push(`step ${work.step} of ${work.steps}`);
    if (work.left != null) t.push(`${about(work.left)} left`);
    $('doing').textContent = (s?.date === work.date ? '' : day(work.date) + ': ') + t.join(', ');
  } else if (s) {
    const n = kept().length, stopped = work.stopped && work.date === s.date && fresh && stoppedAt === turn;
    $('next').replaceChildren(...(stopped ? ['Stopped. Finished frames are kept, Update goes on from there. ']
      : !s.video ? ['No video yet. '] : !fresh ? [el('span', { className: 'soft', textContent: `The video is up to date: ${count(n, 'frame')}, ${Math.round(n / s.fps)} s` })]
      : [`Not in the video yet: ${fresh}. `]), ...(s.next.stale ? [el('span', { className: 'soft num', textContent: big(about(s.next.seconds)) })] : []));
    $('next').title = $('next').textContent;
  } else $('next').textContent = '';
  const idle = !s || !s.next.stale;
  $('run').disabled = idle || n2() < 2; $('run').title = idle ? 'Nothing has changed since the video was made' : n2() < 2 ? 'A video needs at least two frames' : '';
  $('run').textContent = s && !s.video ? 'Make video' : 'Update video';
}
const n2 = () => s ? kept().length : 0;

// ---- the picture's bar ---------------------------------------------------------------------------------------------------------
/** How a step of the shown frame stands: words, colour, icon. */
function status(show) {
  const f = s.frames[at], V = s.keys.video, same = [V && f.in_video ? 'as in the video' : 'ready', 'soft', 'check'];
  if (show === 'stack') return ['as recorded', 'soft', 'check'];
  if (!f.verdict.keep) return ['left out', 'coral', 'old'];
  const has = show === 'aligned' ? !!f.aligned : made(at, show, s.keys.new[show]), other = show !== 'aligned' && f[show];
  if (waiting(show)) return show === 'processed' && work.try.stage !== 'finish' ? ['waiting', 'soft', 'wait'] : ['working…', 'blue', 'busy'];
  // a run has the settings it began with; with others chosen since, it does not make this
  const mine = runsHere() && work.stage && work.looks.imppg === s.looks.imppg.now && (show !== 'processed' || work.looks.pixinsight === s.looks.pixinsight.now);
  if (mine) {
    const d = STAGES.indexOf(STAGE_OF[show]) - STAGES.indexOf(work.stage);
    if (d === 0) return [`${Math.round((work.part || 0) * work.frames)} of ${work.frames}`, 'blue', 'busy'];
    if (d > 0 && (!has || work.stage === 'align' || work.stage === 'blink')) return ['waiting', 'soft', 'wait'];
  }
  if (has) return !pending(show) ? same : [f[show] === s.keys.new[show] ? 'new' : 'new, this frame', 'blue', 'new'];
  if (!V || !other && !made(at, show, V[show])) return ['not made yet', 'amber', 'old'];
  if (!pending(show)) return ['other settings', 'amber', 'old'];
  const { sharpening: a, colour: b } = s.next;
  return [!a && !b ? 'old alignment' : show === 'calibrated' || a && b ? 'old settings' : a ? 'old sharpening' : 'old colour', 'amber', 'old'];
}
const steps = Object.fromEntries(VIEWS.map((v, k) => {
  const name = el('span', {}, el('b', { textContent: NAMES[v] })), b = el('button', { onclick: () => look4(v) }, name, el('small', { className: 'num' }));
  if (k) $('steps').append(icon('next'));
  $('steps').append(b); return [v, b];
}));
function tools() {
  for (const v of VIEWS) {
    const b = steps[v], [text, colour, sign] = status(v), state = text + colour;
    b.setAttribute('aria-pressed', v === view);
    if (b.dataset.state === state) continue;
    b.dataset.state = state; b.title = `${TIPS[v]} (${VIEWS.indexOf(v) + 1}): ${text}`;
    b.lastElementChild.textContent = text; b.lastElementChild.className = 'num ' + colour;
    b.firstElementChild.lastElementChild.tagName !== 'B' && b.firstElementChild.lastElementChild.remove();
    b.firstElementChild.append(icon(sign, colour));
    b.setAttribute('aria-label', `${NAMES[v]}, ${text}`);
  }
  $('contrast').hidden = view !== 'aligned' && view !== 'stack'; $('contrast').setAttribute('aria-pressed', contrast);
  $('try').hidden = !(view === 'processed' && lacks(at) || view === 'calibrated' && lacks(at) && !made(at, 'calibrated', s.keys.new.calibrated)) || trying();
  $('compare').hidden = !comparable(at);
  all('#compare button').forEach(b => b.setAttribute('aria-pressed', b.dataset.v === mode()));
  all('#size button').forEach(b => b.setAttribute('aria-pressed', (b.dataset.v === 'full') === zoom));
}
function badge() {
  const f = s.frames[at], b = $('badge'), p = source(at);
  let text = '', colour = '';
  if (trying()) [text, colour] = [work.try.stage === 'finish' ? `Colouring this frame from sharpening ${s.looks.imppg.now}` : 'Step 1 of 2: sharpening this frame, then colouring it', 'blue'];
  else if (!f.verdict.keep) [text, colour] = [f.verdict.by_user ? 'Left out by you' : `Left out: ${cause(f).toLowerCase()}, ${brief(f.verdict.reason)}`, 'coral'];
  else if (p.lost) [text, colour] = [`There is no ${NAMES[view].toLowerCase()} picture of this frame yet. This is the stack.`, 'amber'];
  else if (pending(view)) {
    if (!isNew(at, view)) { const [t] = status(view); [text, colour] = [`${/^old/.test(t) ? big(t) : 'Old settings'}, as in the video`, 'amber']; }
    else if (mode() === 'before') text = 'As in the video';
    else if (mode() === 'after') {
      const names = `Sharpening ${s.looks.imppg.now}` + (view === 'processed' ? `, ${colourName(s.looks.pixinsight.now)}` : '');
      [text, colour] = [names + (f[view] === s.keys.new[view] ? ', not in the video yet' : ', on this frame only'), 'blue'];
    }
  } else if (status(view)[0] === 'other settings') [text, colour] = ['Made with settings that are not in use now', 'amber'];
  b.hidden = !text || playing; b.className = colour;
  if (b.textContent !== text) b.textContent = text;
}

// ---- below the picture ---------------------------------------------------------------------------------------------------------
function label() {
  const f = s.frames[at], sel = selected(), n = sel.length, w = $('say'), t = $('toss');
  $('clock').textContent = time(f.clock);
  let text = `frame ${at + 1} of ${s.frames.length}`, colour = 'soft';
  if (n > 1) [text, colour] = [`${n} frames selected, ${time(s.frames[sel[0]].clock)} to ${time(s.frames[sel.at(-1)].clock)}`, 'blue'];
  else if (!f.verdict.keep) [text, colour] = ['left out', 'coral'];
  else if (isMarked(f)) [text, colour] = [`${f.grade}, still in the video: ${why(f)}`, 'amber'];
  if (n === 1 && s.tune_on.includes(at)) text += ', sharp, good to tune on';
  w.textContent = text; w.className = 'cut ' + colour;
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
  const d = w / n, line = 52, thin = d > 3 ? d - 1 : d * .8, rows = view === 'calibrated' || view === 'processed' ? view : s.next.sharpening ? 'calibrated' : 'processed';
  if (from !== null) { const a = selected(); g.fillStyle = '#3d5874'; g.fillRect(a[0] * d, 0, a.length * d, h); }
  g.font = '11px -apple-system, system-ui, sans-serif'; g.textBaseline = 'bottom';
  let hour = '', last = -99;
  s.frames.forEach((f, i) => {
    const x = i * d;
    if (f.clock.slice(0, 2) !== hour) {
      hour = f.clock.slice(0, 2);
      if (x - last > 40 && x < w - 34) { g.fillStyle = '#ababab'; g.fillText(`${f.clock.slice(0, 2)}:${f.clock.slice(2, 4)}`, x + 1, h); last = x; }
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
  const sign = s.date + s.frames.map(f => +f.verdict.keep + +f.verdict.by_user * 2 + (f.aligned || '').slice(0, 2)).join();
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
            el('img', { src: address(i, small(i), 'thumb'), alt: '', loading: 'lazy', decoding: 'async' }), el('span', { className: 'num', textContent: time(f.clock) }), el('span', { className: 'why soft cut', textContent: why(f) })),
          el('button', { textContent: g.keep ? 'Take back' : 'Leave out', tabIndex: -1, aria: { label: `${g.keep ? 'Take back' : 'Leave out'} ${time(f.clock)}` }, onclick: () => decide([i], g.keep) }));
      })]), !groups.length && el('p', { className: 'soft', textContent: 'Every frame is in the video, and none looked worse than the others.' }));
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
  $('realign').hidden = gain < 1 || !z.aligned || work.running; $('realign').textContent = `Align again for ${gain} % more picture`;
  $('realign').title = 'Makes every frame again, ' + about(s.disk.again);
}

// ---- the looks ------------------------------------------------------------------------------------------------------------------
const curve = p => 'M' + p.map(([x, y]) => `${(4 + x * 152).toFixed(1)} ${(154 - y * 148).toFixed(1)}`).join('L');
function curves(now, old) {
  const v = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), line = (d, o) => { const p = document.createElementNS('http://www.w3.org/2000/svg', 'path'); p.setAttribute('d', curve(d)); p.setAttribute('fill', 'none'); for (const k in o) p.setAttribute(k, o[k]); v.append(p); };
  v.setAttribute('viewBox', '0 0 160 160'); v.setAttribute('role', 'img'); v.setAttribute('aria-label', old ? 'The tone curve, and dashed the one the video has' : 'The tone curve');
  if (old) line(old, { stroke: '#9a9a9a', 'stroke-width': 2, 'stroke-dasharray': '5 5' });
  line(now, { stroke: old ? '#9ccaff' : '#e8e8e8', 'stroke-width': 3 }); return v;
}
function says(p, v) {                                      // how one program's settings stand
  const name = p === 'imppg' ? 'imppg' : 'pixinsight', one = v.versions.find(x => x.number === v.now), here = trying(), inVideo = s.video && v.video === v.now;
  if (here && (p === 'imppg') === (work.try.stage !== 'finish')) return [p === 'imppg' ? 'Sharpening this frame…' : 'Colouring this frame…', 'blue'];
  if (here && p === 'pixinsight') return ['Colours this frame next.', 'blue'];
  if (v.changed) return [`The file changed at ${when(v.changed)}. ` + (one ? `Loaded are the settings from ${when(one.loaded)}.` : 'Its settings are not in use.'), 'blue'];
  if (name === 'pixinsight' && !v.now) return [v.versions.length ? 'The built-in orange. Your settings are kept.' : 'Built-in orange. No PixInsight settings yet.', inVideo || !s.video ? 'soft' : 'blue'];
  if (!one) return ['', 'soft'];
  return [`Loaded at ${when(one.loaded)}. ` + (inVideo ? 'The video has these settings.' : s.video ? 'Not in the video yet.' : ''), inVideo || !s.video ? 'soft' : 'blue'];
}
let looked = '';
function look() {
  const changed = s.looks.imppg.changed || s.looks.pixinsight.changed, isNewLook = s.next.sharpening || s.next.colour;
  $('look-note').textContent = changed ? 'file changed' : isNewLook ? 'new' : ''; $('look-note').className = 'blue';
  $('revert-line').hidden = !isNewLook || s.looks.imppg.video == null || s.looks.pixinsight.video == null;
  const sign = JSON.stringify([s.date, s.looks, s.next.sharpening, s.next.colour, s.tune_on, hint, trying() && work.try.stage, trying(), tab, new Date().toDateString()]);
  all('#best button').forEach(b => b.setAttribute('aria-current', +b.dataset.frame === at));
  if (sign === looked) return;
  looked = sign;
  refill($('best'), ...s.tune_on.map(i => el('button', { data: { id: 'best' + i, frame: i }, aria: { current: i === at }, onclick: () => go(i) },
    el('img', { src: address(i, small(i), 'thumb'), alt: '' }), el('span', { className: 'num', textContent: time(s.frames[i].clock) }))));
  for (const box of all('.program')) {
    const p = box.dataset.program, v = s.looks[p], app = APPS[p], [text, colour] = says(p, v), sharp = p === 'imppg', diff = sharp ? s.next.sharpening : s.next.colour;
    const parts = [el('div', { className: 'name' }, el('h2', { id: 'h-' + p, textContent: sharp ? 'Sharpening' : 'Colour' }), el('span', { className: 'soft', textContent: app }))];
    const own = v.file && (sharp || v.versions.length);
    if (own) parts.push(el('div', { className: 'file' }, el('div', { className: 'cut', title: v.file }, el('b', { textContent: base(v.file) }), ' ', el('span', { className: 'soft', textContent: folder(v.file) })),
      el('button', { className: 'flat', textContent: 'Show', title: `Show the file in ${FILES}`, data: { id: p + 'show' }, onclick: attempt(() => shell('reveal', { date: s.date, what: p })) }),
      el('button', { className: 'flat', textContent: 'Choose…', data: { id: p + 'choose' }, onclick: choose })));
    // every version that was loaded: the newest ones as buttons, the older ones in a menu
    const versions = [...(sharp ? [] : [{ number: 0 }]), ...v.versions];
    if (versions.length > 1) {
      const few = versions.length > 4 ? [...new Set([...versions.filter(x => x.number === v.video || x.number === v.now), ...versions.slice(-3)])].slice(-4).sort((a, b) => a.number - b.number) : versions;
      const note = x => s.video && x.number === v.video ? 'in the video' : x.loaded ? when(x.loaded) : '', pick = n => newLook('use', { [p]: n });
      const rest = versions.filter(x => !few.includes(x)), full = x => x.number ? `${x.number}, loaded ${when(x.loaded, true)}${x.icon ? `, icon ${x.icon}` : ''}` : 'The built-in orange';
      parts.push(el('div', { className: 'versions' }, el('div', { className: 'seg', role: 'group', aria: { label: `${sharp ? 'Sharpening' : 'Colour'} used` } },
        ...few.map(x => el('button', { aria: { pressed: x.number === v.now }, title: full(x), data: { id: p + 'v' + x.number }, onclick: () => pick(x.number) }, (x.number || 'Built-in') + ' ', el('small', { textContent: note(x) })))),
        rest.length > 0 && el('select', { aria: { label: 'Older settings' }, data: { id: p + 'older' }, onchange: e => pick(+e.target.value) }, el('option', { textContent: 'Older', value: '', selected: true, disabled: true }), ...rest.reverse().map(x => el('option', { value: x.number, textContent: full(x) })))));
    }
    if (text) parts.push(el('p', { className: colour, role: 'status', textContent: text }));
    const there = s.looks[p + '_there'];
    parts.push(el('div', { className: 'do' },
      own ? el('button', { className: v.changed ? 'pri' : '', title: 'Loads the file and tries it on this frame (R)', data: { id: p + 'reload' }, onclick: () => newLook('reload', { program: p }) }, icon('reload'), 'Reload')
        : el('button', { textContent: 'Choose a file…', data: { id: p + 'choose' }, onclick: choose }),
      el('button', { textContent: `Open in ${app}`, disabled: !there, title: there ? `Opens this frame to tune on it (${sharp ? 'I' : 'P'})` : `${app} was not found on this computer`, data: { id: p + 'open' }, onclick: () => tune(p) })));
    if (hint?.program === p) parts.push(el('p', { className: 'hint', role: 'status', textContent: hint.text }));
    else if (!sharp && !v.versions.length) parts.push(el('p', { className: 'hint', textContent: RECIPE }));
    if (sharp && v.settings) {
      const old = diff && v.settings_of_video, was = new Map(old?.values);
      parts.push(el('div', { className: 'values' }, el('dl', { className: 'num' }, ...[...v.settings.values, ...[...was.keys()].filter(k => !v.settings.values.some(x => x[0] === k)).map(k => [k, 'none'])].flatMap(([k, x]) => {
        const o = old && was.get(k) !== x ? was.get(k) ?? 'none' : null;
        return [el('dt', { textContent: k }), el('dd', {}, o != null && el('span', { textContent: o + ' → ' }), el('b', { className: o != null ? 'blue' : '', style: 'font-weight:400', textContent: x }))];
      })), v.settings.curve.length && curves(v.settings.curve, old && JSON.stringify(old.curve) !== JSON.stringify(v.settings.curve) ? old.curve : null)));
    }
    if (!sharp && v.versions.length) {
      if (v.icons.length > 1) parts.push(el('label', { className: 'icon' }, el('span', { className: 'soft', textContent: 'Icon' }), el('select', { data: { id: p + 'icon' }, onchange: e => newLook('reload', { program: p, icon: e.target.value }) },
        !v.icon && el('option', { textContent: 'Choose one', selected: true, disabled: true }), ...v.icons.map(i => el('option', { textContent: i.name, value: i.name, selected: i.name === v.icon })))));
      const i = v.icons.find(i => i.name === v.icon);
      if (i) parts.push(el('div', { className: 'values' }, el('dl', {}, el('dt', { textContent: i.processes.length > 1 ? 'Processes' : 'Process' }), el('dd', { textContent: i.processes.join(', ') }))));
    }
    refill(box, ...parts);
  }
}
function setTab(t) {
  tab = localStorage.tab = t;
  for (const x of ['frames', 'look']) { $('tab-' + x).setAttribute('aria-selected', x === t); $('tab-' + x).tabIndex = x === t ? 0 : -1; $(x).hidden = x !== t; }
  if (s) { current = null; list(); look(); }
}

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
  return days.map(d => el('button', { className: 'row dayrow', aria: { current: d.date === here }, disabled: !d.session && work.running, title: !d.session && work.running ? 'One video at a time: wait, or stop the present one' : '', onclick: () => pick(d) },
    el('span', { textContent: day(d.date, d.date.slice(0, 4) !== new Date().getFullYear() + '') }), el('span', { className: 'soft num', textContent: count(d.stacks, 'stack') }),
    el('span', { className: d.session ? 'soft num' : 'blue', textContent: d.video ? 'video ' + when(d.video) : d.session ? 'no video yet' : 'Make video' })));
}
const pickDay = attempt(async d => { shut(); if (d.session) await open(d.date); else { blank(); await run(d.date); } });
menu($('day'), $('day-menu'), async () => {
  const rows = await dayRows(pickDay);
  $('days').replaceChildren(...(rows.length ? rows : [el('p', { className: 'soft', style: 'padding:4px 10px 8px', textContent: 'No connected drive has stacks. Connect the one SkyCtl records on.' })]));
  disk();
});
function disk() {
  $('disk').hidden = !s; if (!s) return;
  const all = s.disk.stages.reduce((a, d) => a + d.bytes, 0), can = s.disk.stages.filter(d => d.stage !== 'finish').reduce((a, d) => a + d.bytes, 0), rest = all - can + s.disk.videos;
  const text = `This day uses ${gb(all + s.disk.videos)}. The videos and finished pictures are ${gb(rest)} of it.`;
  const free = attempt(async () => { asking = false; await change('drop', { stages: ['blink', 'align', 'calibrate'] }); edition++; disk(); });
  refill($('disk'), el('div', {}, el('p', { textContent: text }), can > 0 && !asking && el('button', { textContent: `Free ${gb(can)}…`, disabled: work.running, title: work.running ? 'The video that is being made needs these files' : '', onclick: () => { asking = true; disk(); } })),
    can > 0 && el('p', { className: 'soft', textContent: `Tuning needs these files. They can be made again from the stacks, which takes ${about(s.disk.again)}. Space is free once the ${BIN} is emptied.` }),
    can > 0 && asking && el('div', {}, el('button', { className: 'pri', textContent: `Move ${gb(can)} to the ${BIN}`, onclick: free }), el('button', { textContent: 'Keep them', onclick: () => { asking = false; disk(); } })));
}
menu($('video'), $('video-menu'), () => {
  const v = s.video, box = $('video-menu'), fresh = !s.next.stale, p = box.querySelector('p');
  p.textContent = v ? `Made ${when(v.at, true)}` + (fresh ? ', up to date.' : '. Your latest changes are not in it.') : 'There is no video yet.'; p.className = v && !fresh ? 'amber' : 'soft';
  const [small, full, show] = box.querySelectorAll('button');
  small.disabled = show.disabled = !v; full.disabled = !v?.full;
  small.lastElementChild.textContent = v ? mb(v.small) : ''; full.lastElementChild.textContent = v?.full ? mb(v.full) : '';
  full.firstElementChild.textContent = 'Play in full size' + (s.size.aligned ? `, ${pixels(s.size.aligned)}` : '');
});
all('#video-menu button').forEach(b => (b.onclick = attempt(async () => {
  shut(true); await (b.dataset.do === 'show' ? shell('reveal', { date: s.date, what: 'video' }) : shell('open_video', { date: s.date, full: b.dataset.do === 'full' }));
})));
menu($('keys'), $('keys-menu'));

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
  const { stacks, sessions, imppg, pixinsight, ffmpeg } = set, setup = sessions.state === 'unset';
  const ask = (key, what, title) => el('button', { textContent: 'Choose…', aria: { label: title }, data: { id: 'set ' + key }, onclick: async () => { const p = await pickPath(what, title); if (p) await put(key, p); } });
  const clear = (key, text) => el('button', { textContent: text, data: { id: 'clear ' + key }, onclick: () => put(key, null) });
  const help = () => el('button', { textContent: 'How to get it', data: { id: 'help' }, onclick: attempt(() => shell('open_help')) });
  const path = (p, more) => el('p', { className: 'path' }, p, more && el('span', { className: 'soft num', textContent: ' ' + more }));
  const row = (good, title, use, lines, ...buttons) => el('div', { className: 'set' }, icon(good ? 'check' : 'old', good ? 'soft' : 'amber'),
    el('div', {}, el('h2', {}, title, el('span', { className: 'soft', textContent: use })), ...lines), el('div', { className: 'do' }, ...buttons.filter(Boolean)));
  const say = (text, colour = 'soft') => el('p', { className: colour, textContent: text });
  const there = stacks.found.filter(f => f.there);
  const program = (key, v, name, title, use, bad) => row(v.state === 'ok', title, use, [v.path && path(v.path), ...bad], ask(key, 'program', `Choose ${name}`), v.chosen && clear(key, 'Find it again'), v.state !== 'ok' && key === 'imppg' && help());
  refill($('set-rows'),
    row(there.length, 'Stacks', ', recorded by SkyCtl', [...there.map(f => path(f.path, f.days ? `${count(f.days, 'day')}, the last ${day(f.last)}` : 'no solar days')),
      stacks.chosen ? !there.length && say(`${stacks.chosen} is not there now. Connect its drive, or choose another folder.`, 'amber')
        : there.length ? say('Every connected drive with a folder “skyctl” or “rustflare” is looked at. A day on two of them is taken from the one with more stacks.')
          : say('No connected drive has them. Connect the one SkyCtl records on, or choose the folder with “stacks” in it.', 'amber')].filter(Boolean),
      ask('source', 'folder', 'Choose SkyCtl’s data folder'), stacks.chosen && clear('source', 'Look at all drives')),
    row(sessions.state === 'ok', 'Videos and working files', '', [sessions.path && path(sessions.path, sessions.free != null ? `${size(sessions.free)} free` : ''),
      { ok: say('One folder for each day. A day of 400 stacks takes about 10 GB, most of which can be freed afterwards.'), unset: say('Choose a folder. A day of 400 stacks takes about 10 GB, so an external drive is best.', 'amber'),
        offline: say('Its drive is not connected.', 'amber'), internal: say('This is on the computer’s own disk, which a few days would fill (10 GB each). Choose an external drive, or allow it.', 'amber') }[sessions.state]].filter(Boolean),
      ask('sessions', 'folder', 'Choose where the videos and working files go'), sessions.state === 'internal' && el('button', { textContent: 'Use it anyway', data: { id: 'internal' }, onclick: () => put('allow_internal_disk', true) })),
    program('imppg', imppg, 'ImPPG', 'ImPPG', ', sharpens the frames', { ok: [], missing: [say('It was not found, and no video can be made without it.', 'amber')], old: [say('This version only works with its window open. SunLapse needs one that has “--run-script”.', 'amber')] }[imppg.state]),
    program('pixinsight', pixinsight, 'PixInsight', 'PixInsight', ', colours them', pixinsight.state === 'ok' ? [] : [say('It was not found. Until it is, the videos get a built-in orange.', 'amber')]),
    ffmpeg.own ? row(true, 'ffmpeg', ', makes the video file', [say('Comes with SunLapse.')])
      : program('ffmpeg', ffmpeg, 'ffmpeg', 'ffmpeg', ', makes the video file', ffmpeg.state === 'ok' ? [] : [say('It was not found, and no video can be made without it.', 'amber')]));
  $('set-title').textContent = setup ? 'Set up SunLapse' : 'Settings';
  $('set-text').textContent = setup ? 'It needs a folder for the videos, and the programs that make them.' : ''; $('set-text').hidden = !setup;
  $('set-end').firstElementChild.textContent = `Kept in ${set.file}`; $('set-end').firstElementChild.title = set.file;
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
$('key-undo').textContent = CMD + '+Z'; $('key-settings').textContent = CMD + '+,';

// ---- the whole window ----------------------------------------------------------------------------------------------------------
function refresh() {
  head(); if (!s) return;
  $('undo').disabled = !undo.length; $('undo').title = undo.length ? `Undo: ${undo.at(-1).text} (${CMD}+Z)` : 'Nothing to undo';
  tools(); badge(); label(); timeline(); if (!playing) { list(); look(); show(); }
}
function take(v) {                                         // a new state of the same session, or another session
  s = v; also = new Map(Object.entries(v.also).map(([k, l]) => [k, new Set(l)]));
  at = Math.min(at, s.frames.length - 1);
  if (from !== null) from = Math.min(from, s.frames.length - 1);
  const h = s.frames.map(f => f.sharp).sort((a, b) => a - b); top95 = h[Math.floor(h.length * .95)] || 1;
  refresh();
}
function blank() { if (playing) play(false); s = null; undo = []; head(); starts(); }
async function starts() {                                  // the window before a day is chosen, or while its stacks are read
  const text = $('start-text');
  if (work.running) { text.textContent = `The stacks of ${day(work.date)} are being read. The day opens here as soon as they are.`; $('start-days').replaceChildren(); $('start-settings').hidden = true; return; }
  text.textContent = 'The days that SkyCtl recorded, on the drives that are connected now.';
  const rows = await dayRows(pickDay).catch(e => { fail(e); return []; });
  if (s || work.running) return;
  const c = await call('settings').catch(() => null);
  if (s || work.running) return;
  $('start-settings').hidden = !c || c.ready && rows.length > 0;
  if (c?.sessions.state === 'unset') text.textContent = 'First choose where the videos and their files go.';
  else if (c && !c.ready) text.textContent = 'Something is missing before a video can be made. The settings show what.';
  else if (!rows.length) text.textContent = 'No connected drive has stacks. Connect the one SkyCtl records on, then open this list again above, or choose its folder in the settings.';
  $('start-days').replaceChildren(...rows);
}
async function open(date) {
  if (playing) play(false);
  const v = await call('session', { date });
  undo = []; from = null; asking = false; hint = null; edition++; compare = 'after'; drawn = null; looked = listed = ''; turn++; toast();
  for (const c of Object.values(caches)) c.blobs.clear();
  view = v.frames.some(f => f.processed) ? 'processed' : v.frames.some(f => f.aligned) ? 'aligned' : 'stack';
  at = Math.max(0, v.frames.findIndex(f => f.verdict.keep));
  take(v); fill();
}

// ---- running --------------------------------------------------------------------------------------------------------------------
let stopping = false, stoppedAt = -1, timer = 0, refreshed = 0;
const run = attempt(async (date, start) => { if (playing) play(false); hint = null; await call('run', { date, from: start }); await poll(); if (!s) starts(); });
async function poll() {
  clearTimeout(timer);
  let w; try { w = await call('work'); } catch (e) { return fail(e); }
  const ended = w.runs !== work.runs && !w.running, tried = w.try.tries !== work.try.tries && !w.try.running, was = work;
  work = w;
  if (ended) {
    stopping = false; stoppedAt = turn; edition++;       // the note about it stays until something else is changed
    if (!s) await (w.steps ? open(w.date) : starts());
    else if (s.date === w.date) { await reload().catch(fail); fill(); }
    const plain = w.notes.find(n => n.includes('the built-in colouring'));
    if (w.error) fail(w.error); else if (plain) fail(`The PixInsight settings could not be used. ${big(plain)}.`);
  } else if (tried) { await reload().catch(fail); if (w.try.error && w.try.error !== 'stopped') fail(w.try.error); }
  else if (w.running && !s && w.steps) await open(w.date).catch(fail);
  else if (runsHere() && !playing && (was.stage !== w.stage || performance.now() - refreshed > 4000)) { refreshed = performance.now(); await reload().catch(() => {}); }
  head(); if (s && !playing) { tools(); badge(); look(); if (drawn) paint(); }
  if (w.running || w.try.running) timer = setTimeout(poll, 250);
}

// ---- what the user does -----------------------------------------------------------------------------------------------------------
function look4(v) { if (v === view) return; const p = playing; view = v; if (v === 'calibrated' || v === 'processed') contrast = false; refresh(); if (p) play(true); else fill(); }
function setZoom(on, e) {
  if (on && e && drawn) { const b = $('picture').getBoundingClientRect(), [x, y, w, h] = place(drawn); centre = [clamp((e.clientX - b.left - x) / w, 0, 1), clamp((e.clientY - b.top - y) / h, 0, 1)]; }
  zoom = on; tools(); if (playing) play(true); else { paint(); show(); }
}
const setCompare = c => { compare = c; tools(); badge(); show(); };
function hold(on) { if (holding === on) return; holding = on; if (s && comparable(at)) { tools(); badge(); show(); } }
$('contrast').onclick = () => { contrast = !contrast; refresh(); fill(); };
$('try').onclick = tryHere;
all('#compare button').forEach(b => (b.onclick = () => setCompare(b.dataset.v)));
all('#size button').forEach(b => (b.onclick = () => setZoom(b.dataset.v === 'full')));
$('play').onclick = () => play(!playing);
$('toss').onclick = toss; $('undo').onclick = $('toast').lastElementChild.onclick = back;
$('unselect').onclick = () => { from = null; refresh(); };
$('run').onclick = () => run(s.date); $('realign').onclick = () => run(s.date, 'align');
$('stop').onclick = attempt(async () => { stopping = true; head(); await call('stop'); });
$('revert').onclick = () => newLook('use', { imppg: s.looks.imppg.video, pixinsight: s.looks.pixinsight.video });
$('error').lastElementChild.onclick = () => ($('error').hidden = true);
for (const f of [3, 6, 12, 24]) $('speeds').append(el('button', { textContent: f, title: `${f} frames per second`, aria: { pressed: f === fps }, onclick: () => { fps = localStorage.fps = f; all('#speeds button').forEach(b => b.setAttribute('aria-pressed', +b.textContent === f)); } }));
const problems = () => s.frames.flatMap((f, i) => isMarked(f) || !f.verdict.keep && !f.verdict.by_user ? [i] : []);
function nextOf(l, back) { if (l.length) go(back ? l.filter(i => i < at).at(-1) ?? l.at(-1) : l.find(i => i > at) ?? l[0]); }
$('problem').onclick = () => nextOf(problems()); $('prev').onclick = () => nextOf(problems(), true);
$('tab-frames').onclick = () => setTab('frames'); $('tab-look').onclick = () => setTab('look');
$('tabs').onkeydown = e => { if (/^Arrow(Left|Right)$/.test(e.key)) { e.preventDefault(); e.stopPropagation(); setTab(tab === 'look' ? 'frames' : 'look'); $('tab-' + tab).focus(); } };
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
  const [x, y, w, h] = grab, half = [pic.clientWidth / 2 / w, pic.clientHeight / 2 / h];
  centre = [(x - e.clientX) / w, (y - e.clientY) / h].map((c, i) => half[i] >= .5 ? .5 : clamp(c, half[i], 1 - half[i])); if (!playing) paint();
};
pic.onpointerup = pic.onpointercancel = () => (grab = null); pic.onpointerleave = () => (pic.last = null);
pic.ondblclick = e => setZoom(!zoom, e);
const line = $('split').querySelector('input');
const setSplit = x => { splitAt = clamp(x, .02, .98); line.value = splitAt * 100; $('split').style.setProperty('--x', splitAt * 100 + '%'); paint(); };
line.onpointerdown = e => { e.preventDefault(); line.focus({ preventScroll: true }); line.setPointerCapture(e.pointerId); const b = pic.getBoundingClientRect(); line.onpointermove = m => setSplit((m.clientX - b.left) / b.width); };
line.onpointerup = line.onpointercancel = () => (line.onpointermove = null); line.oninput = () => setSplit(line.value / 100);
// a click leaves the keys with the window: Space plays, it does not press the last button again
addEventListener('click', e => { const b = e.target.closest?.('button'); if (e.detail && b && document.activeElement === b) b.blur(); });
addEventListener('focus', watch); addEventListener('blur', () => hold(false));
addEventListener('keyup', e => { if (e.key.toLowerCase() === 'b') hold(false); });
addEventListener('keydown', e => {
  const key = e.key.toLowerCase(), on = e.target, typing = on.tagName === 'SELECT' || on.tagName === 'INPUT' && on !== line;
  if ($('settings').open) return;
  if ((e.metaKey || e.ctrlKey) && key === ',') { e.preventDefault(); return settings(); }
  if (key === 'escape') { if (opened) shut(true); else if (!$('error').hidden) $('error').hidden = true; else if (s) { from = null; toast(); refresh(); } return; }
  if (!s || typing) return;
  if ((e.metaKey || e.ctrlKey) && key === 'z') { e.preventDefault(); return back(); }
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (on === line && /^(arrow|home|end|page)/.test(key)) return;
  if (opened?.[1].contains(on) && /^arrow(up|down)$/.test(key)) {
    const b = [...opened[1].querySelectorAll('button:not(:disabled)')]; e.preventDefault(); return b[(b.indexOf(on) + (key === 'arrowup' ? -1 : 1) + b.length) % b.length]?.focus();
  }
  const last = s.frames.length - 1, moves = { arrowleft: at - 1, arrowright: at + 1, pageup: at - 10, pagedown: at + 10, home: 0, end: last };
  if (key in moves) go(moves[key], e.shiftKey);
  else if (key === ' ') { if (on.tagName === 'BUTTON' && on.id !== 'play') return; if (!e.repeat) play(!playing); }
  else if (key === 'x' || key === 'delete' || key === 'backspace') { if (!e.repeat) toss(); }
  else if (key === 'n') nextOf(problems(), e.shiftKey);
  else if (key === 's') nextOf([...s.tune_on].sort((a, b) => a - b), e.shiftKey);
  else if (key === 'c') { if (!$('contrast').hidden) $('contrast').click(); }
  else if (key === 'z') setZoom(!zoom, pic.last);
  else if (key === 'b') hold(true);
  else if (key === 't') tryHere();
  else if (key === 'r') { const p = ['imppg', 'pixinsight'].find(p => s.looks[p].changed); if (p) newLook('reload', { program: p }); }
  else if (key === 'i') tune('imppg'); else if (key === 'p') tune('pixinsight');
  else if (key >= '1' && key <= '4') look4(VIEWS[key - 1]);
  else return;
  e.preventDefault();
});
new ResizeObserver(() => { if (s) { paint(); timeline(); current = null; list(); } }).observe($('viewer'));
setTab(tab);
async function begin(first) {                                   // the latest day, or what is needed before there is one
  try {
    const l = await call('sessions');
    if (l.days.length) return await open(l.days[0]);
    blank(); if (first && !(await call('settings')).ready) await settings();
  } catch (e) { blank(); fail(e); }
}
begin(true).then(poll);
