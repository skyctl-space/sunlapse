'use strict';
// What is made: the video and its speed, copies of it in other sizes, and its pictures as files; one frame alone; and the panel Finished.
const SIZES = [['For a phone', 1080, 1920], ['Upright post', 1080, 1350], ['Square', 1080, 1080], ['Wide', 1920, 1080], ['4K', 3840, 2160]];
const sizeName = c => SIZES.find(z => z[1] === c.width && z[2] === c.height)?.[0];
/** Each copy has a name of its own: with several of one size, the second and the next ones have a number. */
const nameOfCopy = i => { const name = c => sizeName(c) ?? 'Own size', n = name(wants.copies[i]), k = wants.copies.slice(0, i + 1).filter(c => name(c) === n).length; return k > 1 ? `${n} (${k})` : n; };
const even = n => clamp(Math.round(n / 2) * 2, 64, 8192);
const STEPS = [['aligned', 'Aligned', 'The light as it was recorded, linear, on the same place in every frame. For your own sharpening.'], ['sharpened', 'Sharpened', 'With the sharpening of your look, before its color. For your own color.'], ['finished', 'Finished', 'As in the video, with its color. For small corrections, or for showing it.']];

// ---- what is wanted ----------------------------------------------------------------------------------------------------------------
let active = null, loose = false, copier = 0, wantWords = '', wanting = Promise.resolve(); // the copy that is open: its number, or "files"
const wantsOf = v => copyOf({ copies: v.extras.copies.map(c => c.how), files: v.extras.files?.how ?? null });
const copyNow = () => typeof active === 'number' ? wants.copies[active] ?? null : null;
/** What the frame on the picture belongs to: a copy, or a part for the files. */
const cutNow = () => copyNow() ?? (active === 'files' ? wants.files?.part ?? null : null);
const cropping = () => tab === 'video' && !!s && !!(cutNow() || marked());
function wanted(what, f) {
  if (playing && what !== 'the logo') play(false);
  f(wants); loose = true; wantWords = what; sync(); paint(); path(); laterCopies();
}
const editCopy = f => wanted(active === 'files' ? 'the files' : 'the copy', () => f(copyNow() ?? wants.files));
const editCut = f => wanted(active === 'files' ? 'the files' : 'the copy', () => f(cutNow()));
function laterCopies() { clearTimeout(copier); if (!pressed && loose) copier = setTimeout(saveCopies, 400); }
const saveCopies = attempt(() => (wanting = wanting.catch(() => {}).then(async () => {
  clearTimeout(copier); if (!s || !loose) return;
  const old = wantsOf(s), now = copyOf(wants), what = wantWords; loose = false; if (same(old, now)) return;
  try { await change('extras', now); } catch (e) { wants = wantsOf(s); active = null; refresh(); throw e; }
  did(what, async () => { active = null; await change('extras', old); });
  if (now.copies.length) keep('copies', now.copies); const m = now.copies.find(c => c.mark)?.mark; if (m) keep('mark', m);
  refresh();
})));
const PLAIN = { zoom: 1, x: .5, y: .5, fps: null, mark: null };
/** A copy in this size: as the last one in it was, but in the middle. */
const freshCopy = (width, height) => ({ width, height, ...PLAIN, ...(carry && { overlay: true }), ...(({ zoom, fps, mark } = {}) => ({ ...(zoom && { zoom }), ...(fps && { fps }), ...(mark && { mark }) }))((mem.copies ?? []).find(c => c.width === width && c.height === height)) });
function addCopy(c) { carry = false; wanted('the copy', w => { w.copies.push(c); active = w.copies.length - 1; }); built = ''; panel(); refresh(); }
function removeCopy(i) { wanted('the copy', w => { w.copies.splice(i, 1); active = active === i ? w.copies.length ? Math.min(i, w.copies.length - 1) : null : active > i ? active - 1 : active; }); built = ''; panel(); refresh(); }
const openCopy = i => { active = i; built = ''; panel(); refresh(); };
let pace = null;                                           // the speed from before the slider moved
const setPace = v => { pace ??= s.fps; s.fps = v; sync(); path(); clearTimeout(setPace.timer); setPace.timer = setTimeout(savePace, 500); };
const savePace = attempt(async () => {
  const old = pace, fps = s?.fps; pace = null; if (old == null || old === fps) return;
  await change('speed', { fps }); did('the speed', () => change('speed', { fps: old })); refresh();
});

// ---- the frame on the picture ------------------------------------------------------------------------------------------------------
/** A video can have bars, files have not. */
const canHaveBars = () => !!copyNow(), zoomOut = () => canHaveBars() ? cutNow().zoom : Math.max(1, cutNow()?.zoom ?? 1);
const marked = () => copyNow()?.mark ?? (active === 'files' && wants.files?.stage === 'finished' ? wants.files.mark : null);
/** The frame on a picture of this size: left, top, width, height. It stays on the picture, or in its middle where it is larger. The Rust side has the same. */
function cropOf(w, h) {
  const o = cutNow(); if (!o) return [0, 0, w, h];
  const shape = o.width / o.height, cw = Math.min(w, h * shape) / zoomOut(), ch = cw / shape, put = (mid, all, part) => part >= all ? (all - part) / 2 : clamp(mid * all - part / 2, 0, all - part);
  return [put(o.x, w, cw), put(o.y, h, ch), cw, ch];
}
const filmSize = () => { const { w, h } = sizeNow(); return [Math.floor(w / 2) * 2, Math.floor(h / 2) * 2]; };
/** The zoom at which the whole picture is in the frame. */
const wholeZoom = () => { const [w, h] = filmSize(), o = cutNow(), a = o.width / o.height; return Math.min(w, h * a) / Math.max(w, h * a); };
/** Sets the zoom and makes the frame's middle what is really in it, so that a move begins from there. */
function cropTo(zoom, x = cutNow().x, y = cutNow().y) {
  if (!cutNow()) return;
  editCut(o => {
    o.zoom = +clamp(zoom, canHaveBars() ? wholeZoom() : 1, 8).toFixed(4); [o.x, o.y] = [clamp(x, 0, 1), clamp(y, 0, 1)];
    const [w, h] = filmSize(), [cx, cy, cw, ch] = cropOf(w, h); o.x = +((cx + cw / 2) / w).toFixed(5); o.y = +((cy + ch / 2) / h).toFixed(5);
  });
}
/** Makes the frame's part k times smaller; 0 is as much as possible. */
const cropBy = k => { if (cutNow()) cropTo(k ? zoomOut() * k : 1); };

const crop = $('crop'), mark = $('mark'), grip = $('mark-size');
let framed = [0, 0, 1, 1];                                 // where the frame is in the view
function frame(x, y, w, h) {
  framed = [x, y, w, h]; Object.assign(crop.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  const m = marked(); mark.hidden = grip.hidden = !m; crop.classList.toggle('whole', !cutNow()); if (!m) return;
  if (mark.dataset.file !== m.file) { mark.dataset.file = m.file; mark.src = `${pictures}logo?${encodeURIComponent(m.file)}`; }
  const mw = m.size * w, mh = mark.naturalWidth ? mw * mark.naturalHeight / mark.naturalWidth : 0, edge = m.margin * w;
  const left = edge + (w - mw - 2 * edge) * m.x, top = edge + (h - mh - 2 * edge) * m.y, [gx, gy] = gripAt(m);
  Object.assign(mark.style, { width: mw + 'px', left: left + 'px', top: top + 'px', opacity: m.opacity });
  Object.assign(grip.style, { left: left + mw * gx - 11 + 'px', top: top + mh * gy - 11 + 'px' }); grip.classList.toggle('other', gx !== gy); grip.hidden = !mh;
}
/** The corner of the logo that changes its size: the one towards the middle, away from the frame's own corners. */
const gripAt = m => [m.x > .5 ? 0 : 1, m.y > .5 ? 0 : 1];
const editMark = f => editCopy(o => f(o.mark));
/** Changes the logo's size. What is at an edge or in the middle stays there; otherwise the corner opposite to the grip does. */
function logoTo(size, from = marked()) {
  const [, , w, h] = framed, tall = mark.naturalHeight / mark.naturalWidth || 1, edge = from.margin * w, [gx, gy] = gripAt(from), old = { ...from };
  size = clamp(size, .01, 1);
  const at = (k, all, was, now, far) => { const room = all - now - 2 * edge; if ([0, .5, 1].includes(k) || room < 1) return k; const start = edge + (all - was - 2 * edge) * k; return +clamp((start + (far ? 0 : was - now) - edge) / room, 0, 1).toFixed(4); };
  editMark(m => { m.size = +size.toFixed(4); m.x = at(old.x, w, old.size * w, size * w, gx); m.y = at(old.y, h, old.size * w * tall, size * w * tall, gy); });
}
let badMark = '';
mark.onload = () => { badMark = ''; sync(); if (s) paint(); };
mark.onerror = () => { badMark = 'This picture is not there or could not be read. Choose it again, or remove it.'; sync(); };

crop.onpointerdown = e => {
  if (e.button || !ready(drawn) || e.pointerType === 'touch' && !e.isPrimary) return;
  e.preventDefault(); crop.focus({ preventScroll: true }); crop.setPointerCapture(e.pointerId); pressed = true;
  const corner = e.target.dataset.corner, b = stage.getBoundingClientRect(), [px, py, pw, ph] = inner(place(drawn), drawn), [fx, fy, fw, fh] = framed, first = { ...cutNow(), zoom: zoomOut() }, m0 = marked() && { ...marked() };
  if (corner) {                                            // the opposite corner stays where it is
    const right = corner.includes('e'), low = corner.includes('s'), ax = right ? fx : fx + fw, ay = low ? fy : fy + fh, shape = fw / fh;
    crop.onpointermove = m => {
      const w = Math.max(20, right ? m.clientX - b.left - ax : ax - m.clientX + b.left, (low ? m.clientY - b.top - ay : ay - m.clientY + b.top) * shape), z = clamp(first.zoom * fw / w, canHaveBars() ? wholeZoom() : 1, 8), W = first.zoom * fw / z, H = W / shape;
      cropTo(z, (ax + (right ? W : -W) / 2 - px) / pw, (ay + (low ? H : -H) / 2 - py) / ph);
    };
  } else if (e.target === grip) {
    const a = mark.getBoundingClientRect(), g = gripAt(m0), still = [m0.x, m0.y].map((k, i) => k === .5 ? .5 : 1 - g[i]);
    const wide = (at, start, all, i) => (at - start - all * still[i]) / (g[i] - still[i]);
    crop.onpointermove = m => logoTo(Math.max(wide(m.clientX, a.left, a.width, 0), wide(m.clientY, a.top, a.height, 1) * a.width / a.height) / fw, m0);
  } else if (e.target === mark) {
    const free = [fw - mark.offsetWidth - 2 * m0.margin * fw, fh - mark.offsetHeight - 2 * m0.margin * fw];
    const at = (from, moved, room) => { if (Math.abs(room) < 1) return from; const v = clamp(from + moved / room, 0, 1), near = [0, .5, 1].find(n => Math.abs(n - v) < .03); return +(near ?? v).toFixed(4); };
    crop.onpointermove = m => editMark(k => { k.x = at(m0.x, m.clientX - e.clientX, free[0]); k.y = at(m0.y, m.clientY - e.clientY, free[1]); });
  } else if (cutNow()) crop.onpointermove = m => cropTo(zoomOut(), first.x + (m.clientX - e.clientX) / pw, first.y + (m.clientY - e.clientY) / ph);
};
crop.onpointerup = crop.onpointercancel = () => (crop.onpointermove = null);
crop.onkeydown = e => {
  const by = e.shiftKey ? .05 : .005, go = { ArrowLeft: [-by, 0], ArrowRight: [by, 0], ArrowUp: [0, -by], ArrowDown: [0, by] }[e.key];
  if (!go || !cutNow() || e.metaKey || e.ctrlKey) return;
  e.preventDefault(); e.stopPropagation(); cropTo(zoomOut(), cutNow().x + go[0], cutNow().y + go[1]);
};

// ---- the panel Video -------------------------------------------------------------------------------------------------------------
const lengthNow = () => lengthOf(kept().length / s.fps);
const chooseMark = attempt(async () => {
  const file = tauri ? await shell('choose_logo') : prompt('Logo (PNG, JPEG or WebP)'); if (!file) return;
  editCopy(o => { o.mark = { size: .15, margin: .02, x: 1, y: 1, opacity: 1, ...mem.mark, ...o.mark, file }; }); keep('mark', copyOf(marked())); panel();
});
/** A logo on this copy, or on the finished files: nine places, or any other. */
function markRows() {
  const t = target, m = state(t)?.mark, last = mem.mark?.file, box = el('input', { type: 'checkbox', checked: !!m, data: { id: 'logo' } });
  box.onchange = () => { if (!box.checked) { keep('mark', copyOf(marked())); editCopy(o => { o.mark = null; }); } else if (last) editCopy(o => { o.mark = { ...mem.mark }; }); else { box.checked = false; return chooseMark(); } panel(); };
  const first = el('label', { className: 'tick' }, box, el('span', { textContent: 'My logo on it' }), el('span', { className: 'gap' }), m && el('span', { className: 'soft cut', textContent: nameOf(m.file), title: m.file }), m && flat('Change…', 'logo choose', e => { e.preventDefault(); chooseMark(); }));
  if (!m) return [first];
  const spots = el('div', { className: 'spots', role: 'group', aria: { label: 'Where the logo goes' } }, ['top', 'middle', 'bottom'].flatMap((a, y) => ['left', 'middle', 'right'].map((b, x) => {
    const title = a === b ? 'In the middle' : `${big(a)} ${b}`, n = el('button', { title, aria: { label: title }, data: { id: `spot ${x}${y}` }, onclick: () => editMark(m => { m.x = x / 2; m.y = y / 2; }) });
    syncs.push(() => { const m = marked(); n.setAttribute('aria-pressed', m?.x === x / 2 && m?.y === y / 2); }); return n;
  })));
  const k = (label, key, more) => knob(label, 'Logo', o => o.mark && +(o.mark[key] * 100).toFixed(2), (o, v) => { o.mark[key] = +(v / 100).toFixed(4); }, { step: .5, digits: 1, ...more }), bad = text('', 'amber');
  syncs.push(() => { bad.textContent = badMark; bad.hidden = !badMark; });
  return [first, bad, el('div', { className: 'markplace' }, spots, el('div', {}, k('Size, %', 'size', { min: 1, max: 100, least: 1, most: 100, tip: 'Its width, compared with that of the video' }), k('Margin, %', 'margin', { max: 10, most: 50, step: .1, tip: 'The distance from the edge' }), k('Opacity, %', 'opacity', { min: 5, max: 100, least: 0, step: 1, digits: 0 }))),
    text('Drag the logo on the picture to move it. The blue dot or a pinch changes its size.', 'soft')];
}
const cutButtons = () => el('div', { className: 'pair' }, el('button', { textContent: 'Fill', title: 'As much of the picture as possible, without bars', data: { id: 'crop fill' }, onclick: () => cropTo(1) }), canHaveBars() && el('button', { textContent: 'Whole picture', title: 'All of it, with black bars where it does not reach', data: { id: 'crop whole' }, onclick: () => cropTo(wholeZoom()) }), el('button', { textContent: 'Center', data: { id: 'crop center' }, onclick: () => cropTo(zoomOut(), .5, .5) }));
/** What can be set for the copy that is open. */
function copyRows(c) {
  const box = (key, label) => {
    const b = el('input', { type: 'number', min: 64, max: 8192, step: 2, aria: { label }, data: { id: 'copy ' + key } });
    b.onchange = () => { if (b.valueAsNumber > 0) { editCopy(o => { o[key] = even(b.valueAsNumber); }); cropTo(cutNow().zoom); panel(); } b.value = copyNow()?.[key] ?? ''; };
    b.onkeydown = e => { if (e.key === 'Enter') { b.blur(); b.focus(); b.select(); } };
    syncs.push(() => { if (document.activeElement !== b) b.value = copyNow()?.[key] ?? ''; }); return b;
  };
  const note = text('', 'soft'), own = el('input', { type: 'checkbox', checked: c.fps != null, data: { id: 'copy speed' }, onchange: () => { editCopy(o => { o.fps = own.checked ? s.fps : null; }); panel(); } });
  syncs.push(() => {
    const o = copyNow(); if (!o) return; const k = o.width / cropOf(...filmSize())[2];
    note.textContent = k > 1.05 ? `The picture is made ${k.toFixed(1)} times larger than it was recorded, which does not add detail.` : k < .95 ? `The picture is made smaller, to ${Math.round(k * 100)} %.` : 'The picture keeps its size, pixel for pixel.'; note.className = k > 2 ? 'amber' : 'soft';
  });
  return [text('Drag the frame on the picture, or its corners, to choose the part.', 'soft'),
    knob('Zoom', 'Part of the picture', o => o.zoom, (o, v) => { o.zoom = Math.max(v, +wholeZoom().toFixed(4)); }, { min: .3, max: 4, least: .02, most: 8, places: 2, tip: '1 fills the copy with as much of the picture as possible' }), cutButtons(), note,
    el('div', { className: 'wh' }, box('width', 'Width in pixels'), '×', box('height', 'Height in pixels'), el('span', { className: 'soft', textContent: 'pixels' }), el('span', { className: 'gap' }), el('button', { textContent: 'Turn', title: 'Upright instead of wide, or back', data: { id: 'copy turn' }, onclick: () => { editCopy(o => { [o.width, o.height] = [o.height, o.width]; }); cropTo(cutNow().zoom); panel(); } })),
    el('label', { className: 'tick' }, own, el('span', { textContent: 'Another speed than the video' })), c.fps != null && [knob('Frames/s', 'Speed of the copy', o => o.fps, (o, v) => { o.fps = v; }, { min: 1, max: 60, step: 1, digits: 0 })],
    markRows(), laidRow(),
    el('div', { className: 'backs' }, flat('One more in this size', 'copy more', () => addCopy({ ...copyOf(copyNow()), x: .5, y: .5 })), flat('Save this copy somewhere else…', 'copy export', () => exportCopy(active), { disabled: !s.video || isBusy(), title: s.video ? 'Makes it now, from the finished video' : 'Make the video first: the copy is made from it' }))];
}
const FRESH_FILES = { stage: 'sharpened', tiff: false, part: null, mark: null };
/** The size of a picture that is written, and how much room it takes. */
function oneSize(p) { const { w, h } = sizeNow(); if (!p.part) return { w, h }; const shape = p.part.width / p.part.height, cw = Math.min(w, h * shape) / Math.max(1, p.part.zoom); return { w: Math.round(cw), h: Math.round(cw / shape) }; }
/** The kinds of file: the name, what it is for, how many bytes each value takes, about, and the end of the file's name. */
const KINDS_OF_FILE = {
  fits: ['FITS, 32 bits', 'Every value as it was computed, with the time, the exposure and the other headers', 4, 'fits'], tiff: ['TIFF, 16 bits', 'For other programs, to go on with it. The headers are in its description', 2, 'tif'],
  png: ['PNG', 'For showing it, without any loss', .45, 'png'], jpeg: ['JPEG', 'For showing it, a small file', .3, 'jpg'],
};
const fileKind = p => p.stage === 'finished' ? p.shown ?? 'tiff' : p.tiff ? 'tiff' : 'fits';
const oneBytes = p => { const z = oneSize(p); return z.w * z.h * (s.colored || p.stage === 'finished' ? 3 : 1) * KINDS_OF_FILE[fileKind(p)][2]; };
/** The kind of file, for all frames or for one: `get` and `set` reach the choice. */
function kindRows(get, set, id) {
  const how = text('', 'soft'), offer = (...kinds) => choices('Kind of file', id + ' kind', kinds.map(k => [k, ...KINDS_OF_FILE[k]]), () => fileKind(get()), v => set(o => { if (o.stage !== 'finished') o.tiff = v === 'tiff'; else if (v === 'tiff') delete o.shown; else o.shown = v; })), whole = offer('fits', 'tiff'), shown = offer('tiff', 'png', 'jpeg');
  syncs.push(() => { const { stage } = get(); how.textContent = STEPS.find(x => x[0] === stage)[2] + (stage === 'finished' && saved.color.pixinsight ? ' PixInsight colors them again for this.' : ''); whole.hidden = stage === 'finished'; shown.hidden = !whole.hidden; });
  return [choices('How far they are made', id + ' stage', STEPS.map(([v, t]) => [v, t]), () => get().stage, v => set(o => { o.stage = v; if (v !== 'finished') { o.mark = null; delete o.overlay; delete o.shown; } })), how, whole, shown];
}
const shapes = () => [['whole', 'Whole picture', null], ...SIZES.slice(0, 4).map(([n, w, h]) => [`${w}x${h}`, `A part: ${n.toLowerCase()}`, { width: w, height: h, ...PLAIN }])];
function partRow(get, set, id) {
  const pick = el('select', { data: { id: id + ' part' }, onchange: () => { const p = shapes().find(x => x[0] === pick.value)[2]; set(o => { o.part = p && { ...p, ...(o.part && { zoom: o.part.zoom, x: o.part.x, y: o.part.y }) }; }); } }, shapes().map(([value, textContent]) => el('option', { value, textContent })));
  syncs.push(() => { const p = get().part; pick.value = p ? `${p.width}x${p.height}` : 'whole'; }); return el('label', { className: 'row' }, el('span', { textContent: 'Which part' }), pick);
}
function filesRows() {
  const get = () => wants.files ?? FRESH_FILES, set = f => { wanted('the files', w => f(w.files)); panel(); };
  return [kindRows(get, set, 'files'), partRow(get, set, 'files'), wants.files.part && [text('Drag the frame on the picture to choose the part.', 'soft'), cutButtons()], wants.files.stage === 'finished' && [markRows(), laidRow()],
    el('div', { className: 'backs' }, flat('Save them somewhere else…', 'files export', exportFiles, { disabled: !s.video || isBusy(), title: s.video ? 'Makes them now, as they are in the finished video' : 'Make the video first' }))];
}
PANELS.video = {
  sign: () => [wants.copies.map(c => [c.width, c.height, c.fps != null, c.mark?.file, c.overlay]), isBlank(laid), wants.files && [wants.files.stage, fileKind(wants.files), wants.files.overlay, wants.files.part && [wants.files.part.width, wants.files.part.height], wants.files.mark?.file], active, kept().length, sizeNow(), !!s.video, isBusy(), mem.copies?.length, mem.mark?.file],
  make() {
    const w = wants, n = kept().length, len = el('span', { className: 'soft' }), used = new Set(), range = el('input', { type: 'range', min: 3, max: 60, step: 1, aria: { label: 'Frames a second' }, data: { id: 'speed' }, oninput: () => setPace(+range.value) }), out = el('output'), last = (mem.copies ?? []).filter(c => c.width);
    syncs.push(() => { range.value = s.fps; range.style.setProperty('--at', clamp((s.fps - 3) / 57, 0, 1)); out.textContent = `${s.fps} a second`; len.textContent = `${lengthNow()} long`; });
    const row = (name, width, height, i) => {
      const c = i >= 0 ? w.copies[i] : null, on = active === i && !!c, box = el('input', { type: 'checkbox', checked: !!c, aria: { label: `${name}, ${sized(width, height)}` }, data: { id: `copy ${name}` }, onchange: () => box.checked ? addCopy(freshCopy(width, height)) : removeCopy(i) });
      if (c) used.add(i);
      return el('div', { className: 'copy' + (on ? ' on' : '') }, el('div', { className: 'line' }, el('label', { className: 'tick' }, box, el('span', { textContent: name }), el('span', { className: 'soft num', textContent: sized(width, height) })), el('span', { className: 'gap' }), c && !on && flat('Show', 'show copy ' + i, () => openCopy(i), { aria: { label: `Show the part of the copy ${name}` } })), on && el('div', { className: 'inside' }, within('copy', () => copyRows(c))));
    };
    const presets = SIZES.map(([name, wide, high]) => row(name, wide, high, w.copies.findIndex(c => c.width === wide && c.height === high)));
    return [el('div', { className: 'h' }, el('h2', { textContent: 'Video' }), len),
      text(`The full video is always made: ${pixels({ w: filmSize()[0], h: filmSize()[1] })}, every frame, nothing cut.`),
      el('label', { className: 'slide pace' }, el('span', { textContent: 'Speed' }), range, out),
      group('Make copies, too', !w.copies.length && last.length > 0 && flat(`As last time: ${listed(last.map(c => lower(sizeName(c) ?? sized(c.width, c.height))))}`, 'copies last', () => { wanted('the copies', x => { x.copies = last.map(({ overlay, ...c }) => ({ ...PLAIN, ...copyOf(c), ...(overlay && !isBlank(laid) && { overlay }), x: .5, y: .5 })); active = 0; }); panel(); refresh(); }),
        presets, w.copies.map((c, i) => !used.has(i) && row(nameOfCopy(i), c.width, c.height, i)), flat('Another size…', 'copy own', () => addCopy({ width: 1600, height: 1200, ...PLAIN }))),
      group('For PixInsight and other programs', el('div', { className: 'copy' + (active === 'files' && w.files ? ' on' : '') }, el('div', { className: 'line' }, el('label', { className: 'tick' },
        el('input', { type: 'checkbox', checked: !!w.files, data: { id: 'files' }, onchange: e => { const on = e.target.checked; wanted('the files', x => { x.files = on ? { ...FRESH_FILES } : null; active = on ? 'files' : x.copies.length ? 0 : null; }); panel(); refresh(); } }),
        el('span', { textContent: `All ${n} frames as files` }), el('span', { className: 'soft num', textContent: bytes(n * oneBytes(w.files ?? FRESH_FILES)) })), el('span', { className: 'gap' }), w.files && active !== 'files' && flat('Show', 'show files', () => openCopy('files'))), w.files && active === 'files' && el('div', { className: 'inside' }, within('files', filesRows))),
        !w.files && text('For one frame only, use the button on the picture. It needs no video.', 'soft'))];
  },
};

// ---- somewhere else ----------------------------------------------------------------------------------------------------------------
const folderOf = to => to.replace(/[\\/][^\\/]*$/, '');
const exportCopy = attempt(async i => {
  await flush(); const how = copyOf(wants.copies[i]), to = tauri ? await shell('choose_export', { date: s.date, width: how.width, height: how.height, folder: mem.folder ?? null }) : prompt('Save as', mem.folder || '');
  if (!to) return;
  keep('folder', folderOf(to)); await start('export', { date: s.date, how, to });
});
const exportFiles = attempt(async () => {
  await flush(); const how = copyOf(wants.files), to = tauri ? await shell('choose_pictures', { date: s.date, how, still: null, folder: mem.folder ?? null }) : prompt('Make the folder with the pictures in', mem.folder || '');
  if (!to) return;
  keep('folder', to); await start('pictures', { date: s.date, how, to, still: null, replace: !!tauri }); // the system asked already whether what is there may be replaced
});
/** Something was saved somewhere else: where it is, and what one can do with it. */
function exported() {
  const show = attempt(() => shell('reveal', { date: s.date, what: 'exported' })), kind = work.exports;
  sheet('Saved', [text(nameOf(work.export)), text(folderOf(work.export), 'soft path')], [['Close', null], kind === 'video' ? ['Play', () => shell('open_video', { date: s.date, exported: true })] : kind === 'still' && s.pixinsight && ['Open in PixInsight', () => shell('exported_in_pixinsight')], [`Show in ${FILES}`, show, { className: 'pri' }]].filter(Boolean));
}

// ---- one frame -------------------------------------------------------------------------------------------------------------------
/** One frame with its full depth, for PixInsight or as a file. It needs no video. What is measured on it goes along if it is on the screen. */
function oneFrame(asFinished) {
  if (playing) play(false);
  const i = at, f = s.frames[i], how = { stage: 'sharpened', tiff: false, shown: 'tiff', over: 'png', ...mem.one, ...(asFinished && { stage: 'finished' }) }, c = el('canvas'), name = el('b'), size = text('', 'soft'), kept = syncs, mine = [];
  // the measurements go on finished pictures only, and such a picture is for showing, if nothing else was chosen
  let withLaid = asFinished || isLaid(); const glazed = () => withLaid && how.stage === 'finished' && !isBlank(laid), kindIn = () => glazed() ? 'over' : 'shown', film = el('div', { className: 'mini' }, c);
  const wanted = () => ({ ...FRESH_FILES, stage: how.stage, tiff: how.tiff, ...(how.stage === 'finished' && how[kindIn()] !== 'tiff' && { shown: how[kindIn()] }), ...(glazed() && { overlay: true }) });
  const file = () => `SunLapse ${s.date} ${f.clock.length === 6 ? f.clock : `No. ${f.clock}`} ${how.stage}.${KINDS_OF_FILE[fileKind(wanted())][3]}`;
  const box = el('input', { type: 'checkbox', data: { id: 'one laid' }, onchange: () => { withLaid = box.checked; if (withLaid) how.stage = 'finished'; update(); } });
  const draw = latest(async () => {
    const b = await tried(i, { aligned: 'aligned', sharpened: 'calibrated', finished: 'processed' }[how.stage], look), a = areaOf(), z = oneSize(wanted()), on = glazed(), r = on && await call('overlay', { date: s.date, frame: f.name, laid, view: a, width: z.w, height: z.h });
    c.width = Math.round((a[2] - a[0]) * b.width); c.height = Math.round((a[3] - a[1]) * b.height); c.getContext('2d').drawImage(b, -a[0] * b.width, -a[1] * b.height); film.replaceChildren(c, ...(r ? [graft(r.svg, 'p')] : []));
  });
  const update = () => { name.textContent = file(); const o = wanted(); size.textContent = `${pixels(oneSize(o))}, about ${bytes(oneBytes(o))}.${s.video ? '' : ' No video is needed for this.'}`; box.checked = glazed(); mine.forEach(x => x()); draw(); const [, a, b] = $('sheet').querySelectorAll('.ends button'); a.className = first('save'); if (b) b.className = first('open'); };
  syncs = mine; const rows = kindRows(wanted, put => { const o = wanted(), was = o.stage; put(o); how.stage = o.stage; how.tiff = o.tiff; if (was === 'finished' && o.stage === was) how[kindIn()] = fileKind(o); keep('one', { ...how, ...(asFinished && { stage: mem.one?.stage ?? 'sharpened' }) }); update(); }, 'one'); syncs = kept;
  const first = id => (id === 'open') === (s.pixinsight && !wanted().shown) ? 'pri' : ''; // what one most likely wants to do with it
  const wait = isBusy() ? 'Wait until the present work is done' : '';
  const make = async (name, args) => { size.textContent = 'One moment…'; try { await call(name, { date: s.date, how: wanted(), ...args }); await finished(); } catch (e) { update(); throw e; } };
  const open = async () => { await flush(); await make('still', { frame: f.name }); await shell('exported_in_pixinsight'); };
  const save = async () => {
    await flush(); const to = tauri ? await shell('choose_pictures', { date: s.date, how: wanted(), still: f.name, folder: mem.folder ?? null }) : prompt('Save as', mem.folder || ''); if (!to) return true;
    keep('folder', folderOf(to)); await make('pictures', { to, still: f.name, replace: !!tauri }); exported(); return true;
  };
  sheet('This frame alone', [el('div', { className: 'one' }, film, el('div', {}, name, size, rows, !isBlank(laid) && el('label', { className: 'tick', title: 'The Earth for scale, rulers and marks. They go on finished pictures' }, box, 'With the measurements')))], [['Cancel', null], ['Save as a file…', save, { disabled: !!wait, title: wait, className: first('save') }], s.pixinsight && ['Open in PixInsight', open, { className: first('open'), disabled: !!wait, title: wait }]].filter(Boolean), 'wide');
  update();
}

// ---- the panel Finished ------------------------------------------------------------------------------------------------------------
const showIn = `Show in ${FILES}`;
PANELS.done = {
  sign: () => [s.video, s.extras, s.disk, behind(), s.size.aligned],
  make() {
    const v = s.video, x = s.extras, folder = nameOf(s.dir), z = s.size.aligned ?? s.size.now, n = s.frames.filter(f => f.in_video).length, act = (name, args) => attempt(() => shell(name, { date: s.date, ...args }));
    const block = (name, sub, tip, ...buttons) => el('div', { className: 'file' }, el('b', { textContent: name, title: tip ?? '' }), el('span', { className: 'soft', textContent: sub }), el('div', { className: 'pair' }, buttons));
    const extra = (file, name, sub) => block(name, sub, file, el('button', { textContent: showIn, data: { id: 'show ' + name }, onclick: act('reveal_extra', { file }) }), /\.mp4$/i.test(file) && el('button', { textContent: 'Open', data: { id: 'open ' + name }, onclick: act('open_extra', { file }) }));
    const links = [['Another copy, for a phone or a post', () => { active = null; station('video'); }], ['The frames as files, for PixInsight', () => { active = wants.files ? 'files' : null; station('video'); }], ['This frame in PixInsight', () => oneFrame()], ...(s.overlay ? [[s.overlay.body === 'sun' ? 'Measure, with the Earth for scale' : 'Measure on the picture', () => measure(true)]] : []), ['Another look', () => station('look')], ['Leave out or take back frames', () => station('frames')]], free = freeable();
    return [head('Finished', behind() ? 'without your latest changes' : `made ${when(v.at, true)}`),
      block(`SunLapse ${s.date} full.mov`, `${pixels({ w: Math.floor(z.w / 2) * 2, h: Math.floor(z.h / 2) * 2 })}, ${count(n, 'frame')}, ${lengthOf(v.seconds)}, ${bytes(v.size)}`, s.dir, el('button', { className: behind() ? '' : 'pri', textContent: showIn, data: { id: 'show video' }, onclick: act('reveal', { what: 'video' }) }), el('button', { textContent: 'Open in a player', data: { id: 'open video' }, onclick: act('open_video', { exported: false }) })),
      x.copies.filter(c => c.file).map(c => extra(c.file, nameOf(c.file), `${sizeName(c.how) ?? 'Own size'}, H.264${c.size ? `, ${bytes(c.size)}` : ''}${c.current ? '' : '. It is made again with the next video'}`)),
      x.files?.folder && extra(x.files.folder, nameOf(x.files.folder), `${count(x.files.count, `${fileKind(x.files.how).toUpperCase()} file`)}, ${bytes(x.files.bytes)}${x.files.current ? '' : '. They are made again with the next video'}`),
      text(`Everything is in the folder ${folder}.`, 'soft where'),
      group('Go on from here', el('ul', { className: 'rows links' }, [...links, free > 1e6 && [`Free ${bytes(free)} on the disk…`, freeSpace]].filter(Boolean).map(([t, f]) => el('li', {}, el('button', { className: 'flat', data: { id: 'to ' + t.slice(0, 9) }, onclick: f }, el('span', { textContent: t }), icon('right'))))))];
  },
};
/** The working files: everything but the finished pictures and the videos. */
const freeable = () => s.disk.stages.filter(d => d.stage !== 'finish').reduce((a, d) => a + d.bytes, 0);
function freeSpace() {
  const free = freeable(), rest = s.disk.stages.reduce((a, d) => a + d.bytes, 0) - free + s.disk.videos;
  if (isBusy()) return sheet('Not now', [text('What is being made needs these files.')]);
  sheet(`Free ${bytes(free)}?`, [rest > 1e6 && text(`This day uses ${bytes(free + rest)}. The ${s.video ? 'videos and the ' : ''}finished pictures are ${bytes(rest)} of it, and they stay.`), text(`${rest > 1e6 ? 'The rest' : 'These'} are working files. SunLapse makes them again from your pictures when you change something, which takes ${about(s.disk.again)}. The space is free once the ${BIN} is emptied.`)],
    [['Keep them', null], [`Move ${bytes(free)} to the ${BIN}`, async () => { await change('drop', { stages: ['blink', 'align', 'calibrate'] }); edition++; refresh(); toast(`${bytes(free)} moved to the ${BIN}`); }, { className: 'pri' }]]);
}
