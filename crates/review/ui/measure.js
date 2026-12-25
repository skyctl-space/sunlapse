'use strict';
// Measuring on the Sun and the Moon: the Earth for scale, rulers, marks and a grid over the picture. The Rust side measures and draws; here one
// says what is wanted and points at places. Places are in units of the disc: from its middle, x to the right, y down, and 1 is its radius.
const TOOLS = {
  height: ['Height', 'How high something stands above the edge', 'Click on the top of it.'],
  distance: ['Distance', 'Between two points: along the surface, or straight across if one of them is not on the disc', 'Click where it begins.', 'Click where it ends.'],
  path: ['Path', 'How long a filament is, along several points', 'Click along it, or draw along it.', 'Go on. A double click ends it.'],
  area: ['Area', 'How large a spot or a bright region is', 'Click around it, or draw around it.', 'Go on. A double click closes it.'],
  place: ['Place', 'Where a point is on the globe', 'Click on the disc.'],
};
const KINDS = { height: 'Height', surface: 'Distance', straight: 'Distance', path: 'Path', area: 'Area', ellipse: 'Area', place: 'Place' };
const NOTHING = { earth: null, heights: null, scale: false, edge: false, grid: null, north: false, time: false, cover: false, size: 1 };
const RADIUS = { sun: 695700, moon: 1737.4 }, EARTH = 6371, AWAY = 384400; // kilometers; the last one is from the Earth to the Moon

let measuring = false;                                     // the panel Measure is open, in the place of the station's own
let tool = null, spots = [], spotted = '';                 // what is being measured, its places so far, and on which frame; "north" while the grid is turned
let north = null;                                          // while the grid is turned: {angle, mirrored, then}
let laid = null, laying = false, layWords = '', layTimer = 0, layWait = Promise.resolve(); // what is laid over the pictures, and whether it has changes that are not saved
let fresh = false, carry = false;                          // it begins with what one had the last time; the next copy gets it
let disc = null, said = [];                                // where the disc is in the picture, and what each mark says there

/** Another day, or the list of days. */
function layDown() { clearTimeout(layTimer); measuring = laying = fresh = carry = false; laid = disc = glassed = null; said = []; glass.replaceChildren(); dropTool(); }
const isBlank = l => !l || !l.marks.length && !Object.keys(NOTHING).some(k => k !== 'size' && l.contents[k]);
/** The name of the frame that is on the picture. */
const here = () => s.frames[drawn?.main.i ?? at].name;
const isOnDisc = p => Math.hypot(...p) < .984;             // where lengths along the surface can be told: up to 80° from the middle
const farFrom = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const kindOf = m => KINDS[m.kind].toLowerCase();
const pointsOf = w => w.top ? [w.top] : w.at ? [w.at] : w.from ? [w.from, w.to] : w.points ?? [];
const withPoints = (w, p) => w.top ? { kind: w.kind, top: p[0] } : w.at ? { kind: w.kind, at: p[0] } : w.from ? { kind: p.every(isOnDisc) ? w.kind : 'straight', from: p[0], to: p[1] } : { kind: w.kind, points: p };
/** What the points mean for a tool, or null as long as there are too few. */
function whatOf(t, p) {
  if (t === 'height') return { kind: 'height', top: p[0] };
  if (t === 'place') return { kind: 'place', at: p[0] };
  if (p.length < (t === 'area' ? 3 : 2)) return null;
  return t === 'distance' ? { kind: p.every(isOnDisc) ? 'surface' : 'straight', from: p[0], to: p[1] } : { kind: t, points: p };
}

// ---- changing it -----------------------------------------------------------------------------------------------------------------
/** Changes what is laid over the pictures. It is seen at once, and saved when the hand is still. */
function relay(what, f) {
  if (playing) play(false);
  laid ??= { contents: { ...NOTHING }, marks: [], north: null, frame: here() };
  f(laid); if (!laid.north) laid.frame = here();
  laying = true; layWords = what; paint(); sync(); laterLaid();
}
function laterLaid() { clearTimeout(layTimer); if (!pressed && !drag && laying) layTimer = setTimeout(saveLaid, 400); }
const saveLaid = attempt(() => (layWait = layWait.catch(() => {}).then(async () => {
  clearTimeout(layTimer); if (!s?.overlay || !laying) return;
  const old = s.overlay.laid, now = isBlank(laid) && !laid.north ? null : copyOf(laid), what = layWords, last = mem.measure; laying = false; if (same(old, now)) return;
  try { await change('overlay_save', { laid: now }); } catch (e) { laid = copyOf(s.overlay?.laid); refresh(); throw e; }
  did(what, () => change('overlay_save', { laid: old }));
  keep('measure', { contents: now?.contents ?? NOTHING, mirrored: now?.north?.mirrored ?? last?.mirrored ?? false, angle: now?.north?.angle ?? last?.angle ?? 0 });
  refresh();
})));
/** Opens the panel, or goes back to that of the station. What is laid over the picture stays there. */
function measure(on) {
  if (!s?.overlay || on === measuring) return; const focus = document.activeElement !== document.body;
  if (playing) play(false);
  measuring = on; dropTool(); built = ''; $('panel').scrollTop = 0; fresh = on && !laid;
  if (on) {
    keep('glass', true); holding = false; compare = 'new'; if (showing === 'stack' || showing === 'faint') showing = 'processed';
    if (tab !== 'done' && rejected(s.frames[at])) at = kept().find(i => i > at) ?? kept().at(-1) ?? at;
  }
  refresh(); if (focus) land(named(on ? 'measured' : 'measure'));
  if (on && s.overlay.lacks_field && !work.running) start('field', { date: s.date }).catch(() => {}); // else the next time
}
/** It is known now how the view turned. A grid that nobody has touched yet goes to where north was found. */
function fieldFound() {
  if (north && !laid?.north && north.angle === north.first) { const a = foundNorth(north.mirrored); if (a !== undefined) { north.first = a; turnTo(a); } }
  built = ''; glassed = null; refresh(); paint();
}
/** Begins with what one had the last time. The first time it is the Earth, because that is what most people want to see. */
function dress() {
  const last = mem.measure?.contents, sun = s.overlay.body === 'sun', c = { ...NOTHING, ...(last ? copyOf(last) : sun ? { earth: { at: [9, 9], moon: 'no' } } : { scale: true }), grid: null, north: false };
  if (!sun) c.earth = null;
  if (c.earth && !isInView(c.earth.at)) c.earth.at = freePlace();
  if (!isBlank({ contents: c, marks: [] })) { relay(last ? 'what you had the last time' : 'the Earth', l => { l.contents = c; }); panel(); }
}

// ---- the layer on the picture ------------------------------------------------------------------------------------------------------
const glass = $('glass'), hands = $('hands'), tag = $('tag'), band = svg('path', { class: 'band' }), grips = svg('g');
hands.append(band, grips);
let glassed = null;                                        // the layer that is there: what it was asked with, and which part of the picture it covers
/** A place in the view, in CSS pixels, as one on the disc, and back. */
function toDisc([a, b]) { const [x, y, w, h] = place(drawn); return [((a - x) / w - disc.x) / disc.r, ((b - y) / h - disc.y) * disc.height / disc.width / disc.r].map(v => +v.toFixed(6)); }
function toView([a, b]) { const [x, y, w, h] = place(drawn); return [x + (disc.x + a * disc.r) * w, y + (disc.y + b * disc.r * disc.width / disc.height) * h]; }
/** Whether the picture that is shown lies as the aligned ones do. One as it was recorded does not, and neither does a video that was aligned in another way. */
const lies = () => !!s?.overlay && !!disc && !!drawn && !!there(drawn.main) && (drawn.main.cut === 'draft' || drawn.main.cut === 'file' && s.overlay.video);
/** Whether what is open in the panel Video gets the measurements. */
const onCopy = () => !!(copyNow() ?? (active === 'files' && wants.files?.stage === 'finished' ? wants.files : null))?.overlay;
/** Whether it lies over the picture: while one measures, after that until it is hidden, and on a copy that will have it. */
const isLaid = () => lies() && (measuring || !isBlank(laid) && (tab === 'video' ? onCopy() : (tab === 'look' || tab === 'done') && mem.glass !== false));
/** The part of the view that it covers: the picture as far as one sees it, or the frame of a copy. Left, top, width, height. */
function boxNow() {
  const cut = cropping() && !!cutNow(), [x, y, w, h] = cut ? framed : inner(place(drawn), drawn), l = cut ? x : Math.max(0, x), t = cut ? y : Math.max(0, y);
  return [l, t, Math.max(16, Math.round((cut ? x + w : Math.min(stage.clientWidth, x + w)) - l)), Math.max(16, Math.round((cut ? y + h : Math.min(stage.clientHeight, y + h)) - t))];
}
/** What it has to show now, and for which part of the picture. */
function wantedLayer() {
  const [l, t, width, height] = boxNow(), [x, y, w, h] = place(drawn), view = [(l - x) / w, (t - y) / h, (l + width - x) / w, (t + height - y) / h];
  let { contents: c, ...rest } = laid ?? { contents: NOTHING, marks: [], north: null, frame: here() };
  if (north) { c = { ...c, grid: 'middle', north: true }; rest = { ...rest, north: { angle: north.angle, mirrored: north.mirrored }, frame: here() }; }
  if (tab !== 'video') c = { ...c, size: Math.max(c.size, 13 / (.024 * Math.min(width, height))) }; // in a small window the texts can still be read
  return { date: s.date, frame: here(), laid: { ...rest, contents: c }, view, width, height };
}
/** Keeps it on the picture when that moves, and asks for another one as soon as it does not fit any more. */
function lay() {
  const on = isLaid(), nothing = isBlank(laid) && !north; if (on && fresh) { fresh = false; return dress(); }
  for (const [c, is] of [['timed', on && !!laid?.contents.time], ['measuring', measuring], ['arrows', on && !!laid?.contents.north], ['laid', on && !nothing && !measuring]]) stage.classList.toggle(c, is);
  if (spots.length && spotted !== here()) spots = [];      // another frame
  if (on && nothing) { glass.replaceChildren(); glassed = null; said = []; } else if (on) {
    if (glassed) { const [x, y, w, h] = place(drawn), [l, t, r, b] = glassed.view; Object.assign(glass.style, { left: x + l * w + 'px', top: y + t * h + 'px', width: (r - l) * w + 'px', height: (b - t) * h + 'px' }); }
    if (glassed?.sign !== JSON.stringify(wantedLayer())) layAgain();
  }
  glass.hidden = !on || !glassed; if (tool && tool !== 'north' && mouseAt && !drag && lies()) aim(mouseAt); else pins(); // the picture moved under the pointer
}
const layAgain = latest(async () => {
  if (!isLaid() || isBlank(laid) && !north) return;
  const a = wantedLayer(), sign = JSON.stringify(a), day = s.date; if (glassed?.sign === sign) return;
  let r; try { r = await call('overlay', a); } catch (e) { if (measuring) fail(e); return; }
  if (s?.date !== day) return;
  glass.replaceChildren(graft(r.svg)); glassed = { sign, view: a.view }; disc = r.disc; said = r.marks; lay(); if (measuring && !playing) sync();
});
/** A drawing of the Rust side as a part of this page. Two of them need other names for their colors. */
function graft(t, name = 'g') {
  const v = document.adoptNode(new DOMParser().parseFromString(t.replace(/(id="|url\(#)g/g, `$1${name}`), 'image/svg+xml').documentElement);
  v.setAttribute('preserveAspectRatio', 'none'); return v;
}
const isInView = p => { const [x, y, w, h] = boxNow(), [a, b] = toView(p); return a > x + .05 * w && a < x + .95 * w && b > y + .05 * h && b < y + .95 * h; };
/** A place for the Earth: in the sky near the edge, or in the middle where there is only the disc. */
function freePlace() {
  const [x, y, w, h] = boxNow(); let best = [Infinity, toDisc([x + w / 2, y + h / 2])];
  for (let i = 3; i < 18; i++) for (let j = 3; j < 18; j++) {
    const p = toDisc([x + w * i / 20, y + h * j / 20]), r = Math.hypot(...p), far = 4 * Math.abs(r - 1.06) + Math.hypot(i - 10, j - 10) / 20;
    if (r > 1.03 && far < best[0]) best = [far, p];
  }
  return best[1];
}
/** The direction in which the Moon has room, in degrees clockwise from up. */
const awayTo = p => { const d = AWAY / RADIUS[s.overlay.body]; return [90, 270, 0, 180, 45, 315, 135, 225].find(a => isInView([p[0] + Math.sin(a * Math.PI / 180) * d, p[1] - Math.cos(a * Math.PI / 180) * d])) ?? 90; };

// ---- what a measurement says -------------------------------------------------------------------------------------------------------
const answers = new Map();
/** What it says on a frame: `is` has {value, label} or {why} as soon as it is known. */
function ask({ name, frame: own, ...what }, frame = own) {
  const a = { date: s.date, frame, laid: { north: laid?.north ?? null, frame: laid?.frame || frame }, what }, key = JSON.stringify(a);
  if (!answers.has(key)) { const v = { is: null }; v.on = call('measure', a).catch(e => ({ why: wordsOf(e) })).then(r => (v.is = r)); answers.set(key, v); drop(answers, 200); }
  return answers.get(key);
}
let mouseAt = null, other = [0, 0];                        // where the pointer is in the view, in CSS pixels, and where the line to it comes from, on the disc
/** Writes beside the mouse what it would be. */
const tell = latest(async what => {
  const v = await ask(what, here()).on; if (!tool && !drag) return;
  tag.textContent = v.why ? wordsOf(v.why) : v.label.join('\n'); tag.classList.toggle('no', !!v.why); tag.hidden = false; beside();
});
/** The value stands on the side where the line is not. */
function beside() {
  if (!mouseAt) return; const [x, y] = mouseAt, [mx, my] = toView(other), w = tag.offsetWidth, h = tag.offsetHeight, W = stage.clientWidth, H = stage.clientHeight;
  const spot = (at, out, size, all) => { const [low, high] = [at - 14 - size, at + 16]; return clamp(out ? high + size > all ? low : high : low < 4 ? high : low, 4, Math.max(4, all - size - 4)) + 'px'; };
  tag.style.left = spot(x, x >= mx, w, W); tag.style.top = spot(y, y >= my, h, H);
}

// ---- pointing at places --------------------------------------------------------------------------------------------------------------
/** The shortest way on the globe between two places, as it is seen. */
function arcOf(a, b) {
  const up = ([x, y]) => [x, y, Math.sqrt(Math.max(0, 1 - x * x - y * y))], p = up(a), q = up(b), w = Math.acos(clamp(p[0] * q[0] + p[1] * q[1] + p[2] * q[2], -1, 1)), n = Math.ceil(w / .05); if (w < .01) return [a, b];
  return Array.from({ length: n + 1 }, (_, i) => { const u = Math.sin((1 - i / n) * w) / Math.sin(w), v = Math.sin(i / n * w) / Math.sin(w); return [p[0] * u + q[0] * v, p[1] * u + q[1] * v]; });
}
/** The line of what is being measured. When it is finished, the Rust side draws it at the same place. */
function lineOf(t, p) {
  if (t === 'height') { const r = Math.hypot(...p[0]); return r > 1 ? [p[0].map(v => v / r), p[0]] : []; }
  return t === 'area' || !p.every(isOnDisc) ? p : p.slice(1).flatMap((b, i) => arcOf(p[i], b));
}
function dropTool() { tool = north = mouseAt = null; spots = []; tag.hidden = true; }
/** Begins to measure, or to turn the grid; `then` is what north is needed for. */
function useTool(t, then) {
  const was = tool; dropTool(); tool = t;
  if (t === 'north') {
    const n = laid?.north, last = mem.measure, f = n ? s.frames.findIndex(f => f.name === laid.frame) : -1; if (f >= 0 && s.field.turned >= 1 && !s.field.back) at = f;
    const mirrored = n?.mirrored ?? last?.mirrored ?? false;
    north = { angle: half(n?.angle ?? foundNorth(mirrored) ?? last?.angle ?? 0), mirrored, then }; north.first = north.angle;
  }
  refresh(); hands.setAttribute('aria-label', `The arrow keys ${t === 'north' ? 'turn the grid' : 'move the cross, Enter sets a point'}`); if (mouse) return;
  if (!t || !lies()) return land(named(was === 'north' ? was : `tool ${was}`));
  land(hands); if (t !== 'north') { const [x, y, w, h] = boxNow(); aim(t === 'height' ? toView(freePlace()) : [x + w / 2, y + h / 2]); } // a cross that the arrows move
}
const takeTool = t => tool === t ? useTool(null) : t === 'place' && !laid?.north ? useTool('north', 'place') : useTool(t);
/** One step back: the points, the tool, the panel. */
function stepOut() { if (tool && !spots.length) return useTool(null); if (!tool) return measure(false); spots = []; tag.hidden = true; pins(); see(); sync(); }
function lastSpot() { spots.pop(); if (mouseAt) aim(mouseAt); see(); }
/** The pointer is here: what would it be with this point? */
function aim(v) {
  mouseAt = v; other = spots.at(-1) ?? [0, 0]; const still = spots.length && farFrom(v, toView(other)) < 3, what = whatOf(tool, still ? spots : [...spots, toDisc(v)]); // not the same point twice
  beside(); pins(); if (what) tell(what); else tag.hidden = true;
}
function addSpot(p) { if (isOnDisc(p)) { spots.push(p); spotted = here(); } }
/** Takes what has been pointed at as a measurement. What cannot be measured says why, and one can go on. */
async function finish(p = spots) {
  const t = tool; let what = whatOf(t, t === 'area' ? uncrossed(p) : p); if (!what) return;
  let v = await ask(what, here()).on; if (v.why && what.kind === 'surface') { what = { ...what, kind: 'straight' }; v = await ask(what, here()).on; }
  if (tool !== t) return; if (v.why) return tell(what);
  dropTool(); relay(`the ${kindOf(what)}`, l => l.marks.push({ ...what, name: '', frame: here() })); refresh(); if (!mouse) land(named('tool ' + t)); await saveLaid();
}
/** An outline that was drawn by hand crosses itself where its ends meet: only the loop is taken. */
function uncrossed(p) {
  const side = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]), cut = (a, b, c, d) => side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0;
  let best = [0];
  for (let i = 0; i < p.length - 3; i++) for (let j = i + 2; j < p.length - 1; j++) if (j - i > best[0] && cut(p[i], p[i + 1], p[j], p[j + 1])) best = [j - i, i, j];
  return best[0] > .6 * p.length ? p.slice(best[1] + 1, best[2] + 1) : p;
}
let drag = null;                                           // while the button is held: what a move does, letting go, and a second finger
/** Where the pointer is in the view. A mouse tells whole pixels only: then it is the middle of that one. */
const viewOf = e => { const b = stage.getBoundingClientRect(), mid = v => Number.isInteger(v) ? v + .5 : v; return [mid(e.clientX) - b.left, mid(e.clientY) - b.top]; };
hands.onpointerdown = e => {
  const g = e.target.closest?.('[data-grip]'); if (e.button || !measuring || !tool && !g || !lies()) return;
  e.preventDefault(); if (playing) return play(false);
  if (touches.size > 1) { drag?.cancel(); drag = null; return; }
  hands.setPointerCapture(e.pointerId); drag = !tool ? pull(g.dataset.grip, viewOf(e)) : tool === 'north' ? turning(viewOf(e)) : press(viewOf(e));
};
hands.onpointermove = e => { const v = viewOf(e); pic.last = e; if (drag) { mouseAt = v; drag.move(v); } else if (tool && tool !== 'north' && lies()) aim(v); };
hands.onpointerup = e => { const d = drag; drag = null; d?.end(viewOf(e)); laterLaid(); };
hands.onpointercancel = () => { drag?.cancel(); drag = null; laterLaid(); };
hands.onpointerleave = () => { pic.last = null; if (tool && !drag && !spots.length) { mouseAt = null; tag.hidden = true; pins(); } };
hands.ondblclick = e => { e.stopPropagation(); if (tool === 'path' || tool === 'area') finish(); };
/** A click with a tool, or a line that is drawn with the button held. */
function press(first) {
  const many = tool === 'path' || tool === 'area', before = [...spots], second = spots.length === 1; let last = first, byHand = false;
  if (tool === 'area' && spots.length > 2 && farFrom(first, toView(spots[0])) < 9) { finish(); return { move() {}, end() {}, cancel() {} }; }
  if (many && (!spots.length || farFrom(first, toView(spots.at(-1))) > 4)) addSpot(toDisc(first)); else if (tool === 'distance' && !second) { spots = [toDisc(first)]; spotted = here(); }
  aim(first); see(); sync();
  return {
    move(v) { if (many && farFrom(v, last) > 5) { byHand ||= farFrom(v, first) > 12; last = v; addSpot(toDisc(v)); } aim(v); },
    end(v) { if (many) { if (byHand) finish(); } else if (tool !== 'distance') finish([toDisc(v)]); else if (farFrom(v, second ? toView(spots[0]) : first) > (second ? 2 : 6)) finish([spots[0], toDisc(v)]); },
    cancel() { spots = before; pins(); },
  };
}
/** Turns the grid with the pointer, around the middle of the disc. */
function turning(first) {
  const [x, y] = toView([0, 0]), of = v => Math.atan2(v[0] - x, y - v[1]) * 180 / Math.PI, was = north.angle, from = was - of(first);
  return { move(v) { turnTo(from + of(v)); }, end() {}, cancel() { turnTo(was); } };
}
/** An angle between -180 and 180 degrees. */
const half = a => +(((a + 180) % 360 + 360) % 360 - 180).toFixed(1);
/** Where north seems to be in the picture that is shown, by how the Sun turned; `undefined` when that was not seen. */
const foundNorth = mirrored => { const n = s.overlay?.north; return n ? half(n[mirrored ? 'mirrored' : 'plain'] + (n.turned?.[at] ?? 0)) : undefined; };
function turnTo(angle) { north.angle = half(angle); paint(); sync(); }

// ---- what can be moved -------------------------------------------------------------------------------------------------------------
/** Where a mark is in the picture that is shown: it follows the Sun, so on another frame the Rust side tells. */
const markHere = i => laid.marks[i]?.frame === here() ? laid.marks[i] : said[i]?.what;
function gripList() {
  if (!measuring || tool || !laid || !lies()) return [];
  const e = laid.contents.earth, l = [], km = RADIUS[s.overlay.body], a = e?.moon?.away * Math.PI / 180;
  if (e) l.push({ id: 'earth', at: e.at, r: EARTH * place(drawn)[2] * disc.r / km + 6, name: 'The Earth. The arrow keys move it' });
  if (a === a) l.push({ id: 'moon', at: [e.at[0] + Math.sin(a) * AWAY / km, e.at[1] - Math.cos(a) * AWAY / km], r: 10, name: 'The Moon. The arrow keys turn it around the Earth' });
  laid.marks.forEach((m, i) => { const p = pointsOf(markHere(i) ?? {}); if (p.length <= 12) p.forEach((at, k) => l.push({ id: `${i} ${k}`, at, r: 6, name: `${m.name || KINDS[m.kind]}, point ${k + 1} of ${p.length}` })); });
  return l;
}
/** Draws the line that is being made, and what can be moved. */
function pins() {
  const on = !!tool && lies(); hands.classList.toggle('on', on); hands.classList.toggle('turn', tool === 'north'); if (on) hands.setAttribute('tabindex', 0); else hands.removeAttribute('tabindex');
  const p = on && tool !== 'north' ? [...spots, ...(mouseAt ? [toDisc(mouseAt)] : [])] : [], line = p.length ? lineOf(tool, p).map(toView) : [], cross = p.length && !mouse && mouseAt;
  band.setAttribute('d', (line.length > 1 ? 'M' + line.map(v => v.map(n => n.toFixed(1)).join(' ')).join('L') + (tool === 'area' ? 'Z' : '') : '') + (cross ? `M${cross[0] - 9} ${cross[1]}h18m-9 -9v18` : '')); band.classList.toggle('full', tool === 'area');
  const list = p.length ? spots.slice(-40).map((at, k) => ({ id: 'dot ' + k, at, r: 3 })) : gripList(), old = new Map([...grips.children].map(g => [g.dataset.grip, g]));
  for (const { id, at, r, name } of list) {
    let g = old.get(id); old.delete(id);
    if (!g) { g = svg('g', { 'data-grip': id, class: name ? 'grip' : 'dot', ...(name && { tabindex: 0, role: 'button' }) }); if (name) g.append(svg('circle', { class: 'room' })); g.append(svg('circle')); grips.append(g); }
    const [x, y] = toView(at); g.setAttribute('transform', `translate(${x.toFixed(1)} ${y.toFixed(1)})`); g.lastChild.setAttribute('r', r.toFixed(1)); if (name) { g.firstChild.setAttribute('r', Math.max(14, r).toFixed(1)); g.setAttribute('aria-label', name); }
  }
  for (const g of old.values()) g.remove();
}
/** Moves one of them to another place. */
function moveTo(id, to) {
  if (id === 'earth') return relay('the Earth', l => { l.contents.earth.at = to; });
  if (id === 'moon') return relay('the Moon', l => { const e = l.contents.earth; e.moon = { away: half(Math.atan2(to[0] - e.at[0], e.at[1] - to[1]) * 180 / Math.PI) }; });
  const [i, k] = id.split(' ').map(Number), w = markHere(i), m = laid.marks[i]; if (!w) return;
  relay(`the ${kindOf(m)}`, l => { l.marks[i] = { ...withPoints(w, pointsOf(w).map((p, j) => j === k ? to : p)), name: m.name ?? '', frame: here() }; });
}
/** Takes hold of one of them. A measurement that is not possible at the new place goes back to where it was. */
function pull(id, first) {
  const from = toView(gripList().find(g => g.id === id)?.at ?? [0, 0]), i = parseInt(id), k = +id.split(' ')[1], before = copyOf(laid), back = () => { laid = before; paint(); sync(); };
  return {
    move(v) { moveTo(id, toDisc([from[0] + v[0] - first[0], from[1] + v[1] - first[1]])); if (i >= 0) { const p = pointsOf(laid.marks[i]); other = p[k ? k - 1 : 1] ?? [0, 0]; tell(laid.marks[i]); } },
    async end() { tag.hidden = true; if (i >= 0 && (await ask(laid.marks[i]).on).why) back(); saveLaid(); },
    cancel: back,
  };
}
const without = i => { relay(`the ${kindOf(laid.marks[i])} that was taken out`, l => { l.marks.splice(i, 1); }); said.splice(i, 1); refresh(); };
hands.onkeydown = e => {
  const id = e.target.dataset.grip, by = e.shiftKey ? 10 : 1, go = { ArrowLeft: [-by, 0], ArrowRight: [by, 0], ArrowUp: [0, -by], ArrowDown: [0, by] }[e.key]; if (e.metaKey || e.ctrlKey || !lies()) return;
  const done = f => { e.preventDefault(); e.stopPropagation(); f(); };
  if (id && go) return done(() => { const [x, y] = toView(gripList().find(g => g.id === id).at); moveTo(id, toDisc([x + go[0], y + go[1]])); });
  if (id && (e.key === 'Delete' || e.key === 'Backspace')) return done(() => { if (id === 'earth' || id === 'moon') { relay('the Earth', l => { l.contents.earth = null; }); refresh(); } else without(parseInt(id)); land($('undo')); });
  if (tool === 'north' && go) return done(() => turnTo(north.angle + (go[0] || go[1]) / 10));
  if (!tool || !mouseAt) return;
  if (go) return done(() => aim([clamp(mouseAt[0] + go[0], 0, stage.clientWidth), clamp(mouseAt[1] + go[1], 0, stage.clientHeight)]));
  if (e.key === 'Enter') done(() => { if (spots.length > 1 && farFrom(mouseAt, toView(spots.at(-1))) < 1) finish(); else press(mouseAt).end(mouseAt); });
};

// ---- the panel ---------------------------------------------------------------------------------------------------------------------
/** Why nothing can be measured on this picture. */
const cannot = () => tab !== 'done' && rejected(s.frames[at]) ? 'This frame was left out, so you see it as it was recorded. Go to another one to measure.' : tab === 'done' && !s.overlay.video ? 'The frames are aligned in another way now than in this video. Update the video first, or measure in Look.' : '';
const toolSays = () => [TOOLS[tool][0], TOOLS[tool][spots.length && TOOLS[tool][3] ? 3 : 2]];
PANELS.measure = {
  sign: () => { const c = laid?.contents ?? NOTHING; return [tool, cannot(), !!laid?.north, !!c.earth, !!c.heights, !!c.grid, laid?.marks.map(m => [m.kind, m.frame, m.name]), isShut('measure more'), isBlank(laid)]; },
  make: () => tool === 'north' ? northRows() : within('laid', measureRows),
};
function measureRows() {
  const c = laid?.contents ?? NOTHING, sun = s.overlay.body === 'sun', bad = cannot(), n = laid?.north, marks = laid?.marks ?? [], hint = text('', 'soft'), last = mem.measure?.contents;
  const step = el('select', { aria: { label: 'Distance between the circles' }, data: { id: 'step' }, onchange: () => edit('laid', 'the heights', c => { c.heights.step_km = +step.value || null; }) }, [['', 'as it suits'], ...(sun ? [10000, 20000, 50000, 100000] : [2, 5, 10, 20]).map(k => [k, `${k.toLocaleString('en').replace(',', '\u202f')} km`])].map(([value, textContent]) => el('option', { value, textContent })));
  syncs.push(() => { step.value = laid?.contents.heights?.step_km ?? ''; hint.textContent = tool ? `${TOOLS[tool][1]}.` : marks.length || bad ? '' : 'Choose one, then click on the picture.'; hint.hidden = !hint.textContent; });
  /** What needs north: without it, it asks for that first. */
  const needs = (key, name, tip, put) => { const row = tick(name, `the ${name.toLowerCase()}`, c => !!laid?.north && !!c[key], put, tip), box = row.firstChild, turn = box.onchange; box.onchange = () => { if (laid?.north) return turn(); box.checked = false; useTool('north', key); }; return row; };
  return [el('div', { className: 'h' }, el('h2', { textContent: 'Measure' }), el('span', { className: 'gap' }), el('button', { className: 'pri', textContent: 'Done', title: 'M', data: { id: 'measured' }, onclick: () => measure(false) })), bad && text(bad, 'amber'),
    sun && tick('Earth for scale', 'the Earth', c => !!c.earth, (c, on) => { c.earth = on ? { at: last?.earth && isInView(last.earth.at) ? last.earth.at : freePlace(), moon: last?.earth?.moon ?? 'no' } : null; }, 'As large as it would be there'),
    sun && c.earth && el('div', { className: 'below' }, choices('The Moon', 'moon', [['no', 'Alone'], ['beside', 'With the Moon', 'Beside it, for its size'], ['away', 'At its distance', 'The Moon as far away as it is']], () => { const m = laid?.contents.earth?.moon; return m?.away != null ? 'away' : m ?? 'no'; }, v => relay('the Moon', l => { const e = l.contents.earth; e.moon = v === 'away' ? { away: awayTo(e.at) } : v; })), !bad && text('Drag it on the picture to where you need it.', 'soft')),
    el('div', { className: 'ticks' }, tick('Heights', 'the heights', c => !!c.heights, (c, on) => { c.heights = on ? { step_km: last?.heights?.step_km ?? null, numbers: null } : null; }, 'Circles above the edge, and ticks along it'), tick('Scale', 'the scale', c => c.scale, (c, on) => { c.scale = on; }, 'A bar with its length'), s.overlay.utc && tick('Time', 'the time', c => c.time, (c, on) => { c.time = on; }, 'When it was recorded, in UT'), tick('Edge', 'the edge', c => c.edge, (c, on) => { c.edge = on; }, 'Where the edge of the disc is')),
    c.heights && el('label', { className: 'row' }, el('span', { textContent: 'Circles every' }), step),
    group('Measure on the picture', el('div', { className: 'seg wide', role: 'group', aria: { label: 'What to measure' } }, Object.entries(TOOLS).map(([t, [name, tip]]) => el('button', { textContent: name, title: tip, disabled: !!bad || t === 'place' && !s.overlay.utc, aria: { pressed: tool === t }, data: { id: 'tool ' + t }, onclick: () => takeTool(t) }))), hint,
      marks.length > 0 && el('ul', { className: 'marks' }, marks.map(markRow)), marks.length > 0 && elsewhere()),
    group('North', !s.overlay.utc ? text('The files do not tell their time in UT. The grid, the arrows and the place of a point need it.', 'soft') : [
      n ? el('div', { className: 'line' }, northText(), el('span', { className: 'gap' }), flat('Change…', 'north', () => useTool('north'))) : text('The grid, the arrows and the place of a point need to know where north is.', 'soft'),
      el('div', { className: 'ticks' }, needs('grid', 'Grid', 'Latitudes and longitudes', (c, on) => { c.grid = on ? last?.grid ?? 'middle' : null; }), needs('north', 'Arrows', 'To north and to east in the sky', (c, on) => { c.north = on; })),
      n && c.grid && sun && el('div', { className: 'below' }, choices('The grid', 'grid', [['middle', 'Stands still', 'Longitudes from the middle of the disc'], ['surface', 'Turns with the Sun', 'The longitudes of Carrington']], () => laid?.contents.grid, v => edit('laid', 'the grid', c => { c.grid = v; }))),
      !n && el('button', { textContent: 'Set north…', disabled: !!bad, data: { id: 'north' }, onclick: () => useTool('north') })]),
    fold('measure more', 'More', 'every', '', () => [knob('Size of texts', 'Measure', c => c.size, (c, v) => { c.size = v; }, { min: .5, max: 3, least: .2, most: 10, step: .1, digits: 1 }), tick('Cover the disc', 'the cover', c => c.cover, (c, on) => { c.cover = on; }, 'In black, as in a telescope for the corona'),
      !isBlank(laid) && flat('Take everything out', 'lay nothing', () => { relay('all that was laid over the picture', l => { l.contents = { ...NOTHING, size: l.contents.size }; l.marks = []; }); refresh(); })]),
    !isBlank(laid) && group('Take it with you', text('The full video stays without it.', 'soft'), flat('This picture as a file…', 'with still', () => oneFrame({ overlay: true })), flat('A copy of the video…', 'with copy', withCopy))];
}
/** Goes to the copies. The one that is there gets the measurements, or else the next one that is added. */
function withCopy() { measure(false); station('video'); if (copyNow()) editCopy(o => { o.overlay = true; }); else carry = true; built = ''; refresh(); }
/** Marks that are not on this picture: why, and what to do. */
function elsewhere() {
  const t = text('', 'soft'); syncs.push(() => { const n = (laid?.marks ?? []).filter((m, i) => m.frame !== s.frames[at].name && said[i]?.why).length; t.hidden = !n; t.textContent = `The gray ${n === 1 ? 'one belongs' : 'ones belong'} to another time of the day. Click on the time to go there.`; });
  return t;
}
/** One measurement: its name, what it says on its own frame, when that was, and a way to take it out. */
function markRow(m, i) {
  const kind = KINDS[m.kind], f = s.frames.findIndex(f => f.name === m.frame), is = el('b', { className: 'num' }), more = el(m.from ? 'button' : 'span', { className: m.from ? 'link soft' : 'soft num', data: { id: 'way ' + i } }), when = flat('', 'frame ' + i, () => go(f));
  const name = el('input', { type: 'text', value: m.name ?? '', placeholder: kind, title: 'A name for it, if you like', maxLength: 40, spellcheck: false, aria: { label: `${kind}: its name` }, data: { id: 'name ' + i }, onchange: () => relay('the name', l => { l.marks[i].name = name.value.trim(); }), onkeydown: e => { if (e.key === 'Enter') name.blur(); } });
  const row = el('li', {}, name, el('span', { className: 'says' }, is, more), when, cross(`Take out the ${kind.toLowerCase()}`, () => without(i)));
  if (m.from) more.onclick = () => { relay('the distance', l => { const m = l.marks[i]; m.kind = m.kind === 'surface' ? 'straight' : 'surface'; }); panel(); };
  syncs.push(() => {
    const m = laid?.marks[i]; if (!m) return; const v = ask(m), mine = m.frame === s.frames[at].name, away = !mine && said[i]?.why; if (!v.is) return v.on.then(sync);
    is.textContent = v.is.label?.[0] ?? '–'; is.title = v.is.why ? wordsOf(v.is.why) : kind === 'Area' && s.overlay.body === 'sun' ? 'Millionths of the half of the Sun that we see: this is how the size of spots is told' : ''; if (m.from) { more.textContent = m.kind === 'surface' ? 'on the surface' : 'straight across'; more.disabled = !pointsOf(m).every(isOnDisc); more.title = more.disabled ? '' : 'Measure it the other way'; } else more.textContent = v.is.label?.[1] ?? '';
    when.textContent = f < 0 ? '' : short(s.frames[f].clock); when.disabled = mine || f < 0; when.title = mine ? 'Measured on this frame' : 'Go to the frame it was measured on'; row.classList.toggle('away', !!away); row.title = away ? `Not on this picture: ${away}` : '';
  });
  return row;
}
const northText = () => { const t = el('span'); syncs.push(() => { const n = laid?.north, a = n && half(n.angle); if (n) t.textContent = `North is ${!a ? 'up' : Math.abs(a) === 180 ? 'down' : `${Math.abs(a)}° ${a < 0 ? 'left' : 'right'} of up`}${n.mirrored ? ', mirrored' : ''}`; }); return t; };
/** Where north is: the grid is turned by hand until it fits. */
function northRows() {
  const range = el('input', { type: 'range', min: -180, max: 180, step: .5, aria: { label: 'Direction of north' }, data: { id: 'turn' }, oninput: () => turnTo(+range.value) }), box = el('input', { type: 'number', min: -180, max: 360, step: .5, aria: { label: 'Direction of north, degrees clockwise from up' }, data: { id: 'turn by' }, oninput: () => { if (Math.abs(box.valueAsNumber) <= 360) turnTo(box.valueAsNumber); }, onblur: () => sync() }), flip = el('input', { type: 'checkbox', data: { id: 'flip' }, onchange: () => { const asFound = north.angle === foundNorth(north.mirrored); north.mirrored = flip.checked; const same = north.angle === north.first; turnTo(asFound ? foundNorth(north.mirrored) : north.angle); if (same) north.first = north.angle; } });
  syncs.push(() => { if (!north) return; range.value = north.angle; range.style.setProperty('--at', (north.angle + 180) / 360); if (document.activeElement !== box) box.value = north.angle; flip.checked = north.mirrored; });
  const take = () => { const { angle, mirrored, then } = north; relay('north', l => { l.north = { angle, mirrored }; l.frame = here(); if (then === 'grid') l.contents.grid = mem.measure?.contents.grid ?? 'middle'; if (then === 'north') l.contents.north = true; }); useTool(then === 'place' ? then : null); saveLaid(); };
  return [head('Where is north?'),
    text(s.overlay.body === 'moon' ? 'Turn the grid with the mouse until it fits: Tycho is at 43° south and 11° west, the middle of Mare Crisium at 17° north and 59° east.' : 'Turn the grid with the mouse until it fits: every active region has to be at the place that a map of this day tells.'), s.overlay.body === 'sun' && s.day && flat('Open a map of this day…', 'sun map', attempt(() => shell('open_sun_map', { day: s.day })), { title: 'solarmonitor.org, in your browser' }),
    el('label', { className: 'slide turn' }, el('span', { textContent: 'Turned by' }), range, box),
    el('label', { className: 'tick', title: 'East is left of north in the sky, and right of it in a mirrored picture' }, flip, 'Mirrored, as behind a star diagonal'),
    text(s.overlay.north ? 'The grid begins where the Sun’s own turning says, right to a few degrees. If the regions are on the opposite side, change “Mirrored”.' : work.running && work.doing === 'Looking how the view turned' ? 'SunLapse looks how the Sun turned on this day. In a few seconds the grid goes to about the right place.' : 'The next day begins with the same.', 'soft'),
    el('div', { className: 'pair' }, el('button', { className: 'pri', textContent: 'It fits', data: { id: 'north take' }, onclick: take }), el('button', { textContent: 'Cancel', data: { id: 'north leave' }, onclick: () => useTool(null) }), laid?.north && el('button', { textContent: 'Forget north', title: 'Then there is no grid, no arrows and no places', data: { id: 'north none' }, onclick: () => { relay('north', l => { l.north = l.contents.grid = null; l.contents.north = false; }); useTool(null); } }))];
}
/** Whether a copy, or the finished files, get the measurements. */
function laidRow() {
  const t = target; if (!s.overlay || isBlank(laid) && !state(t).overlay) return null;
  const box = el('input', { type: 'checkbox', data: { id: 'with laid' }, onchange: () => { editCopy(o => { if (box.checked) o.overlay = true; else delete o.overlay; }); panel(); } }); syncs.push(() => (box.checked = !!state(t)?.overlay));
  return el('label', { className: 'tick', title: 'The Earth for scale, rulers and marks, as you laid them over the picture' }, box, el('span', { textContent: 'With the measurements' }), el('span', { className: 'gap' }), isBlank(laid) && el('span', { className: 'soft', textContent: 'none on this day' }));
}
