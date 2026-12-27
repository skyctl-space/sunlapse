'use strict';
// The single settings of a look, how a change is shown at once and saved a moment later, and the color made by PixInsight.

// ---- changing the look -------------------------------------------------------------------------------------------------------------
let saver = 0, words = '', saving = Promise.resolve(), dialing = false, dialer = null;
const MIDDLE = { detail: 0, grain: 0, bright: 0, prom: 0, sat: 100 };
/** The adjustments of a day: with the look they began with and its sliders, if they did. */
const lookOf = v => exact({ sharpening: v.looks.sharpening.settings, color: v.looks.color.settings, start: v.start && { id: v.start.id, base: v.start.base, dials: v.start.dials } });
const lookArgs = l => exact({ sharpening: l.sharpening, color: l.color, ...(l.start && { start: l.start }) });
/** What a control changes: one half of the look, the copy that is open, the files, one picture alone, or what is laid over the pictures. */
let target = 'sharpening';
const within = (t, make) => { const was = target; target = t; try { return make(); } finally { target = was; } };
const state = t => t === 'copy' ? copyNow() : t === 'files' ? wants.files : t === 'one' ? single?.how : t === 'laid' ? laid?.contents ?? NOTHING : look[t];
/** Changes it. It is seen at once, and saved when the hand is still. */
function edit(t, what, f) {
  if (t === 'copy' || t === 'files') return editCopy(f);
  if (t === 'one') return single?.change(f);
  if (t === 'laid') return relay(what, l => f(l.contents));
  const was = copyOf({ sharpening: look.sharpening, color: look.color });
  f(look[t]); look.start = slidersAfter(look, was); touched(what);
}
/** What each of the five sliders changes in the settings. The Rust side has a test for this list (`dials.rs`). */
const WORKS = {
  detail: ['sharpening.iterations', 'sharpening.masks', 'sharpening.wavelets', 'sharpening.outside.iterations', 'sharpening.outside.mask'],
  grain: ['sharpening.denoise'], bright: ['color.all'], prom: ['sharpening.outside.light'], sat: ['color.saturation', 'color.saturated'],
};
/** After a single setting was changed: the sliders stay where they are, but for the ones that work on the same setting. These begin again in their
 *  middle, and what they did is part of the settings from now on. */
function slidersAfter(l, was) {
  if (isMiddle(l.start?.dials)) return null;
  const from = l.start.base, dials = { ...l.start.dials }, base = copyOf({ sharpening: l.sharpening, color: l.color }), get = (o, path) => path.split('.').reduce((x, k) => x?.[k], o), changed = path => !same(get(was, path) ?? null, get(l, path) ?? null);
  const own = o => !o.sharpening.outside; // the outside of the disc is treated by itself, or not, or only because of a slider
  if (changed('sharpening.outside') && [from, was, l].some(own)) [dials.prom, dials.detail] = [MIDDLE.prom, MIDDLE.detail];
  for (const id in WORKS) if (WORKS[id].some(changed)) dials[id] = MIDDLE[id];
  if (isMiddle(dials)) return null;
  for (const id in WORKS) if (dials[id] !== MIDDLE[id]) for (const path of WORKS[id]) {
    const at = path.lastIndexOf('.'), to = get(base, path.slice(0, at)), what = path.slice(at + 1), v = get(from, path); if (!to || !get(from, path.slice(0, at))) continue;
    if (v == null) delete to[what]; else to[what] = copyOf(v); // what is as usual is not written down
  }
  if (dials.prom !== MIDDLE.prom && own(from)) delete base.sharpening.outside;
  if (dialer) dialing = true; // what the sliders make of it is on its way, and has to be asked for again
  return exact({ id: 'own', base, dials });
}
function touched(what) {
  if (playing) play(false);
  unsaved = true; words = what;
  if (showing !== 'processed' && showing !== 'calibrated') showing = 'processed';
  if (compare === 'old') compare = 'new';
  sync(); path(); guide(); tools(); foot(); nudge(); later();
}
/** Moves one of the five sliders. What they make of the look it began with is worked out by the Rust side. */
function dial(id, v, what) {
  look.start ??= { id: 'own', base: exact({ sharpening: look.sharpening, color: look.color }), dials: { ...MIDDLE } };
  look.start.dials = { ...look.start.dials, [id]: v }; dialing = true; touched(what);
}
/** Asks for it, one question at a time. A slider that goes on moving needs another one. */
const dialed = () => dialer ??= (async () => {
  const from = look.start; dialing = false; if (!from) return;
  try { const r = await call('dial', { date: s.date, base: from.base, dials: from.dials }); if (look.start === from) Object.assign(look, exact({ sharpening: r.sharpening, color: r.color })); } catch (e) { dialing = true; throw e; }
})().finally(() => (dialer = null));
function later() { clearTimeout(saver); if (!pressed && unsaved) saver = setTimeout(save, 400); }
const save = attempt(() => (saving = saving.catch(() => {}).then(async () => {
  clearTimeout(saver); if (!s || !unsaved) return;
  while (dialing || dialer) await dialed();
  const old = lookArgs(saved), now = lookArgs(look), what = words; unsaved = false;
  if (same(old, now)) return refresh();
  // what is changed while this is on its way counts from here
  try { await change('adjust', now); } catch (e) { look = exact(saved); refresh(); throw e; }
  did(what, () => change('adjust', old)); refresh();
})));
const flush = async () => { await save(); await saveCopies(); await saveLaid(); };
/** Takes another look as a whole. */
const newLook = attempt(async (name, args, what) => {
  if (playing) play(false);
  await flush();
  const old = lookArgs(saved); await change(name, args);
  if (same(old, lookArgs(saved))) return refresh();
  did(what, () => change('adjust', old));
  if (showing !== 'processed') showing = 'processed';
  compare = 'new'; from = null; refresh();
});
const importLook = attempt(async () => { const file = tauri ? await shell('choose_look') : prompt(tr('adjust.import.file')); if (file) await newLook('look', { file }, tr('adjust.undo.imported')); });

// ---- controls -------------------------------------------------------------------------------------------------------------------
const digits = (n, d) => String(+n.toFixed(d));
/** The same for reading, and several of them in a row. Where a number has a comma, the row needs something else between them. */
const rounded = (n, d) => num(+n.toFixed(d) || 0), inRow = l => l.join(tr('adjust.comma'));
/** A slider with a number next to it. The slider has the usual range, the number takes everything that is possible. */
function knob(label, what, get, put, { min = 0, max = 5, step = .01, least = min, most = max, digits: d = 2, places = 4, tip = '' } = {}) {
  const t = target, id = what + ' ' + label, range = el('input', { type: 'range', min, max, step, tabIndex: -1, aria: { hidden: true } });
  const number = el('input', { type: 'number', min: least, max: most, step, aria: { label: `${what}, ${label.toLowerCase()}` }, data: { id } });
  const now = () => { const x = state(t); return x ? get(x) : null; }, set = v => edit(t, `${what}, ${label.toLowerCase()}`, x => put(x, v));
  range.oninput = () => set(+(+range.value).toFixed(d));
  number.oninput = () => { const v = number.valueAsNumber; number.toggleAttribute('data-bad', !(v >= least && v <= most)); if (v >= least && v <= most) set(v); };
  number.onblur = () => { number.removeAttribute('data-bad'); sync(); };
  number.onkeydown = e => { if (e.key === 'Enter') number.select(); };
  { const v = now(); if (v != null) number.value = digits(v, places); } // while one types in it, only this fills it when the panel is made again
  syncs.push(() => { const v = now(); if (v == null) return; range.value = v; range.style.setProperty('--at', clamp((v - min) / (max - min), 0, 1)); if (document.activeElement !== number) number.value = digits(v, places); });
  return el('label', { className: 'knob', title: tip }, el('span', { textContent: label }), range, number);
}
function tick(label, what, get, put, tip = '') {
  const t = target, box = el('input', { type: 'checkbox', data: { id: what + ' ' + label } });
  box.onchange = () => { edit(t, what, x => put(x, box.checked)); panel(); };
  syncs.push(() => { const x = state(t); if (x) box.checked = get(x); });
  return el('label', { className: 'tick', title: tip }, box, label);
}
const cross = (label, onclick) => el('button', { className: 'flat cross', title: label, aria: { label }, data: { id: label }, onclick }, icon('cross'));
/** Buttons of which one is pressed. */
function choices(label, id, list, get, put) {
  const b = list.map(([v, textContent, title = '']) => [v, el('button', { textContent, title, data: { id: `${id} ${v}` }, onclick: () => put(v) })]);
  syncs.push(() => b.forEach(([v, b]) => b.setAttribute('aria-pressed', get() === v)));
  return el('div', { className: 'seg wide', role: 'group', aria: { label } }, b.map(x => x[1]));
}
/** A part of the settings. Folded, it tells its values in a few words. */
const part = (id, title, sum, side, make) => fold(id, title, 'part', sum, () => [side && el('div', { className: 'side' }, side()), ...make()]);

const heights = new Map(), LINE = 158;
async function curveOf(tone, wide) {
  const key = JSON.stringify(tone) + wide;
  if (!heights.has(key)) { heights.set(key, await call('curve', { tone, wide, n: LINE })); drop(heights, 60); }
  return heights.get(key);
}
const svg = (tag, props = {}) => { const e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const k in props) e.setAttribute(k, props[k]); return e; };
const held = {};                                           // which point was chosen last, for each curve
/** A curve: its points are dragged, a click on a free place adds one. */
function curves(name, what, get, others) {
  const W = 326, H = 200, P = 9, box = svg('svg', { viewBox: `0 0 ${W} ${H}`, class: 'curve', role: 'group', 'aria-label': what }), kind = target;
  const wide = () => mem['wide ' + kind] ?? kind === 'sharpening';
  const X = x => P + (wide() ? x ** .4 : x) * (W - 2 * P), Y = y => H - P - y * (H - 2 * P), inX = u => (v => wide() ? v ** 2.5 : v)(clamp((u - P) / (W - 2 * P), 0, 1)), inY = v => clamp((H - P - v) / (H - 2 * P), 0, 1);
  const grid = svg('path', { class: 'grid' }), bars = svg('path', { class: 'bars' }), was = svg('path', { class: 'was' }), rest = others.map(o => svg('path', { class: 'line rest ' + o })), line = svg('path', { class: 'line ' + name }), dots = svg('g');
  box.append(bars, grid, was, ...rest, line, dots);
  const tone = () => get(look[kind]), usable = () => { const n = tone().points.length; return tone().gamma != null && n > 1 ? [0, n - 1] : [...Array(n).keys()]; };
  const trace = h => 'M' + h.map((y, i) => `${(P + i / LINE * (W - 2 * P)).toFixed(1)} ${Y(y).toFixed(1)}`).join('L');
  const lines = latest(async () => {
    const old = s.video && get(film[kind]), w = wide();
    line.setAttribute('d', trace(await curveOf(tone(), w)));
    for (const [i, o] of others.entries()) rest[i].setAttribute('d', trace(await curveOf(look[kind][o], w)));
    was.setAttribute('d', old && !same(old, tone()) ? trace(await curveOf(old, w)) : '');
  });
  const value = (label, k) => el('input', { type: 'number', min: 0, max: 1, step: .005, aria: { label }, data: { id: `${what} ${k}` } }), inBox = value(tr('adjust.point.brightIn'), 'in'), outBox = value(tr('adjust.point.brightOut'), 'out');
  const gone = flat(tr('adjust.point.remove'), what + ' remove', () => remove(held[name]));
  const move = (i, x, y) => edit(kind, what, d => {
    const p = get(d).points, near = .0005, a = i ? p[i - 1][0] + near : 0, b = i < p.length - 1 ? p[i + 1][0] - near : 1;
    p[i] = [+clamp(x, Math.min(a, b), Math.max(a, b)).toFixed(4), +clamp(y, 0, 1).toFixed(4)];
  });
  const remove = i => { if (i == null || tone().points.length < 3 || !usable().includes(i)) return; held[name] = null; edit(kind, what, d => get(d).points.splice(i, 1)); };
  const choose = i => { held[name] = i; draw(); };
  inBox.oninput = () => { const v = inBox.valueAsNumber; if (held[name] != null && v >= 0 && v <= 1) move(held[name], v, tone().points[held[name]][1]); };
  outBox.oninput = () => { const v = outBox.valueAsNumber; if (held[name] != null && v >= 0 && v <= 1) move(held[name], tone().points[held[name]][0], v); };
  inBox.onblur = outBox.onblur = () => draw();
  function draw() {
    const p = tone().points, show = usable(), h = name !== 'saturated' && facts.i === at && facts[kind]?.[wide() ? 'wide' : 'even'];
    if (!show.includes(held[name])) held[name] = null;
    bars.setAttribute('d', h ? `M${P} ${H - P}` + h.map((v, i) => `L${(P + (i + .5) / h.length * (W - 2 * P)).toFixed(1)} ${Y(Math.log1p(v * 2000) / Math.log1p(2000) * .96).toFixed(1)}`).join('') + `L${W - P} ${H - P}Z` : '');
    grid.setAttribute('d', [0, .25, .5, .75, 1].map(v => `M${X(v).toFixed(1)} ${P}V${H - P}M${P} ${Y(v)}H${W - P}`).join(''));
    while (dots.childElementCount > show.length) dots.lastChild.remove();
    while (dots.childElementCount < show.length) dots.append(svg('circle', { r: 5, tabindex: 0, role: 'slider', 'aria-valuemin': 0, 'aria-valuemax': 1 }));
    show.forEach((i, k) => {
      const c = dots.children[k]; c.setAttribute('cx', X(p[i][0])); c.setAttribute('cy', Y(p[i][1])); c.classList.toggle('held', i === held[name]);
      c.dataset.point = i; c.dataset.id = `${what} point ${i}`; c.setAttribute('aria-label', tr('adjust.point.nr', { x: k + 1, all: show.length })); c.setAttribute('aria-valuenow', digits(p[i][1], 3)); c.setAttribute('aria-valuetext', tr('adjust.point.at', { x: rounded(p[i][0], 3), y: rounded(p[i][1], 3) }));
    });
    const now = held[name] == null ? null : p[held[name]];
    for (const [b, k] of [[inBox, 0], [outBox, 1]]) { b.disabled = !now; if (document.activeElement !== b || !now) b.value = now ? digits(now[k], 4) : ''; }
    gone.disabled = !now || p.length < 3;
    lines();
  }
  const where = e => { const r = box.getBoundingClientRect(); return [(e.clientX - r.left) / r.width * W, (e.clientY - r.top) / r.height * H]; };
  const closest = (u, v) => usable().map(i => [Math.hypot(X(tone().points[i][0]) - u, Y(tone().points[i][1]) - v), i]).sort((a, b) => a[0] - b[0])[0];
  box.onpointerdown = e => {
    if (e.button) return;
    e.preventDefault();
    const [u, v] = where(e), [far, k] = closest(u, v); let i = k, du = 0, dv = 0;
    if (far <= 11) { du = X(tone().points[i][0]) - u; dv = Y(tone().points[i][1]) - v; choose(i); }
    else if (tone().gamma != null || tone().points.length > 63) return;
    else {
      const x = +inX(u).toFixed(4), all = tone().points; i = all.findIndex(p => p[0] > x); if (i < 0) i = all.length;
      if (all.some(p => Math.abs(p[0] - x) < .0005)) return;
      held[name] = i; edit(kind, what, d => get(d).points.splice(i, 0, [x, +inY(v).toFixed(4)]));
    }
    dots.children[usable().indexOf(i)]?.focus({ preventScroll: true });
    box.setPointerCapture(e.pointerId);
    box.onpointermove = m => { const [a, b] = where(m); move(i, inX(a + du), inY(b + dv)); };
  };
  box.onpointerup = box.onpointercancel = () => (box.onpointermove = null);
  box.ondblclick = e => { const [far, i] = closest(...where(e)); if (far <= 11) remove(i); };
  dots.addEventListener('focusin', e => { if (+e.target.dataset.point !== held[name]) choose(+e.target.dataset.point); });
  box.onkeydown = e => {
    const i = held[name], step = e.shiftKey ? 10 : 1, by = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (i == null || !by && !['Delete', 'Backspace', 'Escape', 'x'].includes(e.key) || e.metaKey || e.ctrlKey) return;
    e.preventDefault(); e.stopPropagation();
    if (e.key === 'Escape') { document.activeElement.blur(); choose(null); } else if (by) { const p = tone().points[i]; move(i, inX(X(p[0]) + by[0]), inY(Y(p[1]) + by[1])); } else remove(i);
  };
  const join = el('select', { aria: { label: tr('adjust.join') }, data: { id: what + ' join' }, onchange: e => { const v = e.target.value; edit(kind, what, d => { const t = get(d); if (v === 'gamma') t.gamma ??= 1; else { delete t.gamma; t.join = v; } }); panel(); } },
    [['smooth', tr('adjust.join.smooth')], ['straight', tr('adjust.join.straight')], ['akima', tr('adjust.join.akima')], ['gamma', tr('adjust.gamma')]].map(([value, textContent]) => el('option', { value, textContent })));
  const stretch = el('input', { type: 'checkbox', checked: wide(), data: { id: what + ' wide' }, onchange: e => { keep('wide ' + kind, e.target.checked); draw(); } });
  draw();                                                  // the points have to be there when the keyboard's place is given back
  syncs.push(() => { join.value = tone().gamma != null ? 'gamma' : tone().join; draw(); });
  editors.push({ draw });
  return [box, el('div', { className: 'pointline' }, el('label', {}, tr('adjust.point.in'), inBox), el('label', {}, tr('adjust.point.out'), outBox), gone),
    tone().gamma != null && knob(tr('adjust.gamma'), what, d => get(d).gamma, (d, v) => (get(d).gamma = v), { min: .2, max: 4, least: .05, most: 20 }),
    el('div', { className: 'curveline' }, join, el('label', { className: 'tick', title: tr('adjust.wide.hint') }, stretch, name === 'saturated' ? tr('adjust.wide.pale') : tr('adjust.wide.dark')))];
}
const straight = () => ({ points: [[0, 0], [1, 1]], join: 'smooth' });
const isStraight = t => t.gamma == null && t.points.every(p => p[0] === p[1]);
const toneSum = t => t.gamma != null ? tr('adjust.tone.gamma', { x: rounded(t.gamma, 2) }) : isStraight(t) ? tr('adjust.tone.straight') : count(t.points.length, 'point');

// ---- sharpening ------------------------------------------------------------------------------------------------------------------
const OUTSIDE = () => ({ sigma: 1.5, iterations: 20, mask: { sigma: 2, amount: 1.6 }, glow: 1, light: 7, faint: 20 });
const LAYERS = 6, waves = () => ({ layers: Array.from({ length: LAYERS }, (_, j) => ({ amount: [1, 2, 3, 2, 1, 1][j], noise: j < 2 ? 1 : 0 })), keep_edge: true });
const showPart = w => { shown = w; if (playing) play(false); if (showing !== 'processed' && showing !== 'calibrated') showing = 'processed'; refresh(); };
const outsidePart = d => part('Outside the disc', tr('adjust.outside'), d.outside ? tr('adjust.outside.sum', { light: rounded(d.outside.light, 1), sigma: rounded(d.outside.sigma, 2) }) : tr('adjust.outside.same'), null, () => {
  const what = tr('adjust.outside.short'), o = d => d.outside;
  return [tick(tr('adjust.outside.own'), what, d => !!d.outside, (d, on) => { if (on) d.outside = OUTSIDE(); else { delete d.outside; shown = 'both'; } }, tr('adjust.outside.own.hint')),
    ...(!d.outside ? [text(tr('adjust.outside.none'), 'soft')] : [
      el('div', { className: 'paint' }, el('span', { className: 'soft', textContent: tr('adjust.shown') }), choices(tr('adjust.shown'), 'shown', [['both', tr('adjust.shown.both'), tr('adjust.shown.both.hint')], ['disc', tr('adjust.shown.disc'), tr('adjust.shown.disc.hint')], ['outside', tr('adjust.shown.outside'), tr('adjust.shown.outside.hint')]], () => shown, showPart)),
      knob(tr('adjust.outside.light'), what, d => o(d)?.light, (d, v) => (o(d).light = v), { min: .1, max: 30, most: 1000, step: .1, digits: 1, tip: tr('adjust.outside.light.hint') }),
      knob(tr('adjust.outside.faint'), what, d => o(d)?.faint, (d, v) => (o(d).faint = v), { max: 200, most: 1000, step: 1, digits: 0, tip: tr('adjust.outside.faint.hint') }),
      knob(tr('adjust.outside.glow'), what, d => o(d)?.glow, (d, v) => (o(d).glow = v), { max: 1, tip: tr('adjust.outside.glow.hint') }),
      knob(tr('adjust.sigma'), what, d => o(d)?.sigma, (d, v) => (o(d).sigma = v), { most: 20, tip: tr('adjust.outside.sigma.hint') }),
      knob(tr('adjust.iterations'), what, d => o(d)?.iterations, (d, v) => (o(d).iterations = Math.round(v)), { max: 150, most: 500, step: 1, digits: 0, tip: tr('adjust.outside.iterations.hint') }),
      knob(tr('adjust.detailSize'), what, d => o(d)?.mask.sigma, (d, v) => (o(d).mask.sigma = v), { most: 100, tip: tr('adjust.outside.size.hint') }),
      knob(tr('adjust.outside.detail'), what, d => o(d)?.mask.amount, (d, v) => (o(d).mask.amount = v), { most: 100, tip: tr('adjust.outside.detail.hint') }),
      knob(tr('adjust.outside.share'), what, d => o(d)?.share ?? 1, (d, v) => { if (v < 1) o(d).share = v; else delete o(d).share; }, { max: 1, tip: tr('adjust.outside.share.hint') }),
    ])];
});
/** The details by size: a slider for how strong, and a number for the noise limit. */
const waveletPart = d => part('Wavelets', tr('adjust.wavelets'), d.wavelets ? inRow(d.wavelets.layers.map(l => rounded(l.amount, 1))) : tr('adjust.wavelets.off'), null, () => {
  const what = tr('adjust.wavelets'), layer = (_, j) => {
    const size = 2 ** j, name = tr('adjust.wavelets.px', { x: size }), row = knob(name, what, d => d.wavelets?.layers[j]?.amount, (d, v) => (d.wavelets.layers[j].amount = v), { max: 15, most: 100, step: .1, digits: 2, tip: tr('adjust.wavelets.hint', { n: size }) });
    const limit = knob(tr('adjust.wavelets.limitOf', { size: name }), what, d => d.wavelets?.layers[j]?.noise, (d, v) => (d.wavelets.layers[j].noise = v), { max: 10, most: 20, step: .5, digits: 2 }).querySelector('input[type=number]');
    limit.title = tr('adjust.wavelets.limit.hint');
    row.classList.add('wave'); row.append(limit); return row;
  };
  return [tick(tr('adjust.wavelets.use'), what, d => !!d.wavelets, (d, on) => { if (on) d.wavelets = waves(); else delete d.wavelets; }, tr('adjust.wavelets.use.hint')),
    ...(!d.wavelets ? [text(tr('adjust.wavelets.none'), 'soft')] : [
      el('div', { className: 'knob wave heads' }, el('span', { textContent: tr('adjust.detailSize') }), el('span', { textContent: tr('adjust.wavelets.strength') }), el('span', { textContent: tr('adjust.wavelets.limit') })),
      ...d.wavelets.layers.map(layer),
      tick(tr('adjust.wavelets.edge'), what, d => !!d.wavelets?.keep_edge, (d, v) => (d.wavelets.keep_edge = v), tr('adjust.wavelets.edge.hint'))])];
});
const maskPart = d => part('Unsharp masks', tr('adjust.masks'), d.masks.length ? tr('adjust.masks.sum', { x: d.masks.length, sigmas: inRow(d.masks.map(m => rounded(m.sigma, 1))) }) : tr('adjust.masks.off'), () => flat(tr('adjust.add'), 'add mask', () => { edit('sharpening', tr('adjust.undo.mask'), d => d.masks.push({ sigma: 1.3, amount: 1 })); panel(); }), () => [
  ...d.masks.map((m, i) => { const what = tr('adjust.mask', { x: i + 1 }); return el('div', { className: 'sub' },
    el('div', { className: 'name' }, el('h4', { textContent: what }), tick(tr('adjust.mask.adaptive'), what, d => !!d.masks[i]?.adaptive, (d, on) => { if (on) d.masks[i].adaptive = { dark: 1, threshold: .1, width: .05 }; else delete d.masks[i].adaptive; }), cross(tr('adjust.mask.remove', { x: i + 1 }), () => { edit('sharpening', tr('adjust.mask.removed', { x: i + 1 }), d => d.masks.splice(i, 1)); panel(); })),
    knob(tr('adjust.sigma'), what, d => d.masks[i]?.sigma, (d, v) => (d.masks[i].sigma = v), { most: 100, tip: tr('adjust.mask.sigma.hint') }),
    knob(tr('adjust.amount'), what, d => d.masks[i]?.amount, (d, v) => (d.masks[i].amount = v), { most: 100, tip: tr('adjust.mask.amount.hint') }),
    ...(m.adaptive ? [knob(tr('adjust.mask.dark'), what, d => d.masks[i]?.adaptive?.dark, (d, v) => (d.masks[i].adaptive.dark = v), { most: 100, tip: tr('adjust.mask.dark.hint') }),
      knob(tr('adjust.mask.limit'), what, d => d.masks[i]?.adaptive?.threshold, (d, v) => (d.masks[i].adaptive.threshold = v), { max: 1, step: .005, digits: 3, tip: tr('adjust.mask.limit.hint') }),
      knob(tr('adjust.mask.width'), what, d => d.masks[i]?.adaptive?.width, (d, v) => (d.masks[i].adaptive.width = v), { max: .5, most: 1, step: .005, digits: 3, tip: tr('adjust.mask.width.hint') })] : [])); }),
  !d.masks.length && text(d.wavelets ? tr('adjust.masks.none.wavelets') : tr('adjust.masks.none'), 'soft')]);
const sharpeningParts = d => [
  part('Noise', tr('adjust.noise'), d.denoise ? tr('adjust.noise.sum', { x: rounded(d.denoise, 2) }) : tr('adjust.noise.off'), null, () => [knob(tr('adjust.noise.reduction'), tr('adjust.noise'), d => d.denoise ?? 0, (d, v) => { if (v > 0) d.denoise = v; else delete d.denoise; }, { max: 3, most: 5, step: .05, tip: tr('adjust.noise.hint') })]),
  part('Deconvolution', tr('adjust.deconvolution'), d.iterations ? tr('adjust.deconvolution.sum', { sigma: rounded(d.sigma, 2), iterations: count(d.iterations, 'iteration') }) : tr('adjust.deconvolution.off'), null, () => [
    knob(tr('adjust.sigma'), tr('adjust.deconvolution'), d => d.sigma, (d, v) => (d.sigma = v), { most: 20, tip: tr('adjust.deconvolution.sigma.hint') }),
    knob(tr('adjust.iterations'), tr('adjust.deconvolution'), d => d.iterations, (d, v) => (d.iterations = Math.round(v)), { max: 150, most: 500, step: 1, digits: 0, tip: tr('adjust.deconvolution.iterations.hint') }),
    tick(tr('adjust.ringing'), tr('adjust.ringing'), d => d.prevent_ringing, (d, v) => (d.prevent_ringing = v), tr('adjust.ringing.hint'))]),
  waveletPart(d), maskPart(d),
  part('Tone curve', tr('adjust.tone'), d.dark ? tr('adjust.tone.lifted', { curve: toneSum(d.tone) }) : toneSum(d.tone), () => flat(tr('adjust.reset'), 'reset tone', () => { held.tone = null; edit('sharpening', tr('adjust.undo.tone'), d => (d.tone = straight())); panel(); }), () => [...curves('tone', tr('adjust.tone'), d => d.tone, []),
    (s.hdr && s.subject !== 'sun' || d.dark > 0) && knob(tr('adjust.tone.dark'), tr('adjust.tone'), d => d.dark ?? 0, (d, v) => { if (v > 0) d.dark = v; else delete d.dark; }, { max: 1000, most: 100000, step: 1, digits: 0, tip: tr('adjust.tone.dark.hint') })]),
  s.subject === 'sun' && outsidePart(d),
  part('Brightness before sharpening', tr('adjust.stretch'), d.normalize ? tr('adjust.stretch.on') : tr('adjust.stretch.off'), null, () => [
    tick(tr('adjust.stretch.use'), tr('adjust.stretch.short'), d => !!d.normalize, (d, on) => { if (on) d.normalize = { min: 0, max: 1 }; else delete d.normalize; }, tr('adjust.stretch.hint')),
    ...(d.normalize ? [knob(tr('adjust.stretch.min'), tr('adjust.stretch.short'), d => d.normalize?.min, (d, v) => (d.normalize.min = v), { min: -.5, max: .5, least: -10, most: 10 }), knob(tr('adjust.stretch.max'), tr('adjust.stretch.short'), d => d.normalize?.max, (d, v) => (d.normalize.max = v), { min: .5, max: 2, least: -10, most: 10 })] : [])]),
];

// ---- color -----------------------------------------------------------------------------------------------------------------------
let channel = 'all';
const CHANNELS = { all: tr('adjust.channel.all'), red: tr('adjust.channel.red'), green: tr('adjust.channel.green'), blue: tr('adjust.channel.blue'), saturated: tr('adjust.channel.saturated') };
const TITLES = { all: tr('adjust.channel.all.hint'), saturated: tr('adjust.channel.saturated.hint') };
/** The curves that make a color, without what else is in a look. */
const tintOf = c => ({ all: c.all, red: c.red, green: c.green, blue: c.blue });
/** The colors of the looks to start with, each once. */
const tints = () => looks.filter(l => !l.color.pixinsight).filter((l, i, list) => !list.slice(i + 1).some(o => same(tintOf(o.color), tintOf(l.color))));
const colorParts = d => [
  s.colored && part('White balance', tr('adjust.balance'), inRow((d.balance ?? [1, 1, 1]).map(v => rounded(v, 2))), () => [
      s.balance && flat(tr('adjust.balance.auto'), 'auto white balance', () => edit('color', tr('adjust.undo.balance'), d => (d.balance = [...s.balance])), { title: s.subject === 'planet' ? tr('adjust.balance.auto.planet') : tr('adjust.balance.auto.hint') }),
      flat(tr('adjust.balance.none'), 'no white balance', () => edit('color', tr('adjust.undo.balance'), d => (d.balance = [1, 1, 1])))], () => [
    ...['red', 'green', 'blue'].map((c, i) => knob(CHANNELS[c], tr('adjust.balance'), d => d.balance?.[i] ?? 1, (d, v) => (d.balance = Object.assign([...(d.balance ?? [1, 1, 1])], { [i]: v })), { min: .3, max: 2.5, least: .05, most: 20, tip: tr('adjust.balance.hint.' + c) })),
    knob(tr('adjust.saturation'), tr('adjust.balance'), d => d.saturation ?? 1, (d, v) => (d.saturation = v), { max: 3, most: 5, tip: tr('adjust.saturation.hint') }),
    (s.sky || d.sky) && tick(tr('adjust.sky'), tr('adjust.balance'), d => !!d.sky, (d, on) => { if (on) d.sky = [...s.sky]; else delete d.sky; }, tr('adjust.sky.hint'))]),
  part('Color curves', tr('adjust.curves'), Object.keys(CHANNELS).every(c => isStraight(d[c])) ? tr('adjust.curves.straight') : Object.keys(CHANNELS).filter(c => !isStraight(d[c])).map(c => CHANNELS[c].toLowerCase()).join(', '), () => [
      tints().length > 1 && el('select', { aria: { label: tr('adjust.tint') }, title: tr('adjust.tint.hint'), data: { id: 'tint' }, onchange: e => { const l = tints().find(l => l.id === e.target.value); e.target.selectedIndex = 0; edit('color', tr('adjust.undo.curves'), d => Object.assign(d, exact(tintOf(l.color)))); panel(); } },
        el('option', { textContent: tr('adjust.tint.from'), value: '', selected: true, disabled: true }), tints().map(l => el('option', { textContent: fromRust(l.name), value: l.id }))),
      flat(tr('adjust.reset'), 'reset ' + channel, () => { held[channel] = null; edit('color', tr('adjust.undo.curves'), d => (d[channel] = straight())); panel(); })], () => [
    el('div', { className: 'seg wide', role: 'group', aria: { label: tr('adjust.curve') } }, Object.entries(CHANNELS).map(([c, t]) => el('button', { className: c, textContent: t, title: TITLES[c] ?? '', aria: { pressed: c === channel }, data: { id: 'channel ' + c }, onclick: () => { channel = c; panel(); } }))),
    ...curves(channel, tr('adjust.curve.of.' + channel), d => d[channel], channel === 'saturated' ? [] : ['red', 'green', 'blue'].filter(c => c !== channel))]),
  part('Local contrast', tr('adjust.contrasts'), d.contrast.length ? tr('adjust.contrasts.sum', { x: d.contrast.length, radii: inRow(d.contrast.map(c => rounded(c.radius, 0))) }) : tr('adjust.contrasts.off'), () => flat(tr('adjust.add'), 'add contrast', () => { edit('color', tr('adjust.undo.contrast'), d => d.contrast.push({ radius: 60, limit: 1.5, amount: .2 })); panel(); }), () => [
    ...d.contrast.map((c, i) => { const what = tr('adjust.contrast', { x: i + 1 }); return el('div', { className: 'sub' },
      el('div', { className: 'name' }, el('h4', { textContent: what }), cross(tr('adjust.contrast.remove', { x: i + 1 }), () => { edit('color', tr('adjust.contrast.removed', { x: i + 1 }), d => d.contrast.splice(i, 1)); panel(); })),
      knob(tr('adjust.contrast.radius'), what, d => d.contrast[i]?.radius, (d, v) => (d.contrast[i].radius = v), { min: 8, max: 300, least: 1, most: 500, step: 1, digits: 0, tip: tr('adjust.contrast.radius.hint') }),
      knob(tr('adjust.amount'), what, d => d.contrast[i]?.amount, (d, v) => (d.contrast[i].amount = v), { max: 1, tip: tr('adjust.contrast.amount.hint') }),
      knob(tr('adjust.contrast.limit'), what, d => d.contrast[i]?.limit, (d, v) => (d.contrast[i].limit = v), { min: 1, max: 10, most: 64, step: .1, digits: 1, tip: tr('adjust.contrast.limit.hint') })); }),
    !d.contrast.length && text(tr('adjust.contrasts.none'), 'soft')]),
];

// ---- color with PixInsight ---------------------------------------------------------------------------------------------------------
let wish = '', howTo = null;                               // what was chosen before there is a process icon; whether the steps are open
/** What colors the picture: SunLapse (''), a process icon of PixInsight ('alone'), or one after the other ('after'). */
const painter = () => { const p = look.color.pixinsight; return p ? p.alone ? 'alone' : 'after' : wish; };
function paintWith(w) {
  const p = look.color.pixinsight, last = p || mem.process?.date === s.date && mem.process.process;
  if (p) keep('process', { date: s.date, process: exact(p) }); // to come back to it
  wish = last ? '' : w; showing = 'processed';
  if (last && (p || w)) edit('color', w ? tr('adjust.undo.painted') : tr('adjust.undo.unpainted'), d => { if (w) d.pixinsight = { ...last, alone: w === 'alone' }; else delete d.pixinsight; });
  refresh();
}
const chooseIcons = attempt(async () => {
  const file = await pickPath('icons', tr('adjust.icons.pick')); if (!file) return;
  if (playing) play(false);
  await flush(); const old = lookArgs(saved), alone = painter() !== 'after';
  await change('process', { file, alone }); wish = ''; howTo = null; showing = 'processed'; compare = 'new';
  did(tr('adjust.undo.process'), () => change('adjust', old)); refresh();
});
const tryOne = attempt(async () => { showing = 'processed'; compare = 'new'; await start('try', { date: s.date, frame: s.frames[at].name }); });
const openThere = attempt(async () => { await flush(); await shell('open_in_pixinsight', { date: s.date, frame: s.frames[at].name, alone: painter() !== 'after' }); });
const painters = () => el('div', { className: 'paint' }, el('span', { className: 'soft', textContent: tr('adjust.painter') }),
  choices(tr('adjust.painter'), 'paint', [['', 'SunLapse', tr('adjust.painter.own.hint')], ['alone', 'PixInsight', tr('adjust.painter.alone.hint')], ['after', tr('adjust.painter.after'), tr('adjust.painter.after.hint')]], painter, w => w !== painter() && paintWith(w)));
function processPart() {
  const w = painter(), p = look.color.pixinsight, icons = s.looks.color.process?.icons || [], b = t => el('b', { textContent: t }), change = tr('adjust.icons.change'), choose = tr('adjust.icons.choose');
  const one = el('button', { textContent: tr('adjust.try'), data: { id: 'try' }, onclick: tryOne });
  syncs.push(() => {
    const has = !unsaved && made(at, s.keys.new.processed), on = isBusy() && work.trying;
    one.disabled = !p || !s.pixinsight || isBusy() || has; one.textContent = on ? tr('adjust.trying') : tr('adjust.try');
    one.title = !p ? tr('adjust.try.none') : has ? tr('adjust.try.has') : isBusy() && !on ? tr('adjust.try.busy') : tr('adjust.try.hint');
  });
  return el('div', { className: 'note' },
    !s.pixinsight && el('p', { className: 'amber' }, tr('adjust.pixinsight.none'), ' ', el('button', { className: 'link', textContent: tr('adjust.pixinsight.choose'), data: { id: 'where' }, onclick: () => settings() })),
    p ? el('div', { className: 'line' }, el('b', { className: 'cut', textContent: p.from ?? tr('adjust.icon'), title: p.from ?? '' }), icons.length > 1
      ? el('select', { aria: { label: tr('adjust.icon') }, data: { id: 'process' }, onchange: e => { edit('color', tr('adjust.undo.process'), d => (d.pixinsight.icon = e.target.value)); panel(); } }, icons.map(i => el('option', { textContent: i, value: i, selected: i === p.icon })))
      : el('span', { className: 'soft cut', textContent: p.icon }), el('span', { className: 'gap' }), flat(change, 'icons', chooseIcons, { title: tr('adjust.icons.hint') }))
      : el('button', { textContent: choose, title: tr('adjust.icons.hint'), data: { id: 'icons' }, onclick: chooseIcons }),
    text((w === 'after' ? tr('adjust.gets.color') : s.colored ? tr('adjust.gets.recorded') : tr('adjust.gets.gray')) + (p ? ' ' + (p.alone ? tr('adjust.slow.alone') : tr('adjust.slow.after')) : ''), 'soft'),
    el('div', { className: 'pair' }, el('button', { textContent: tr('adjust.open'), title: tr('adjust.open.hint'), disabled: !s.pixinsight, data: { id: 'open there' }, onclick: openThere }), one),
    el('details', { className: 'how', open: howTo ?? !p, ontoggle: e => (howTo = e.target.open === !p ? null : e.target.open) }, el('summary', { data: { id: 'how' } }, icon('down'), tr('adjust.how')), // PixInsight speaks English only: its menus are not translated
      el('ol', {}, el('li', {}, trParts('adjust.how.open', { button: b(tr('adjust.open')) })),
        el('li', {}, tr('adjust.how.work')),
        el('li', {}, trParts('adjust.how.icon', { menu: b('Load History Explorer') })),
        el('li', {}, trParts('adjust.how.save', { menu: b('Process, Process Icons, Save Process Icons') })),
        el('li', {}, trParts('adjust.how.take', { button: b((p ? change : choose).replace('…', '')) })))));
}

// ---- the versions of the settings ---------------------------------------------------------------------------------------------------
/** What was used before, where these settings came from, and their file. */
function versions(k) {
  const v = s.looks[k], list = [...(k === 'color' && (v.now === 0 || v.video === 0) ? [{ number: 0 }] : []), ...v.versions].reverse(), one = list.find(x => x.number === v.now);
  const full = x => [...(x.number ? [x.number, x.from ? tr('adjust.version.from', { name: x.from }) : tr('adjust.version.here'), when(x.loaded, true), x.icon && tr('adjust.version.icon', { name: x.icon })] : [tr('adjust.version.first')]), s.video && x.number === v.video && tr('adjust.version.film')].filter(Boolean).join(', ');
  return el('div', { className: 'versions' },
    list.length > 1 ? el('select', { aria: { label: tr('adjust.version.list.' + k) }, data: { id: 'version ' + k }, onchange: e => newLook('use', { [k]: +e.target.value }, tr('adjust.undo.version.' + k, { x: e.target.value })) }, !one && el('option', { textContent: tr('adjust.version.choose'), value: '', selected: true, disabled: true }), list.map(x => el('option', { value: x.number, textContent: full(x), selected: x === one })))
      : one && text(one.number ? tr('adjust.version', { what: full(one) }) : full(one), 'soft'),
    el('div', { className: 'line' }, flat(tr('adjust.import'), 'import ' + k, importLook, { title: k === 'color' ? tr('adjust.import.color') : tr('adjust.import.sharpening') }),
      one?.number > 0 && flat(tr('adjust.file'), 'show ' + k, attempt(async () => { await flush(); await shell('reveal', { date: s.date, what: k }); }), { title: tr('adjust.file.' + OS) })),
    v.icons.length > 1 && el('label', { className: 'row' }, el('span', { textContent: tr('adjust.icon') }), el('select', { data: { id: 'icon' }, onchange: e => newLook('icon', { icon: e.target.value }, tr('adjust.undo.process')) }, v.icons.map(i => el('option', { textContent: i, value: i, selected: i === v.icon })))),
    v.error && text(`${tr('adjust.version.unread')} ${wordsOf(v.error)}`, 'amber'),
    v.left_out?.length > 0 && text(tr('adjust.version.left', { list: v.left_out.map(fromRust).join(', ') }), 'amber'));
}
// a slider is saved when it is let go
$('panel').addEventListener('pointerdown', () => (pressed = true));
for (const e of ['pointerup', 'pointercancel', 'blur']) addEventListener(e, () => { if (!pressed) return; pressed = false; if (s && unsaved) nudge(); later(); laterCopies(); laterLaid(); setTimeout(() => { if (s && !pressed) panel(); }, 60); }); // the click comes after it
