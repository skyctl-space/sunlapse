'use strict';
// What every part of the window needs: its state, the calls to the Rust side, words, and small helpers.
// All decisions are made and kept by the Rust side; the window only shows them and sends what the user wants.
const $ = id => document.getElementById(id), all = q => [...document.querySelectorAll(q)];
const tauri = window.__TAURI__;
const MAC = /Mac/.test(navigator.platform), WIN = /^Win/.test(navigator.platform), CMD = MAC ? 'Cmd' : 'Ctrl';
const FILES = MAC ? 'Finder' : WIN ? 'Explorer' : 'the file manager', BIN = WIN ? 'Recycle Bin' : 'Trash';
const calm = matchMedia('(prefers-reduced-motion: reduce)'); // nothing moves by itself then

// ---- the state of the window -----------------------------------------------------------------------------------------------------
let s = null;            // the day as the Rust side describes it, or null while there is only the list of days
let at = 0;              // the frame shown
let from = null;         // the other end of the selection, or null
let tab = 'frames';      // the station: stacks, frames, look, video, done
let playing = false;
let look = null;         // the adjustments as they are in the panel: {sharpening, color, start}
let wants = { copies: [], files: null }; // the copies and files as they are in the panel
let mem = {};            // what is remembered until the next time: see keep()
let undo = [];           // {text, run}, the latest last
let work = { running: false, runs: 0 };
let turn = 0;            // counts changes, so that an answer from before a change is not taken for the present state
let edition = 0;         // changes when pictures may have been made again with the same settings

// ---- talking to the Rust side ----------------------------------------------------------------------------------------------------
async function call(name, args = {}) {
  if (tauri) return tauri.core.invoke('call', { name, args });
  const r = await fetch('/call/' + name, { method: 'POST', body: JSON.stringify(args) });
  if (!r.ok) throw await r.text();
  return r.json();
}
function shell(name, args) { if (!tauri) throw 'Only the app can do this'; return tauri.core.invoke(name, args); }
const pictures = tauri ? tauri.core.convertFileSrc('', 'frame') : '/frame/';
const wordsOf = e => { const t = String(e?.message || e); return big(t) + (/[.?!]$/.test(t) ? '' : '.'); };
function fail(e) { $('error').hidden = false; $('error').firstElementChild.textContent = wordsOf(e); }
const attempt = f => async (...a) => { try { $('error').hidden = true; return await f(...a); } catch (e) { fail(e); } };
async function change(name, args) { turn++; const v = await call(name, { date: s.date, ...args }); turn++; take(v); return v; }
async function reload() {
  if (!s) return;
  const mine = turn, v = await call('session', { date: s.date });
  if (mine === turn && s && v.date === s.date) take(v);
}

/** Remembers something for the next time the window opens. */
const toKeep = {}; let keeper = 0;
function keep(key, value) {
  mem[key] = toKeep[key] = value; clearTimeout(keeper);
  keeper = setTimeout(async () => { const changes = { ...toKeep }; for (const k in changes) delete toKeep[k]; await call('remember', { changes }).catch(() => {}); }, 250);
}

// ---- words -----------------------------------------------------------------------------------------------------------------------
const time = c => c.length === 6 ? `${c.slice(0, 2)}:${c.slice(2, 4)}:${c.slice(4)}` : `No. ${c}`; // pictures without times are numbered
const short = c => c.length === 6 ? `${c.slice(0, 2)}:${c.slice(2, 4)}` : `No. ${c}`;
const count = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const listed = a => a.length < 2 ? a.join('') : `${a.slice(0, -1).join(', ')} and ${a.at(-1)}`;
const big = t => t ? t[0].toUpperCase() + t.slice(1) : '';
const lower = t => t ? t[0].toLowerCase() + t.slice(1) : '';
const nameOf = path => path.split(/[\\/]/).pop();
const isDate = d => /^\d{4}-\d\d-\d\d$/.test(d);
const day = d => new Date(d + 'T12:00').toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });
const shortDay = d => isDate(d) ? new Date(d + 'T12:00').toLocaleDateString('en-GB', { day: 'numeric', month: 'short' }) : d;
function when(t, words) {
  const d = new Date(t * 1000), hm = d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  if (d.toDateString() === new Date().toDateString()) return words ? `today at ${hm}` : hm;
  return d.toLocaleDateString('en-GB', { day: 'numeric', month: words ? 'long' : 'short' }) + (words ? ' at ' : ' ') + hm;
}
/** A length of time as one says it: a few seconds, 45 s, 3½ min. */
function lasting(t) {
  if (t < 8) return 'a few seconds';
  if (t < 57) return `${Math.max(10, Math.round(t / 5) * 5)} s`;
  if (t >= 5700) return `${(t / 3600).toFixed(1)} hours`;
  if (t >= 570) return `${Math.round(t / 60)} min`;
  const half = Math.round(t / 30), whole = half >> 1; return `${whole || ''}${half & 1 ? '½' : ''} min`;
}
const about = t => t < 8 ? 'a few seconds' : `about ${lasting(t)}`;
/** The same where there is less room. */
const seconds = t => t < 1.5 ? '1 s' : t < 8 ? `${Math.round(t)} s` : lasting(t);
/** The length of a video. */
const lengthOf = t => `${t < 9.95 ? +t.toFixed(1) : Math.round(t)} s`;
// a number and its unit are never on two lines
const bytes = b => (b >= 1e12 ? `${(b / 1e12).toFixed(1)} TB` : b >= 1e11 ? `${Math.round(b / 1e9)} GB` : b >= 9.5e8 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${Math.round(b / 1e6)} MB` : 'less than 1 MB').replace(/ (?=.B$)/, '\u00a0');
const sized = (w, h) => `${w}\u00a0×\u00a0${h}`, pixels = z => sized(Math.floor(z.w), Math.floor(z.h));
/** What one picture of the day is made from: a stack, or a video that is not stacked yet. */
const word = () => s.videos?.new ? 'video' : 'frame';

// ---- small helpers ---------------------------------------------------------------------------------------------------------------
function el(tag, props = {}, ...kids) {
  const { data, aria, ...rest } = props, e = Object.assign(document.createElement(tag), rest);
  for (const k in data) e.dataset[k] = data[k];
  for (const k in aria) e.setAttribute('aria-' + k, aria[k]);
  e.append(...kids.flat(9).filter(k => k != null && k !== false)); return e;
}
function icon(name, cls = '') {
  const v = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  v.setAttribute('class', 'i ' + cls); v.setAttribute('aria-hidden', 'true'); u.setAttribute('href', '#i-' + name); v.append(u); return v;
}
const text = (t, cls = '') => el('p', { className: cls, textContent: t });
/** Puts new content in a box without losing the place of the keyboard. */
function refill(box, ...kids) {
  const id = box.contains(document.activeElement) ? document.activeElement.dataset.id : null, y = box.scrollTop;
  box.replaceChildren(...kids.flat(9).filter(Boolean)); box.scrollTop = y;
  if (id) [...box.querySelectorAll('[data-id]')].find(b => b.dataset.id === id)?.focus({ preventScroll: true });
}
/** Gives the keyboard a place, when the one it had is gone. After a click it is only where the Tab key goes on from. */
function land(e) { e?.focus({ preventScroll: true }); if (mouse) e?.blur(); }
const named = id => all('[data-id]').find(e => e.dataset.id === id);
/** The same, but only if what it shows is other than before. */
function fillIn(box, sign, make) { if (box.dataset.sign === sign) return; box.dataset.sign = sign; refill(box, make()); }
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const sleep = ms => new Promise(r => setTimeout(r, ms));
const copyOf = x => JSON.parse(JSON.stringify(x ?? null));
/** A copy of adjustments with the numbers as the Rust side has them, in 32 bits (1.7 is 1.7000000476837158 there), so that both can be compared. */
const exact = x => JSON.parse(JSON.stringify(x ?? null), (_, v) => typeof v === 'number' ? Math.fround(v) : v);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
/** Runs one at a time, and of those that come meanwhile only the last. */
function latest(f) { let on = false, next = null; return async (...a) => { next = a; if (on) return; on = true; while (next) { const n = next; next = null; try { await f(...n); } catch { /* the next one tells */ } } on = false; }; }
function drop(m, n, end = () => {}) { while (m.size > n) { const [k, v] = m.entries().next().value; m.delete(k); end(v); } }
const pickPath = (what, title) => tauri ? shell('choose_path', { what, title }) : prompt(title);

// ---- a question or a hint over the window ------------------------------------------------------------------------------------------
/** Opens a small window. Each button is [text, what it does, more]; what it does may return true to leave it open. */
function sheet(title, body, buttons = [['Close', null, { className: 'pri' }]], cls = '') {
  const d = $('sheet'); d.className = cls; $('sheet-title').textContent = title; $('sheet-error').hidden = true;
  $('sheet-body').replaceChildren(...body.flat(9).filter(Boolean));
  d.querySelector('.ends').replaceChildren(...buttons.map(([textContent, run, more]) => el('button', { ...more, onclick: async () => {
    try { $('sheet-error').hidden = true; if (!run || !await run()) shut(); } catch (e) { $('sheet-error').textContent = wordsOf(e); $('sheet-error').hidden = false; }
  } }, el('span', { className: 'cut', textContent }))));
  if (!d.open) d.showModal();
  (d.querySelector('[autofocus]') ?? d.querySelector('.ends .pri') ?? d.querySelector('button'))?.focus({ preventScroll: true });
}
const shut = () => $('sheet').open && $('sheet').close();
const isOpen = () => all('dialog[open]').at(-1);
for (const d of all('dialog')) d.addEventListener('pointerdown', e => { // a click beside it closes it
  const b = d.getBoundingClientRect(); if (e.target === d && d.id !== 'update-box' && (e.clientX < b.left || e.clientX > b.right || e.clientY < b.top || e.clientY > b.bottom)) d.close();
});
addEventListener('keydown', e => {                         // Tab stays in it
  const d = e.key === 'Tab' && isOpen(); if (!d) return;
  const f = [...d.querySelectorAll('button, input, select, summary, [tabindex="0"]')].filter(x => !x.disabled && x.getClientRects().length), i = f.indexOf(document.activeElement);
  e.preventDefault(); f[(i + (e.shiftKey ? i < 0 ? 0 : -1 : 1) + f.length) % f.length]?.focus();
}, true);
