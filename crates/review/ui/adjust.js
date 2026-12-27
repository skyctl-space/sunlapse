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
const importLook = attempt(async () => { const file = tauri ? await shell('choose_look') : prompt('Settings file'); if (file) await newLook('look', { file }, 'the imported settings'); });

// ---- controls -------------------------------------------------------------------------------------------------------------------
const digits = (n, d) => String(+n.toFixed(d));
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
const part = (title, sum, side, make) => fold(title, title, 'part', sum, () => [side && el('div', { className: 'side' }, side()), ...make()]);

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
  const value = (label, k) => el('input', { type: 'number', min: 0, max: 1, step: .005, aria: { label }, data: { id: `${what} ${k}` } }), inBox = value('Brightness in', 'in'), outBox = value('Brightness out', 'out');
  const gone = flat('Remove point', what + ' remove', () => remove(held[name]));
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
      c.dataset.point = i; c.dataset.id = `${what} point ${i}`; c.setAttribute('aria-label', `Point ${k + 1} of ${show.length}`); c.setAttribute('aria-valuenow', digits(p[i][1], 3)); c.setAttribute('aria-valuetext', `in ${digits(p[i][0], 3)}, out ${digits(p[i][1], 3)}`);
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
  const join = el('select', { aria: { label: 'Kind of curve' }, data: { id: what + ' join' }, onchange: e => { const v = e.target.value; edit(kind, what, d => { const t = get(d); if (v === 'gamma') t.gamma ??= 1; else { delete t.gamma; t.join = v; } }); panel(); } },
    [['smooth', 'Smooth'], ['straight', 'Straight lines'], ['akima', 'Smooth, tighter'], ['gamma', 'Gamma']].map(([value, textContent]) => el('option', { value, textContent })));
  const stretch = el('input', { type: 'checkbox', checked: wide(), data: { id: what + ' wide' }, onchange: e => { keep('wide ' + kind, e.target.checked); draw(); } });
  draw();                                                  // the points have to be there when the keyboard's place is given back
  syncs.push(() => { join.value = tone().gamma != null ? 'gamma' : tone().join; draw(); });
  editors.push({ draw });
  return [box, el('div', { className: 'pointline' }, el('label', {}, 'In', inBox), el('label', {}, 'Out', outBox), gone),
    tone().gamma != null && knob('Gamma', what, d => get(d).gamma, (d, v) => (get(d).gamma = v), { min: .2, max: 4, least: .05, most: 20 }),
    el('div', { className: 'curveline' }, join, el('label', { className: 'tick', title: 'Gives the lower part more room in this drawing. The curve stays the same.' }, stretch, name === 'saturated' ? 'Widen the pale part' : 'Widen the dark part'))];
}
const straight = () => ({ points: [[0, 0], [1, 1]], join: 'smooth' });
const isStraight = t => t.gamma == null && t.points.every(p => p[0] === p[1]);
const toneSum = t => t.gamma != null ? `gamma ${digits(t.gamma, 2)}` : isStraight(t) ? 'straight' : count(t.points.length, 'point');

// ---- sharpening ------------------------------------------------------------------------------------------------------------------
const OUTSIDE = () => ({ sigma: 1.5, iterations: 20, mask: { sigma: 2, amount: 1.6 }, glow: 1, light: 7, faint: 20 });
const LAYERS = 6, waves = () => ({ layers: Array.from({ length: LAYERS }, (_, j) => ({ amount: [1, 2, 3, 2, 1, 1][j], noise: j < 2 ? 1 : 0 })), keep_edge: true });
const showPart = w => { shown = w; if (playing) play(false); if (showing !== 'processed' && showing !== 'calibrated') showing = 'processed'; refresh(); };
const outsidePart = d => part('Outside the disc', d.outside ? `light ${digits(d.outside.light, 1)}, sigma ${digits(d.outside.sigma, 2)}` : 'as the disc', null, () => {
  const what = 'Outside', o = d => d.outside;
  return [tick('Adjust it on its own', what, d => !!d.outside, (d, on) => { if (on) d.outside = OUTSIDE(); else { delete d.outside; shown = 'both'; } }, 'The prominences and the sky get their own sharpening and brightness. All the rest then changes only the disc'),
    ...(!d.outside ? [text('The prominences and the sky are sharpened like the disc.', 'soft')] : [
      el('div', { className: 'paint' }, el('span', { className: 'soft', textContent: 'Show' }), choices('Show', 'shown', [['both', 'Both', 'The whole picture'], ['disc', 'Disc', 'Only the disc, while you adjust. The video always has both'], ['outside', 'Outside', 'Only what is outside the disc, while you adjust. The video always has both']], () => shown, showPart)),
      knob('Brightness', what, d => o(d)?.light, (d, v) => (o(d).light = v), { min: .1, max: 30, most: 1000, step: .1, digits: 1, tip: 'How many times brighter than the disc it is shown' }),
      knob('Faint parts', what, d => o(d)?.faint, (d, v) => (o(d).faint = v), { max: 200, most: 1000, step: 1, digits: 0, tip: 'How much more the faintest parts are lightened than the bright ones' }),
      knob('Glow off', what, d => o(d)?.glow, (d, v) => (o(d).glow = v), { max: 1, tip: 'How much of the glow around the disc is taken off: 0 nothing, 1 all of it' }),
      knob('Sigma', what, d => o(d)?.sigma, (d, v) => (o(d).sigma = v), { most: 20, tip: 'Deconvolution: how wide the blur is that is taken out, in pixels' }),
      knob('Iterations', what, d => o(d)?.iterations, (d, v) => (o(d).iterations = Math.round(v)), { max: 150, most: 500, step: 1, digits: 0, tip: 'Deconvolution: how far it goes. 0 leaves it out' }),
      knob('Detail size', what, d => o(d)?.mask.sigma, (d, v) => (o(d).mask.sigma = v), { most: 100, tip: 'Unsharp mask: the size of the details, in pixels' }),
      knob('Detail', what, d => o(d)?.mask.amount, (d, v) => (o(d).mask.amount = v), { most: 100, tip: 'Unsharp mask: 1 does nothing, more sharpens, less blurs' }),
      knob('Share', what, d => o(d)?.share ?? 1, (d, v) => { if (v < 1) o(d).share = v; else delete o(d).share; }, { max: 1, tip: 'How much of all this is seen: 1 is all of it, 0 leaves it like the disc' }),
    ])];
});
/** The details by size: a slider for how strong, and a number for the noise limit. */
const waveletPart = d => part('Wavelets', d.wavelets ? d.wavelets.layers.map(l => digits(l.amount, 1)).join(', ') : 'off', null, () => {
  const what = 'Wavelets', layer = (_, j) => {
    const size = 2 ** j, name = `${size} px`, row = knob(name, what, d => d.wavelets?.layers[j]?.amount, (d, v) => (d.wavelets.layers[j].amount = v), { max: 15, most: 100, step: .1, digits: 2, tip: `Details about ${size} ${size === 1 ? 'pixel' : 'pixels'} wide: 1 leaves them, more makes them stronger, 0 takes them out` });
    const limit = knob('Noise limit ' + name, what, d => d.wavelets?.layers[j]?.noise, (d, v) => (d.wavelets.layers[j].noise = v), { max: 10, most: 20, step: .5, digits: 2 }).querySelector('input[type=number]');
    limit.title = 'Holds back what is not larger than so many times the noise. 0 lets everything pass';
    row.classList.add('wave'); row.append(limit); return row;
  };
  return [tick('Use them', what, d => !!d.wavelets, (d, on) => { if (on) d.wavelets = waves(); else delete d.wavelets; }, 'Makes details stronger or weaker by their size'),
    ...(!d.wavelets ? [text('Sharpen by the size of the details. Good for planets.', 'soft')] : [
      el('div', { className: 'knob wave heads' }, el('span', { textContent: 'Detail size' }), el('span', { textContent: 'Strength' }), el('span', { textContent: 'Noise limit' })),
      ...d.wavelets.layers.map(layer),
      tick('Protect the edge', what, d => !!d.wavelets?.keep_edge, (d, v) => (d.wavelets.keep_edge = v), 'No dark ring around the disc, and no bright rim in it')])];
});
const maskPart = d => part('Unsharp masks', d.masks.length ? `${d.masks.length}, sigma ${d.masks.map(m => digits(m.sigma, 1)).join(', ')}` : 'none', () => flat('Add', 'add mask', () => { edit('sharpening', 'a new mask', d => d.masks.push({ sigma: 1.3, amount: 1 })); panel(); }), () => [
  ...d.masks.map((m, i) => { const what = `Mask ${i + 1}`; return el('div', { className: 'sub' },
    el('div', { className: 'name' }, el('h4', { textContent: what }), tick('Other amount in the dark', what, d => !!d.masks[i]?.adaptive, (d, on) => { if (on) d.masks[i].adaptive = { dark: 1, threshold: .1, width: .05 }; else delete d.masks[i].adaptive; }), cross(`Remove mask ${i + 1}`, () => { edit('sharpening', what + ' removed', d => d.masks.splice(i, 1)); panel(); })),
    knob('Sigma', what, d => d.masks[i]?.sigma, (d, v) => (d.masks[i].sigma = v), { most: 100, tip: 'The size of the details, in pixels' }),
    knob('Amount', what, d => d.masks[i]?.amount, (d, v) => (d.masks[i].amount = v), { most: 100, tip: '1 does nothing, more sharpens, less blurs' }),
    ...(m.adaptive ? [knob('In the dark', what, d => d.masks[i]?.adaptive?.dark, (d, v) => (d.masks[i].adaptive.dark = v), { most: 100, tip: 'The amount for parts darker than the limit' }),
      knob('Limit', what, d => d.masks[i]?.adaptive?.threshold, (d, v) => (d.masks[i].adaptive.threshold = v), { max: 1, step: .005, digits: 3, tip: 'The brightness, 0 to 1, where one amount goes over into the other' }),
      knob('Transition', what, d => d.masks[i]?.adaptive?.width, (d, v) => (d.masks[i].adaptive.width = v), { max: .5, most: 1, step: .005, digits: 3, tip: 'How gradual that is' })] : [])); }),
  !d.masks.length && text(d.wavelets ? 'None. The deconvolution and the wavelets sharpen.' : 'None. The deconvolution is all that sharpens.', 'soft')]);
const sharpeningParts = d => [
  part('Noise', d.denoise ? `reduction ${digits(d.denoise, 2)}` : 'left as it is', null, () => [knob('Reduction', 'Noise', d => d.denoise ?? 0, (d, v) => { if (v > 0) d.denoise = v; else delete d.denoise; }, { max: 3, most: 5, step: .05, tip: 'Averages places that look the same, before anything is sharpened. 0 leaves the noise, 1 is usual' })]),
  part('Deconvolution', d.iterations ? `sigma ${digits(d.sigma, 2)}, ${count(d.iterations, 'iteration')}` : 'off', null, () => [
    knob('Sigma', 'Deconvolution', d => d.sigma, (d, v) => (d.sigma = v), { most: 20, tip: 'How wide the blur is that is taken out, in pixels' }),
    knob('Iterations', 'Deconvolution', d => d.iterations, (d, v) => (d.iterations = Math.round(v)), { max: 150, most: 500, step: 1, digits: 0, tip: 'How far it goes. 0 leaves it out' }),
    tick('Prevent ringing', 'Prevent ringing', d => d.prevent_ringing, (d, v) => (d.prevent_ringing = v), 'Avoids dark rims around parts that are fully white')]),
  waveletPart(d), maskPart(d),
  part('Tone curve', toneSum(d.tone) + (d.dark ? ', dark lifted' : ''), () => flat('Reset', 'reset tone', () => { held.tone = null; edit('sharpening', 'the tone curve', d => (d.tone = straight())); panel(); }), () => [...curves('tone', 'Tone curve', d => d.tone, []),
    (s.hdr && s.subject !== 'sun' || d.dark > 0) && knob('Lift the dark', 'Tone curve', d => d.dark ?? 0, (d, v) => { if (v > 0) d.dark = v; else delete d.dark; }, { max: 1000, most: 100000, step: 1, digits: 0, tip: 'Before the curve: brings up what only the long exposures show. 0 leaves it dark' })]),
  s.subject === 'sun' && outsidePart(d),
  part('Brightness before sharpening', d.normalize ? 'stretched' : 'as recorded', null, () => [
    tick('Stretch every frame to the same range', 'Stretch', d => !!d.normalize, (d, on) => { if (on) d.normalize = { min: 0, max: 1 }; else delete d.normalize; }, 'The darkest pixel of a frame gets the first value, the brightest the second'),
    ...(d.normalize ? [knob('Darkest', 'Stretch', d => d.normalize?.min, (d, v) => (d.normalize.min = v), { min: -.5, max: .5, least: -10, most: 10 }), knob('Brightest', 'Stretch', d => d.normalize?.max, (d, v) => (d.normalize.max = v), { min: .5, max: 2, least: -10, most: 10 })] : [])]),
];

// ---- color -----------------------------------------------------------------------------------------------------------------------
let channel = 'all';
const CHANNELS = { all: 'All', red: 'Red', green: 'Green', blue: 'Blue', saturated: 'Sat' };
const TITLES = { all: 'The three colors alike', saturated: 'Saturation: how strong a color becomes for how strong it is' };
/** The curves that make a color, without what else is in a look. */
const tintOf = c => ({ all: c.all, red: c.red, green: c.green, blue: c.blue });
/** The colors of the looks to start with, each once. */
const tints = () => looks.filter(l => !l.color.pixinsight).filter((l, i, list) => !list.slice(i + 1).some(o => same(tintOf(o.color), tintOf(l.color))));
const colorParts = d => [
  s.colored && part('White balance', (d.balance ?? [1, 1, 1]).map(v => digits(v, 2)).join(', '), () => [
      s.balance && flat('Auto', 'auto white balance', () => edit('color', 'the white balance', d => (d.balance = [...s.balance])), { title: s.subject === 'planet' ? 'Gives the planet its real color, if its name is in the names of the files or folders. Otherwise it takes out the green cast of the camera' : 'Takes out the green cast of the camera, measured in all frames' }),
      flat('As recorded', 'no white balance', () => edit('color', 'the white balance', d => (d.balance = [1, 1, 1])))], () => [
    ...['Red', 'Green', 'Blue'].map((c, i) => knob(c, 'White balance', d => d.balance?.[i] ?? 1, (d, v) => (d.balance = Object.assign([...(d.balance ?? [1, 1, 1])], { [i]: v })), { min: .3, max: 2.5, least: .05, most: 20, tip: `What the ${c.toLowerCase()} of every frame is multiplied by` })),
    knob('Saturation', 'White balance', d => d.saturation ?? 1, (d, v) => (d.saturation = v), { max: 3, most: 5, tip: '1 keeps the colors as strong as they are, 0 makes the picture gray' }),
    (s.sky || d.sky) && tick('Black sky', 'White balance', d => !!d.sky, (d, on) => { if (on) d.sky = [...s.sky]; else delete d.sky; }, 'Takes the light of the sky off, as it is in red, green and blue')]),
  part('Color curves', Object.keys(CHANNELS).every(c => isStraight(d[c])) ? 'straight' : Object.keys(CHANNELS).filter(c => !isStraight(d[c])).map(c => CHANNELS[c].toLowerCase()).join(', '), () => [
      tints().length > 1 && el('select', { aria: { label: 'Start from a color' }, title: 'Changes only these curves. The rest of your look stays', data: { id: 'tint' }, onchange: e => { const l = tints().find(l => l.id === e.target.value); e.target.selectedIndex = 0; edit('color', 'the color curves', d => Object.assign(d, exact(tintOf(l.color)))); panel(); } },
        el('option', { textContent: 'Start from…', value: '', selected: true, disabled: true }), tints().map(l => el('option', { textContent: l.name, value: l.id }))),
      flat('Reset', 'reset ' + channel, () => { held[channel] = null; edit('color', 'the color curves', d => (d[channel] = straight())); panel(); })], () => [
    el('div', { className: 'seg wide', role: 'group', aria: { label: 'Curve' } }, Object.entries(CHANNELS).map(([c, t]) => el('button', { className: c, textContent: t, title: TITLES[c] ?? '', aria: { pressed: c === channel }, data: { id: 'channel ' + c }, onclick: () => { channel = c; panel(); } }))),
    ...curves(channel, `${channel === 'saturated' ? 'Saturation' : CHANNELS[channel]} curve`, d => d[channel], channel === 'saturated' ? [] : ['red', 'green', 'blue'].filter(c => c !== channel))]),
  part('Local contrast', d.contrast.length ? `${d.contrast.length}, radius ${d.contrast.map(c => digits(c.radius, 0)).join(', ')}` : 'none', () => flat('Add', 'add contrast', () => { edit('color', 'a new local contrast', d => d.contrast.push({ radius: 60, limit: 1.5, amount: .2 })); panel(); }), () => [
    ...d.contrast.map((c, i) => { const what = `Contrast ${i + 1}`; return el('div', { className: 'sub' },
      el('div', { className: 'name' }, el('h4', { textContent: what }), cross(`Remove contrast ${i + 1}`, () => { edit('color', what + ' removed', d => d.contrast.splice(i, 1)); panel(); })),
      knob('Radius', what, d => d.contrast[i]?.radius, (d, v) => (d.contrast[i].radius = v), { min: 8, max: 300, least: 1, most: 500, step: 1, digits: 0, tip: 'The size of the surroundings each pixel is compared with, in pixels' }),
      knob('Amount', what, d => d.contrast[i]?.amount, (d, v) => (d.contrast[i].amount = v), { max: 1, tip: 'How much of it is mixed in' }),
      knob('Limit', what, d => d.contrast[i]?.limit, (d, v) => (d.contrast[i].limit = v), { min: 1, max: 10, most: 64, step: .1, digits: 1, tip: 'How strong the contrast may get in even areas. Less keeps noise down' })); }),
    !d.contrast.length && text('None. Add one to bring out faint structure.', 'soft')]),
];

// ---- color with PixInsight ---------------------------------------------------------------------------------------------------------
let wish = '', howTo = null;                               // what was chosen before there is a process icon; whether the steps are open
/** What colors the picture: SunLapse (''), a process icon of PixInsight ('alone'), or one after the other ('after'). */
const painter = () => { const p = look.color.pixinsight; return p ? p.alone ? 'alone' : 'after' : wish; };
function paintWith(w) {
  const p = look.color.pixinsight, last = p || mem.process?.date === s.date && mem.process.process;
  if (p) keep('process', { date: s.date, process: exact(p) }); // to come back to it
  wish = last ? '' : w; showing = 'processed';
  if (last && (p || w)) edit('color', w ? 'coloring with PixInsight' : 'coloring without PixInsight', d => { if (w) d.pixinsight = { ...last, alone: w === 'alone' }; else delete d.pixinsight; });
  refresh();
}
const chooseIcons = attempt(async () => {
  const file = await pickPath('icons', 'Choose the file with your process icons'); if (!file) return;
  if (playing) play(false);
  await flush(); const old = lookArgs(saved), alone = painter() !== 'after';
  await change('process', { file, alone }); wish = ''; howTo = null; showing = 'processed'; compare = 'new';
  did('the process icon', () => change('adjust', old)); refresh();
});
const tryOne = attempt(async () => { showing = 'processed'; compare = 'new'; await start('try', { date: s.date, frame: s.frames[at].name }); });
const openThere = attempt(async () => { await flush(); await shell('open_in_pixinsight', { date: s.date, frame: s.frames[at].name, alone: painter() !== 'after' }); });
const painters = () => el('div', { className: 'paint' }, el('span', { className: 'soft', textContent: 'Color with' }),
  choices('Color with', 'paint', [['', 'SunLapse', 'The colors of the look and the single settings here'], ['alone', 'PixInsight', 'A process icon of yours makes the color'], ['after', 'Both', 'First the color here, then a process icon of yours']], painter, w => w !== painter() && paintWith(w)));
function processPart() {
  const w = painter(), p = look.color.pixinsight, icons = s.looks.color.process?.icons || [], b = t => el('b', { textContent: t });
  const one = el('button', { textContent: 'Try on this frame', data: { id: 'try' }, onclick: tryOne });
  syncs.push(() => {
    const has = !unsaved && made(at, s.keys.new.processed), on = isBusy() && work.trying;
    one.disabled = !p || !s.pixinsight || isBusy() || has; one.textContent = on ? 'Trying…' : 'Try on this frame';
    one.title = !p ? 'Choose a process icon first' : has ? 'This frame has it already' : isBusy() && !on ? 'Wait until the work that is going on is done' : 'Runs the icon on this frame alone. PixInsight takes a while to start';
  });
  return el('div', { className: 'note' },
    !s.pixinsight && el('p', { className: 'amber' }, 'PixInsight was not found. ', el('button', { className: 'link', textContent: 'Choose it in the settings', data: { id: 'where' }, onclick: () => settings() })),
    p ? el('div', { className: 'line' }, el('b', { className: 'cut', textContent: p.from ?? 'Process icon', title: p.from ?? '' }), icons.length > 1
      ? el('select', { aria: { label: 'Process icon' }, data: { id: 'process' }, onchange: e => { edit('color', 'the process icon', d => (d.pixinsight.icon = e.target.value)); panel(); } }, icons.map(i => el('option', { textContent: i, value: i, selected: i === p.icon })))
      : el('span', { className: 'soft cut', textContent: p.icon }), el('span', { className: 'gap' }), flat('Change…', 'icons', chooseIcons, { title: 'A file with process icons (.xpsm)' }))
      : el('button', { textContent: 'Choose a process icon…', title: 'A file with process icons (.xpsm)', data: { id: 'icons' }, onclick: chooseIcons }),
    text((w === 'after' ? 'It gets every frame with the color made here.' : s.colored ? 'It gets every frame sharpened, in the color it was recorded with.' : 'It gets every frame sharpened and gray, and makes the color.') + (p ? ` PixInsight needs a few seconds for each frame, so ${p.alone ? 'a stand-in for its color is shown until then' : 'its part is not in the draft'}.` : ''), 'soft'),
    el('div', { className: 'pair' }, el('button', { textContent: 'Open in PixInsight', title: 'Opens this frame there, as the icon will get it', disabled: !s.pixinsight, data: { id: 'open there' }, onclick: openThere }), one),
    el('details', { className: 'how', open: howTo ?? !p, ontoggle: e => (howTo = e.target.open === !p ? null : e.target.open) }, el('summary', { data: { id: 'how' } }, icon('down'), 'How to make a process icon'),
      el('ol', {}, el('li', {}, b('Open in PixInsight'), ' takes this frame there.'),
        el('li', {}, 'Process it as you like. Work on the picture itself, not on a preview, and without masks: every frame comes alone.'),
        el('li', {}, 'Right-click the picture and choose ', b('Load History Explorer'), '. Drag the small triangle at the lower left of that window onto the workspace. This makes one icon with all your steps.'),
        el('li', {}, 'In the menu, ', b('Process, Process Icons, Save Process Icons'), '.'),
        el('li', {}, b(p ? 'Change' : 'Choose a process icon'), ' takes that file here. Then try it on a frame.'))));
}

// ---- the versions of the settings ---------------------------------------------------------------------------------------------------
/** What was used before, where these settings came from, and their file. */
function versions(k) {
  const v = s.looks[k], list = [...(k === 'color' && (v.now === 0 || v.video === 0) ? [{ number: 0 }] : []), ...v.versions].reverse(), one = list.find(x => x.number === v.now), kind = big(k);
  const full = x => (x.number ? `${x.number}, ${x.from ? `from ${x.from}` : 'made here'}, ${when(x.loaded, true)}${x.icon ? `, icon ${x.icon}` : ''}` : 'The orange of version 0.1') + (s.video && x.number === v.video ? ', in the video' : '');
  return el('div', { className: 'versions' },
    list.length > 1 ? el('select', { aria: { label: `${kind}, version` }, data: { id: 'version ' + k }, onchange: e => newLook('use', { [k]: +e.target.value }, `${k} ${e.target.value}`) }, !one && el('option', { textContent: 'Choose a version', value: '', selected: true, disabled: true }), list.map(x => el('option', { value: x.number, textContent: full(x), selected: x === one })))
      : one && text(one.number ? `Version ${full(one)}` : full(one), 'soft'),
    el('div', { className: 'line' }, flat('Import…', 'import ' + k, importLook, { title: k === 'color' ? 'Settings saved by SunLapse' : 'Settings saved by SunLapse, or by ImPPG (.xml)' }),
      one?.number > 0 && flat('Show the file', 'show ' + k, attempt(async () => { await flush(); await shell('reveal', { date: s.date, what: k }); }), { title: `Show it in ${FILES}` })),
    v.icons.length > 1 && el('label', { className: 'row' }, el('span', { textContent: 'Process icon' }), el('select', { data: { id: 'icon' }, onchange: e => newLook('icon', { icon: e.target.value }, 'the process icon') }, v.icons.map(i => el('option', { textContent: i, value: i, selected: i === v.icon })))),
    v.error && text(`These settings could not be read, so the usual ones are shown. ${wordsOf(v.error)}`, 'amber'),
    v.left_out?.length > 0 && text(`Not taken over: ${v.left_out.join(', ')}.`, 'amber'));
}
// a slider is saved when it is let go
$('panel').addEventListener('pointerdown', () => (pressed = true));
for (const e of ['pointerup', 'pointercancel', 'blur']) addEventListener(e, () => { if (!pressed) return; pressed = false; if (s && unsaved) nudge(); later(); laterCopies(); laterLaid(); setTimeout(() => { if (s && !pressed) panel(); }, 60); }); // the click comes after it
