'use strict';
// The window as a whole: what a new state of the day changes, the keys, and how it begins.

// ---- a new state -------------------------------------------------------------------------------------------------------------------
/** Takes a day as the Rust side describes it now. What is still being changed in the panel stays. */
function take(v) {
  const here = s?.date === v.date ? s.frames[at]?.name : null, other = here && v.frames[at]?.name !== here ? v.frames.findIndex(f => f.name === here) : -1;
  if (other >= 0) { at = other; from = null; }             // in another order, it is still the same frame
  s = v; saved = lookOf(v); if (!unsaved) look = exact(saved); if (!loose) wants = wantsOf(v);
  if (!laying) laid = copyOf(v.overlay?.laid); disc = v.overlay?.disc ?? null;
  film = exact({ sharpening: v.looks.sharpening.of_video ?? v.looks.sharpening.settings, color: v.looks.color.of_video ?? v.looks.color.settings });
  also = new Map(Object.entries(v.also).map(([k, l]) => [k, new Set(l)])); broken.clear();
  const last = s.frames.length - 1; at = Math.min(at, last); if (from !== null) from = Math.min(from, last);
  // the sharpness is told compared with the best ones of the same kind: the noise of a rough picture looks like detail
  const best = rough => { const h = s.frames.filter(f => !!f.rough === rough).map(f => f.sharp).sort((a, b) => a - b); return h[Math.floor(h.length * .95)] || 1; }, [fine, coarse] = [best(false), best(true)];
  for (const f of s.frames) f.sharp /= f.rough ? coarse : fine;
}
function bar() {
  $('to-days').hidden = !s && !opening;
  const d = s ?? days?.find(d => d.date === opening?.date), t = d ? [titleOf(d), isDated(d) && day(d.day), span(d), ownName(d)].filter(Boolean) : [opening ? theDay(opening.date) : 'SunLapse'];
  fillIn($('title'), t.join(), () => t.map((x, i) => el(i ? 'span' : 'b', { className: i ? 'soft cut' : 'cut', textContent: x })));
}
/** Shows everything as it is now. While it plays, the picture and the panel look after themselves. */
function refresh() {
  const b = document.body; b.dataset.screen = s || opening ? 'day' : 'list'; b.dataset.tab = tab; b.toggleAttribute('data-opening', !s && !!opening);
  letGo(); bar(); path(); guide();
  if (!s) { $('panel').replaceChildren(); built = ''; if (opening) paint(); else home(); return; }
  panel(); tools(); foot(); if (playing) return meet();
  show(); see(); draft(); tryStack(); meet();
  const now = { tab, frame: s.frames[at].name }; if (same(mem.places?.[s.date], now)) return;
  const { [s.date]: _, ...rest } = mem.places ?? {}; keep('places', Object.fromEntries([...Object.entries(rest).slice(-39), [s.date, now]])); // for the next time
}

// ---- buttons and keys ---------------------------------------------------------------------------------------------------------------
$('to-days').onclick = toDays; $('error').lastElementChild.onclick = () => ($('error').hidden = true);
$('play').onclick = () => s && play(!playing); $('undo').onclick = back; $('leave').onclick = leave; $('problem').onclick = e => nextOf(problems(), e.shiftKey); $('leave').title = 'X';
$('unselect').onclick = () => { from = null; refresh(); };
$('slow').onclick = () => { rate = RATES[(RATES.findIndex(r => r[0] === rate) + 1) % RATES.length][0]; keep('rate', rate); foot(); };
// a click leaves the keys with the window: Space plays, it does not press the last button again. The same for boxes and menus
let mouse = false; addEventListener('pointerdown', () => (mouse = true), true); addEventListener('keydown', () => (mouse = false), true);
addEventListener('click', e => { const b = e.target.closest?.('button'); if (e.detail && b && document.activeElement === b) b.blur(); });
$('day').addEventListener('change', e => { if (mouse && (e.target.type === 'checkbox' || e.target.tagName === 'SELECT')) e.target.blur(); });
addEventListener('blur', () => hold(false));
addEventListener('keyup', e => { if (e.key.toLowerCase() === 'b') hold(false); });
addEventListener('keydown', e => {
  const key = e.key.toLowerCase(), on = e.target, typing = on.tagName === 'SELECT' || on.tagName === 'INPUT' && ['number', 'text'].includes(on.type), mod = e.metaKey || e.ctrlKey, did = f => { e.preventDefault(); f(); };
  if (isOpen()) return;
  if (mod && key === ',') return did(settings);
  if (key === 'escape') { if (typing) on.blur(); if (!$('error').hidden) $('error').hidden = true; else if (measuring) typing || stepOut(); else if (s) { from = null; toast(); refresh(); } return; }
  if (!s) return void (!opening && !mod && !e.altKey && !typing && dayKeys(key) && e.preventDefault());
  if (mod && key === 'enter') return did(() => { if (typing) on.blur(); run(); });
  if (mod && key === 'z') return did(() => { if (typing) on.blur(); back(); });
  if (typing) return;
  if (mod && !e.altKey && '+=-0'.includes(key)) return did(() => key === '0' ? cropping() ? cropBy(0) : zoomTo(0) : closer(key === '-' ? .8 : 1.25, pic.last));
  if (mod || e.altKey || on.type === 'range' && /^(arrow|home|end|page)/.test(key)) return;
  const last = s.frames.length - 1, r = reel(), one = by => tab !== 'done' ? at + by : (by > 0 ? r.find(i => i > at) : r.filter(i => i < at).at(-1)) ?? at, moves = { arrowleft: () => one(-1), arrowright: () => one(1), pageup: () => at - 10, pagedown: () => at + 10, home: () => 0, end: () => last };
  if (key in moves) return did(() => go(moves[key](), e.shiftKey && tab !== 'done'));
  if (key === ' ') { if (on.tagName === 'BUTTON' && on.id !== 'play' || on.type === 'checkbox' || on.tagName === 'SUMMARY') return; return did(() => { if (!e.repeat) play(!playing); }); }
  if (key >= '1' && key <= '5') return did(() => station(stations()[key - 1]));
  if (key === 'h' || key === '?') return did(() => tour());
  if (key === 'z') return did(() => zoomTo(zoom ? 0 : 1, pic.last));
  if ('+=-_'.includes(key)) return did(() => closer(key === '-' || key === '_' ? .8 : 1.25, pic.last));
  if (key === '0') return did(() => cropping() ? cropBy(0) : zoomTo(0));
  if (key === 'm' && (measuring || s.overlay && (tab === 'look' || tab === 'done'))) return did(() => measure(!measuring));
  if (measuring && (key === 'delete' || key === 'backspace')) return did(() => tool && lastSpot());
  if (measuring && tool && key === 'enter' && on.tagName !== 'BUTTON') return did(() => finish());
  if (tab === 'done' || measuring) return;
  if (key === 'x' || key === 'delete' || key === 'backspace') return did(() => { if (!e.repeat) leave(); });
  if (key === 'n') return did(() => nextOf(problems(), e.shiftKey));
  if (key === 's') return did(() => { const l = samples().map(x => x[1]), n = l.length, k = l.indexOf(at); if (n) go(l[k < 0 ? 0 : (k + (e.shiftKey ? n - 1 : 1)) % n]); });
  if (key === 'c') return did(() => showAs(showing === 'faint' ? 'processed' : 'faint'));
  if (key === 'b') return did(() => hold(true));
});
new ResizeObserver(() => { if (!s) return; paint(); timeline(); if (tab === 'look') paintTiles(); if (tab === 'stacks') paintWays(); }).observe(stage);

// ---- the beginning ------------------------------------------------------------------------------------------------------------------
/** The day of the last time as it was left, unless its video is finished and a new day waits; otherwise the list. */
async function begin() {
  try {
    mem = await call('remember'); if ((mem.language ?? null) !== chosenLang && chosenLang !== 'qps' && storeLanguage(mem.language ?? null)) return location.reload();
    // what stands in the pictures with measurements, also in the exported ones
    await call('words', { words: { earth: tr('measure.word.earth'), moon: tr('measure.word.moon'), sides: tr('measure.word.sides').split(' '), millionths: tr('measure.word.millionths', { x: '{}' }), earths: tr('measure.word.earths', { x: '{}' }), point: num(.5, 1)[1] } });
    // for the menu and the dialogs of the system
    if (tauri) shell('words', { words: Object.fromEntries(Object.entries(WORDS.en).filter(([k]) => k.startsWith('app.')).map(([k, t]) => [t, tr(k)])) }).catch(() => {});
    if (RATES.some(r => r[0] === mem.rate)) rate = mem.rate;
    await loadDays(); work = await call('work'); await poll(); // what ended before is no news
    const d = days?.find(d => d.date === mem.day && d.session);
    if (d && !(d.state === 'done' && days.some(d => d.state === 'new'))) return await open(d.date, true);
  } catch (e) { fail(e); }
  refresh();
}
addEventListener('DOMContentLoaded', begin);
// a drive may have been connected meanwhile, and SkyCtl may have recorded more
const look4 = () => { if (!s && !opening && days && !document.hidden) loadDays(); };
addEventListener('focus', () => { look4(); if (s && !isBusy() && !playing) lookFor().catch(() => {}); }); setInterval(() => { if (document.hasFocus()) look4(); }, 15000);
