'use strict';
// What is made: the video and its speed, copies of it in other sizes, and its pictures as files; one frame alone; and the panel Finished.
const SIZES = [['For a phone', 1080, 1920], ['Upright post', 1080, 1350], ['Square', 1080, 1080], ['Wide', 1920, 1080], ['4K', 3840, 2160]];
const isGif = c => c.gif != null, isPage = c => c.page != null, isSize = (c, w, h) => !isGif(c) && !isPage(c) && c.width === w && c.height === h;
const sizeName = c => isGif(c) ? 'GIF' : isPage(c) ? 'Web page' : SIZES.find(z => isSize(c, z[1], z[2]))?.[0];
/** As a copy is called within a sentence. */
const copyWord = c => isGif(c) ? 'GIF' : lower(sizeName(c) ?? sized(c.width, c.height));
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
  if (playing) play(false);
  f(wants); loose = true; wantWords = what; sync(); paint(); path(); guide(); laterCopies();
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
/** A copy in this size, or of another `kind`, {gif: megabytes} or {page: {title, zone}}: as the last one of its kind was, but in the middle. */
const freshCopy = (width, height, kind) => ({ width, height, ...PLAIN, ...kind, ...(carry && { overlay: true }), ...(({ zoom, fps, mark, gif: most } = {}) => ({ ...(zoom && { zoom }), ...(fps && { fps }), ...(mark && { mark }), ...(most != null && { gif: most }) }))((mem.copies ?? []).find(c => !kind ? isSize(c, width, height) : 'gif' in kind ? isGif(c) : isPage(c))) });
/** A GIF is small, and has all of the picture. A web page has it too, as large as a window. */
const wholeSize = side => { const { w, h } = sizeNow(), k = Math.min(1, side / Math.max(w, h)); return [even(w * k), even(h * k)]; };
const MOST = [5, 10, 25, 50, 0];                           // megabytes; 0 is any size
function addCopy(c) { carry = false; wanted('the copy', w => { w.copies.push(c); active = w.copies.length - 1; }); built = ''; panel(); refresh(); }
function removeCopy(i) { wanted('the copy', w => { w.copies.splice(i, 1); active = active === i ? w.copies.length ? Math.min(i, w.copies.length - 1) : null : active > i ? active - 1 : active; }); built = ''; panel(); refresh(); }
const openCopy = i => { active = i; built = ''; panel(); refresh(); };
let pace = null;                                           // the speed from before the slider moved
const setPace = v => { pace ??= s.fps; s.fps = v; sync(); path(); guide(); clearTimeout(setPace.timer); setPace.timer = setTimeout(savePace, 500); };
const savePace = attempt(async () => {
  const old = pace, fps = s?.fps; pace = null; if (old == null || old === fps) return;
  await change('speed', { fps }); did('the speed', () => change('speed', { fps: old })); refresh();
});

// ---- the frame on the picture ------------------------------------------------------------------------------------------------------
/** A video can have bars, files have not. */
const canHaveBars = () => !!copyNow(), zoomOut = () => canHaveBars() ? cutNow().zoom : Math.max(1, cutNow()?.zoom ?? 1);
const marked = () => copyNow()?.mark ?? (active === 'files' && wants.files?.stage === 'finished' ? wants.files.mark : null);
/** The frame on a picture of this size: left, top, width, height. It stays on the picture, or in its middle where it is larger. The Rust side has the same. */
function cropOf(w, h, o = cutNow(), zoom = zoomOut()) {
  if (!o) return [0, 0, w, h];
  const shape = o.width / o.height, cw = Math.min(w, h * shape) / zoom, ch = cw / shape, put = (mid, all, part) => part >= all ? (all - part) / 2 : clamp(mid * all - part / 2, 0, all - part);
  return [put(o.x, w, cw), put(o.y, h, ch), cw, ch];
}
const filmSize = () => { const { w, h } = sizeNow(); return [Math.floor(w / 2) * 2, Math.floor(h / 2) * 2]; };
/** The zoom at which the whole picture is in the frame. */
const wholeZoom = () => { const [w, h] = filmSize(), o = cutNow(), a = o.width / o.height; return Math.min(w, h * a) / Math.max(w, h * a); };
/** How far the frame can be made smaller. */
const closest = () => canHaveBars() ? 8 : 50;
/** Sets the zoom and makes the frame's middle what is really in it, so that a move begins from there. */
function cropTo(zoom, x = cutNow().x, y = cutNow().y) {
  if (!cutNow()) return;
  editCut(o => {
    o.zoom = +clamp(zoom, canHaveBars() ? wholeZoom() : 1, closest()).toFixed(4); [o.x, o.y] = [clamp(x, 0, 1), clamp(y, 0, 1)];
    const [w, h] = filmSize(), [cx, cy, cw, ch] = cropOf(w, h); o.x = +((cx + cw / 2) / w).toFixed(5); o.y = +((cy + ch / 2) / h).toFixed(5);
  });
}
/** Makes the frame's part k times smaller; 0 is as much as possible. */
const cropBy = k => { if (cutNow()) cropTo(k ? zoomOut() * k : 1); };

/** Whether a part has one of the usual sizes. Every other one has a shape of its own. */
const isUsual = p => SIZES.some(z => z[1] === p.width && z[2] === p.height);
/** A part of any shape, from its place in the whole picture: left, top, width, height, all as parts of it. */
function partAt([l, t, w, h]) {
  const z = sizeNow(), k = Math.max(1, 64 / (w * z.w), 64 / (h * z.h)), p = { ...PLAIN, width: even(w * z.w * k), height: even(h * z.h * k), x: +(l + w / 2).toFixed(5), y: +(t + h / 2).toFixed(5) };
  if (isUsual(p)) p.width += 2;
  p.zoom = +clamp(Math.min(z.w, z.h * p.width / p.height) / (w * z.w), 1, 50).toFixed(4); return p;
}
/** What one sees of the picture while one looks closer: a part of it, or null. */
function seen() {
  if (!zoom || cropping() || !ready(drawn)) return null;
  const [x, y, w, h] = inner(place(drawn), drawn), l = clamp(-x / w, 0, 1), t = clamp(-y / h, 0, 1), r = clamp((stage.clientWidth - x) / w, 0, 1), b = clamp((stage.clientHeight - y) / h, 0, 1);
  return r <= l || b <= t || r - l > .99 && b - t > .99 ? null : partAt([l, t, r - l, b - t]);
}

const crop = $('crop'), mark = $('mark'), grip = $('mark-size');
let framed = [0, 0, 1, 1];                                 // where the frame is in the view
function frame(x, y, w, h) {
  framed = [x, y, w, h]; Object.assign(crop.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  const m = marked(); mark.hidden = grip.hidden = !m; crop.classList.toggle('whole', !cutNow()); if (!m) return;
  if (mark.dataset.file !== m.file) { mark.dataset.file = m.file; mark.src = logoAt(m.file); }
  const [left, top, mw, mh] = markIn(m, mark, w, h), [gx, gy] = gripAt(m);
  Object.assign(mark.style, { width: mw + 'px', left: left + 'px', top: top + 'px', opacity: m.opacity });
  Object.assign(grip.style, { left: left + mw * gx - 11 + 'px', top: top + mh * gy - 11 + 'px' }); grip.classList.toggle('other', gx !== gy); grip.hidden = !mh;
}
const logoAt = file => `${pictures}logo?${encodeURIComponent(file)}`;
/** Where the logo is on a picture of this size: left, top, width, height. */
function markIn(m, img, w, h) {
  const mw = m.size * w, mh = img.naturalWidth ? mw * img.naturalHeight / img.naturalWidth : 0, edge = m.margin * w;
  return [edge + (w - mw - 2 * edge) * m.x, edge + (h - mh - 2 * edge) * m.y, mw, mh];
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
const badMarks = new Set();                                // files of logos that could not be read
mark.onload = () => { badMarks.delete(mark.dataset.file); sync(); if (s) paint(); };
mark.onerror = () => { badMarks.add(mark.dataset.file); sync(); };

crop.onpointerdown = e => {
  if (e.button || !ready(drawn) || e.pointerType === 'touch' && !e.isPrimary) return;
  e.preventDefault(); crop.focus({ preventScroll: true }); crop.setPointerCapture(e.pointerId); pressed = true;
  const corner = e.target.dataset.corner, b = stage.getBoundingClientRect(), [px, py, pw, ph] = inner(place(drawn), drawn), [fx, fy, fw, fh] = framed, first = { ...cutNow(), zoom: zoomOut() }, m0 = marked() && { ...marked() };
  if (corner) {                                            // the opposite corner stays where it is
    const right = corner.includes('e'), low = corner.includes('s'), ax = right ? fx : fx + fw, ay = low ? fy : fy + fh, shape = fw / fh;
    crop.onpointermove = canHaveBars() || isUsual(first) ? m => {
      const w = Math.max(20, right ? m.clientX - b.left - ax : ax - m.clientX + b.left, (low ? m.clientY - b.top - ay : ay - m.clientY + b.top) * shape), z = clamp(first.zoom * fw / w, canHaveBars() ? wholeZoom() : 1, closest()), W = first.zoom * fw / z, H = W / shape;
      cropTo(z, (ax + (right ? W : -W) / 2 - px) / pw, (ay + (low ? H : -H) / 2 - py) / ph);
    } : m => {                                             // of any shape, as far as the picture goes
      const w = Math.max(16, right ? clamp(m.clientX - b.left, px, px + pw) - ax : ax - clamp(m.clientX - b.left, px, px + pw)), h = Math.max(16, low ? clamp(m.clientY - b.top, py, py + ph) - ay : ay - clamp(m.clientY - b.top, py, py + ph));
      editCut(o => Object.assign(o, partAt([((right ? ax : ax - w) - px) / pw, ((low ? ay : ay - h) - py) / ph, w / pw, h / ph])));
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
const chooseMark = attempt(async t => {
  const file = tauri ? await shell('choose_logo') : prompt('Logo (PNG, JPEG or WebP)'); if (!file) return;
  edit(t, 'the logo', o => { o.mark = { size: .15, margin: .02, x: 1, y: 1, opacity: 1, ...mem.mark, ...o.mark, file }; }); keep('mark', copyOf(state(t).mark)); panel();
});
/** A logo on this copy, on the finished files, or on one picture: nine places, or any other. */
function markRows() {
  const t = target, now = () => state(t)?.mark, put = f => edit(t, 'the logo', f), m = now(), last = mem.mark?.file, box = el('input', { type: 'checkbox', checked: !!m, data: { id: 'logo' } });
  box.onchange = () => { if (!box.checked) { keep('mark', copyOf(now())); put(o => { o.mark = null; }); } else if (last) put(o => { o.mark = { ...mem.mark }; }); else { box.checked = false; return chooseMark(t); } panel(); };
  const first = el('label', { className: 'tick' }, box, el('span', { textContent: 'My logo on it' }), el('span', { className: 'gap' }), m && el('span', { className: 'soft cut', textContent: nameOf(m.file), title: m.file }), m && flat('Change…', 'logo choose', e => { e.preventDefault(); chooseMark(t); }));
  if (!m) return [first];
  const spots = el('div', { className: 'spots', role: 'group', aria: { label: 'Where the logo goes' } }, ['top', 'middle', 'bottom'].flatMap((a, y) => ['left', 'middle', 'right'].map((b, x) => {
    const title = a === b ? 'In the middle' : `${big(a)} ${b}`, n = el('button', { title, aria: { label: title }, data: { id: `spot ${x}${y}` }, onclick: () => put(o => { o.mark.x = x / 2; o.mark.y = y / 2; }) });
    syncs.push(() => { const m = now(); n.setAttribute('aria-pressed', m?.x === x / 2 && m?.y === y / 2); }); return n;
  })));
  const k = (label, key, more) => knob(label, 'Logo', o => o.mark && +(o.mark[key] * 100).toFixed(2), (o, v) => { o.mark[key] = +(v / 100).toFixed(4); }, { step: .5, digits: 1, ...more }), bad = text('This picture is not there or could not be read. Choose it again, or remove it.', 'amber');
  syncs.push(() => (bad.hidden = !badMarks.has(now()?.file)));
  return [first, bad, el('div', { className: 'markplace' }, spots, el('div', {}, k('Size, %', 'size', { min: 1, max: 100, least: 1, most: 100, tip: 'Its width, compared with that of the picture' }), k('Margin, %', 'margin', { max: 10, most: 50, step: .1, tip: 'The distance from the edge' }), k('Opacity, %', 'opacity', { min: 5, max: 100, least: 0, step: 1, digits: 0 }))),
    t !== 'one' && text('Drag the logo on the picture to move it. The blue dot or a pinch changes its size.', 'soft')];
}
const cutButtons = () => el('div', { className: 'pair' }, el('button', { textContent: 'Fill', title: 'As much of the picture as possible, without bars', data: { id: 'crop fill' }, onclick: () => cropTo(1) }), canHaveBars() && el('button', { textContent: 'Whole picture', title: 'All of it, with black bars where it does not reach', data: { id: 'crop whole' }, onclick: () => cropTo(wholeZoom()) }), el('button', { textContent: 'Center', data: { id: 'crop center' }, onclick: () => cropTo(zoomOut(), .5, .5) }));
/** A new page has the time zone of the last one, but not its title. */
const freshPage = () => { const zone = (mem.copies ?? []).find(isPage)?.page.zone; return { title: '', ...(zone && { zone }) }; };
/** In which time zone the page tells its times. For another one than where it was recorded, the day has to know them in UTC. */
function zoneRow(c) {
  if (!s.utc) return null;
  const now = c.page.zone ?? '', names = Intl.supportedValuesOf?.('timeZone').filter(z => z !== 'UTC') ?? [], one = (value, words) => el('option', { value, textContent: words }), few = [['', 'As recorded'], ['UTC', 'UTC'], ['viewer', 'Of whoever looks at it']];
  if (now && !few.some(z => z[0] === now) && !names.includes(now)) names.unshift(now);
  const pick = el('select', { data: { id: 'copy zone' }, title: 'The time zone of the times on the page', onchange: () => editCopy(o => { if (pick.value) o.page.zone = pick.value; else delete o.page.zone; }) }, few.map(z => one(...z)), el('optgroup', { label: 'Time zones' }, names.map(z => one(z, z.replaceAll('_', ' ')))));
  pick.value = now; return el('label', { className: 'row' }, el('span', { textContent: 'Times' }), pick);
}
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
  const most = isGif(c) && [el('div', { className: 'row' }, el('span', { textContent: 'At most, MB' }), choices('The most megabytes', 'copy most', MOST.map(m => [m, m ? String(m) : 'Any', m ? `${m} megabytes` : 'As many bytes as it takes. The Sun can have a hundred megabytes']), () => copyNow()?.gif, v => { editCopy(o => { o.gif = v; }); panel(); })),
    text(c.gif ? 'To fit, it gets fewer colors, fewer frames a second and, if that is not enough, fewer pixels.' : 'Many places refuse a large GIF.', c.gif ? 'soft' : 'amber')];
  const title = isPage(c) && el('input', { type: 'text', maxLength: 200, value: c.page.title, placeholder: 'What it is, and the date', data: { id: 'copy title' }, oninput: () => editCopy(o => { o.page.title = title.value; }) });
  const page = title && [text('A folder with the video, and a line of the day to play it and drag through it. Open it on your computer, or put the folder on your web site.', 'soft'), el('label', { className: 'row' }, el('span', { textContent: 'Title' }), title), zoneRow(c)];
  return [most, page, text('Drag the frame on the picture, or its corners, to choose the part.', 'soft'),
    knob('Zoom', 'Part of the picture', o => o.zoom, (o, v) => { o.zoom = Math.max(v, +wholeZoom().toFixed(4)); }, { min: .3, max: 4, least: .02, most: 8, places: 2, tip: '1 fills the copy with as much of the picture as possible' }), cutButtons(), note,
    el('div', { className: 'wh' }, box('width', 'Width in pixels'), '×', box('height', 'Height in pixels'), el('span', { className: 'soft', textContent: 'pixels' }), el('span', { className: 'gap' }), el('button', { textContent: 'Turn', title: 'Upright instead of wide, or back', data: { id: 'copy turn' }, onclick: () => { editCopy(o => { [o.width, o.height] = [o.height, o.width]; }); cropTo(cutNow().zoom); panel(); } })),
    el('label', { className: 'tick' }, own, el('span', { textContent: 'Another speed than the video' })), c.fps != null && [knob('Frames/s', 'Speed of the copy', o => o.fps, (o, v) => { o.fps = v; }, { min: 1, max: 60, step: 1, digits: 0 })],
    markRows(), laidRow(),
    el('div', { className: 'backs' }, flat(isGif(c) ? 'One more GIF' : isPage(c) ? 'One more web page' : 'One more in this size', 'copy more', () => addCopy({ ...copyOf(copyNow()), x: .5, y: .5 })), flat('Save this copy somewhere else…', 'copy export', () => exportCopy(active), { disabled: !s.video || isBusy(), title: s.video ? 'Makes it now, from the finished video' : 'Make the video first: the copy is made from it' }),
      flat('One picture like this…', 'copy still', () => oneFrame({ part: 'copy ' + active, mark: copyNow().mark, overlay: !!copyNow().overlay }), { title: 'This frame alone, with the same part and logo. It needs no video' }))];
}
/** Every program reads TIFF; one that is not made for astronomy may not read FITS. */
const tiffFirst = () => !!s.editor && !['PixInsight', 'Siril'].includes(s.editor);
const freshFiles = () => ({ stage: 'sharpened', tiff: tiffFirst(), part: null, mark: null });
/** The size of a picture that is written. The Rust side counts the same. */
function oneSize(p) {
  const { w, h } = sizeNow(), [x, y, cw, ch] = cropOf(w, h, p.part, Math.max(1, p.part?.zoom ?? 1)), one = (at, n, all) => clamp(Math.round(at + n), Math.round(at) + 1, all) - Math.round(at);
  return { w: one(x, cw, w), h: one(y, ch, h) };
}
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
const SHAPES = [['whole', 'Whole picture'], ...SIZES.slice(0, 4).map(([n, w, h]) => [`${w}x${h}`, `A part: ${n.toLowerCase()}`]), ['any', 'A part: any shape']];
const shapeOf = p => !p ? 'whole' : isUsual(p) ? `${p.width}x${p.height}` : 'any';
/** The part in another shape. It stays where it is. The first one of any shape begins with what one sees. */
function shaped(p, v) {
  if (v === 'whole') return null;
  if (v !== 'any') { const [width, height] = v.split('x').map(Number); return { ...PLAIN, ...p, width, height }; }
  if (!p) return seen() ?? partAt([1 / 6, 1 / 6, 2 / 3, 2 / 3]);
  const { w, h } = sizeNow(), [x, y, cw, ch] = cropOf(w, h, p, Math.max(1, p.zoom)); return partAt([x / w, y / h, cw / w, ch / h]);
}
const partRow = (id, list, onchange) => el('label', { className: 'row' }, el('span', { textContent: 'Which part' }), el('select', { data: { id }, onchange: e => onchange(e.target.value) }, list.map(([value, textContent]) => el('option', { value, textContent }))));
function filesRows() {
  const get = () => wants.files ?? freshFiles(), set = f => { wanted('the files', w => f(w.files)); panel(); };
  const pick = partRow('files part', SHAPES, v => set(o => { o.part = shaped(o.part, v); })), note = text('', 'soft');
  syncs.push(() => { if (!wants.files) return; pick.lastElementChild.value = shapeOf(wants.files.part); note.textContent = `Drag the frame on the picture, or its corners. The files get ${pixels(oneSize(wants.files))} pixels, never resized.`; });
  return [kindRows(get, set, 'files'), pick, wants.files.part && [note, cutButtons()], wants.files.stage === 'finished' && [markRows(), laidRow()],
    el('div', { className: 'backs' }, flat('Save them somewhere else…', 'files export', exportFiles, { disabled: !s.video || isBusy(), title: s.video ? 'Makes them now, as they are in the finished video' : 'Make the video first' }))];
}
PANELS.video = {
  sign: () => [wants.copies.map(c => [c.width, c.height, c.gif, isPage(c), c.fps != null, c.mark?.file, c.overlay]), isBlank(laid), wants.files && [wants.files.stage, fileKind(wants.files), wants.files.overlay, shapeOf(wants.files.part), wants.files.mark?.file], active, s.editor, kept().length, sizeNow(), !!s.video, isBusy(), mem.copies?.length, mem.mark?.file],
  make() {
    const w = wants, n = kept().length, len = el('span', { className: 'soft' }), used = new Set(), range = el('input', { type: 'range', min: 3, max: 60, step: 1, aria: { label: 'Frames a second' }, data: { id: 'speed' }, oninput: () => setPace(+range.value) }), out = el('output'), room = el('span', { className: 'soft num' }), last = (mem.copies ?? []).filter(c => c.width);
    syncs.push(() => { range.value = s.fps; range.style.setProperty('--at', clamp((s.fps - 3) / 57, 0, 1)); out.textContent = `${s.fps} a second`; len.textContent = `${lengthNow()} long`; room.textContent = bytes(n * oneBytes(wants.files ?? freshFiles())); });
    const row = (name, width, height, i, kind) => {
      const about = !kind ? sized(width, height) : 'gif' in kind ? 'plays by itself in messages and on web pages' : 'with a line of the day to drag through';
      const c = i >= 0 ? w.copies[i] : null, on = active === i && !!c, box = el('input', { type: 'checkbox', checked: !!c, aria: { label: `${name}, ${about}` }, data: { id: `copy ${name}` }, onchange: () => box.checked ? addCopy(freshCopy(width, height, kind)) : removeCopy(i) });
      if (c) used.add(i);
      return el('div', { className: 'copy' + (on ? ' on' : '') }, el('div', { className: 'line' }, el('label', { className: 'tick' }, box, el('span', { textContent: name }), el('span', { className: 'soft num', textContent: about })), el('span', { className: 'gap' }), c && !on && flat('Show', 'show copy ' + i, () => openCopy(i), { aria: { label: `Show the part of the copy ${name}` } })), on && el('div', { className: 'inside' }, within('copy', () => copyRows(c))));
    };
    const presets = SIZES.map(([name, wide, high]) => row(name, wide, high, w.copies.findIndex(c => isSize(c, wide, high))));
    presets.push(row('GIF', ...wholeSize(640), w.copies.findIndex(isGif), { gif: 10 }), row('Web page', ...wholeSize(1280), w.copies.findIndex(isPage), { page: freshPage() }));
    return [el('div', { className: 'h' }, el('h2', { textContent: 'Video' }), len),
      text(`The full video is always made: ${pixels({ w: filmSize()[0], h: filmSize()[1] })}, every frame, nothing cut.`),
      el('label', { className: 'slide pace' }, el('span', { textContent: 'Speed' }), range, out),
      group('Make copies, too', !w.copies.length && last.length > 0 && flat(`As last time: ${listed(last.map(copyWord))}`, 'copies last', () => { wanted('the copies', x => { x.copies = last.map(({ overlay, ...c }) => ({ ...PLAIN, ...copyOf(c), ...(isPage(c) && { page: { ...c.page, title: '' } }), ...(overlay && !isBlank(laid) && { overlay }), x: .5, y: .5 })); active = 0; }); panel(); refresh(); }),
        presets, w.copies.map((c, i) => !used.has(i) && row(nameOfCopy(i), c.width, c.height, i, isGif(c) ? { gif: c.gif } : isPage(c) ? { page: c.page } : null)), flat('Another size…', 'copy own', () => addCopy({ width: 1600, height: 1200, ...PLAIN }))),
      group(s.editor ? `For ${s.editor} and other programs` : 'For other programs', el('div', { className: 'copy' + (active === 'files' && w.files ? ' on' : '') }, el('div', { className: 'line' }, el('label', { className: 'tick' },
        el('input', { type: 'checkbox', checked: !!w.files, data: { id: 'files' }, onchange: e => { const on = e.target.checked; wanted('the files', x => { x.files = on ? freshFiles() : null; active = on ? 'files' : x.copies.length ? 0 : null; }); panel(); refresh(); } }),
        el('span', { textContent: `All ${n} frames as files` }), room), el('span', { className: 'gap' }), w.files && active !== 'files' && flat('Show', 'show files', () => openCopy('files'))), w.files && active === 'files' && el('div', { className: 'inside' }, within('files', filesRows))),
        !w.files && text('For one frame only, use the button on the picture. It needs no video.', 'soft'))];
  },
};

// ---- somewhere else ----------------------------------------------------------------------------------------------------------------
const folderOf = to => to.replace(/[\\/][^\\/]*$/, '');
const exportCopy = attempt(async i => {
  await flush(); const how = copyOf(wants.copies[i]), to = tauri ? await shell('choose_export', { date: s.date, how, folder: mem.folder ?? null }) : prompt('Save as', mem.folder || '');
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
  sheet('Saved', [text(nameOf(work.export)), text(folderOf(work.export), 'soft path')], [['Close', null], kind === 'video' || kind === 'page' ? [kind === 'page' ? 'Open the page' : 'Play', () => shell('open_video', { date: s.date, exported: true })] : kind === 'still' && s.editor && [`Open in ${s.editor}`, () => shell('exported_in_editor')], [`Show in ${FILES}`, show, { className: 'pri' }]].filter(Boolean));
}

// ---- one frame -------------------------------------------------------------------------------------------------------------------
let single = null;                                         // the picture that is asked for: how it should be, and how that is changed
const logos = new Map();                                   // pictures of logos, by file
function logoOf(file) {
  if (!logos.has(file)) logos.set(file, new Promise((ok, no) => { const i = new Image(); i.onload = () => { badMarks.delete(file); ok(i); }; i.onerror = () => { badMarks.add(file); logos.delete(file); no(); }; i.src = logoAt(file); }));
  return logos.get(file);
}
/**
 * One frame with its full depth, for the program that opens pictures or as a file. It needs no video. With `like` it is a finished picture, for showing it:
 * {part, mark, overlay}, as a copy has them. Without it, what is measured goes along if it is on the screen.
 */
function oneFrame(like) {
  if (playing) play(false);
  const { logo: hadLogo, by, ...last } = mem.one ?? {}; if (by !== s.editor) delete last.tiff; // the kind of file was chosen for another program
  const i = at, f = s.frames[i], how = { stage: 'sharpened', tiff: tiffFirst(), shown: 'tiff', over: 'png', ...last, part: 'whole', mark: hadLogo ? copyOf(mem.mark) : null, overlay: isLaid(), ...(like && { stage: 'finished', ...copyOf(like) }) };
  const only = p => p && { ...PLAIN, width: p.width, height: p.height, zoom: p.zoom, x: p.x, y: p.y }, parts = [['whole', 'Whole picture'], ['seen', 'What you see now', seen()], ...wants.copies.map((c, k) => ['copy ' + k, `As in the copy “${nameOfCopy(k)}”`, only(c)]), ['files', 'As in the files', only(wants.files?.part)]].filter(([v, , p]) => p || v === 'whole');
  // a logo and measurements go on finished pictures only, and such a picture is for showing, if nothing else was chosen
  const isDone = () => how.stage === 'finished', over = () => isDone() && how.overlay && !isBlank(laid), kind = () => like || isDone() && how.mark || over() ? 'over' : 'shown';
  const wanted = () => ({ stage: how.stage, tiff: how.tiff, part: parts.find(x => x[0] === how.part)[2] ?? null, mark: isDone() ? how.mark : null, ...(isDone() && how[kind()] !== 'tiff' && { shown: how[kind()] }), ...(over() && { overlay: true }) });
  const c = el('canvas'), film = el('div', { className: 'mini' }, c), name = el('b'), size = text('', 'soft'), logo = el('div'), box = el('input', { type: 'checkbox', data: { id: 'one laid' }, onchange: () => single.change(o => { o.overlay = box.checked; if (o.overlay) o.stage = 'finished'; }) });
  let ofLogo = []; const stay = [], apart = (list, make) => { const was = syncs; syncs = list; try { return within('one', make); } finally { syncs = was; } }, follow = () => [...stay, ...ofLogo].forEach(f => f());
  const draw = latest(async () => {
    const o = wanted(), z = oneSize(o), b = await tried(i, { aligned: 'aligned', sharpened: 'calibrated', finished: 'processed' }[o.stage], look), [l, t, r, u] = areaOf(), [x, y, w, h] = cropOf((r - l) * b.width, (u - t) * b.height, o.part, Math.max(1, o.part?.zoom ?? 1)), left = l * b.width + x, top = t * b.height + y;
    const img = o.mark && await logoOf(o.mark.file).catch(() => null), e = o.overlay && await call('overlay', { date: s.date, frame: f.name, laid, view: [left / b.width, top / b.height, (left + w) / b.width, (top + h) / b.height], width: z.w, height: z.h });
    const g = c.getContext('2d'), k = Math.max(1, 480 / Math.max(w, h)); c.width = Math.round(w * k); c.height = Math.round(h * k); g.imageSmoothingQuality = 'high'; g.drawImage(b, -left * k, -top * k, b.width * k, b.height * k);
    if (img) { g.globalAlpha = o.mark.opacity; g.drawImage(img, ...markIn(o.mark, img, c.width, c.height)); }
    film.replaceChildren(c, ...(e ? [graft(e.svg, 'p')] : [])); follow();
  });
  const first = id => (id === 'open') === (!!s.editor && !wanted().shown) ? 'pri' : ''; // what one most likely wants to do with it
  const update = () => {
    const o = wanted(), [, a, b] = $('sheet').querySelectorAll('.ends button'); a.className = first('save'); if (b) b.className = first('open');
    name.textContent = `SunLapse ${s.date} ${f.clock.length === 6 ? f.clock : `No. ${f.clock}`} ${o.stage}.${KINDS_OF_FILE[fileKind(o)][3]}`; size.textContent = `${pixels(oneSize(o))}, ${oneBytes(o) < 1e6 ? '' : 'about '}${bytes(oneBytes(o))}.${s.video ? '' : ' No video is needed for this.'}`; box.checked = over();
    fillIn(logo, JSON.stringify([isDone(), how.mark?.file, mem.mark?.file]), () => isDone() && apart(ofLogo = [], markRows)); follow(); draw();
  };
  single = { how, change(f) { f(how); keep('one', { stage: like ? last.stage ?? 'sharpened' : how.stage, tiff: how.tiff, shown: how.shown, over: how.over, logo: !!how.mark, by: s.editor }); if (how.mark) keep('mark', copyOf(how.mark)); update(); } };
  const rows = apart(stay, () => kindRows(wanted, f => single.change(h => { const o = wanted(), was = isDone(), k = kind(); f(o); h.stage = o.stage; h.tiff = o.tiff; if (was && isDone()) h[k] = fileKind(o); }), 'one'));
  const pick = partRow('one part', parts, v => single.change(h => { h.part = v; })); pick.lastElementChild.value = how.part;
  const wait = isBusy() ? 'Wait until the present work is done' : '';
  const make = async (name, args) => { size.textContent = 'One moment…'; try { await call(name, { date: s.date, how: wanted(), ...args }); await finished(); } catch (e) { update(); throw e; } };
  const open = async () => { await flush(); await make('still', { frame: f.name }); await shell('exported_in_editor'); };
  const save = async () => {
    await flush(); const to = tauri ? await shell('choose_pictures', { date: s.date, how: wanted(), still: f.name, folder: mem.folder ?? null }) : prompt('Save as', mem.folder || ''); if (!to) return true;
    keep('folder', folderOf(to)); await make('pictures', { to, still: f.name, replace: !!tauri }); exported(); return true;
  };
  sheet('This frame alone', [el('div', { className: 'one' }, film, el('div', {}, name, size, rows, parts.length > 1 ? pick : text('For only a part of it, look closer first.', 'soft'), logo, !isBlank(laid) && el('label', { className: 'tick', title: 'The Earth for scale, rulers and marks. They go on finished pictures' }, box, 'With the measurements')))], [['Cancel', null], ['Save as a file…', save, { disabled: !!wait, title: wait, className: first('save') }], s.editor && [`Open in ${s.editor}`, open, { disabled: !!wait, title: wait, className: first('open') }]].filter(Boolean), 'wide');
  update();
}

// ---- the panel Finished ------------------------------------------------------------------------------------------------------------
const showIn = `Show in ${FILES}`;
PANELS.done = {
  sign: () => [s.video, s.extras, s.disk, behind(), s.size.aligned, s.editor],
  make() {
    const v = s.video, x = s.extras, folder = nameOf(s.dir), z = s.size.aligned ?? s.size.now, n = s.frames.filter(f => f.in_video).length, act = (name, args) => attempt(() => shell(name, { date: s.date, ...args }));
    const block = (name, sub, tip, ...buttons) => el('div', { className: 'file' }, el('b', { textContent: name, title: tip ?? '' }), el('span', { className: 'soft', textContent: sub }), el('div', { className: 'pair' }, buttons));
    const extra = (file, name, sub, canOpen) => block(name, sub, file, el('button', { textContent: showIn, data: { id: 'show ' + name }, onclick: act('reveal_extra', { file }) }), canOpen && el('button', { textContent: 'Open', data: { id: 'open ' + name }, onclick: act('open_extra', { file }) }));
    const links = [['Another copy, for a phone or a post', () => { active = null; station('video'); }], [`The frames as files, for ${s.editor ?? 'other programs'}`, () => { active = wants.files ? 'files' : null; station('video'); }], [s.editor ? `This frame in ${s.editor}` : 'This frame as a file', () => oneFrame()], ...(s.overlay ? [[s.overlay.body === 'sun' ? 'Measure, with the Earth for scale' : 'Measure on the picture', () => measure(true)]] : []), ['Another look', () => station('look')], ['Leave out or take back frames', () => station('frames')]], free = freeable();
    return [head('Finished', behind() ? 'without your latest changes' : `made ${when(v.at, true)}`),
      block(`SunLapse ${s.date} full.mov`, `${pixels({ w: Math.floor(z.w / 2) * 2, h: Math.floor(z.h / 2) * 2 })}, ${count(n, 'frame')}, ${lengthOf(v.seconds)}, ${bytes(v.size)}`, s.dir, el('button', { className: behind() ? '' : 'pri', textContent: showIn, data: { id: 'show video' }, onclick: act('reveal', { what: 'video' }) }), el('button', { textContent: 'Open in a player', data: { id: 'open video' }, onclick: act('open_video', { exported: false }) })),
      x.copies.filter(c => c.file).map(c => extra(c.file, nameOf(c.file), `${isGif(c.how) ? c.pixels ? `GIF, ${sized(...c.pixels)}` : 'GIF' : isPage(c.how) ? `Web page, ${sized(c.how.width, c.how.height)}` : `${sizeName(c.how) ?? 'Own size'}, H.264`}${c.size ? `, ${bytes(c.size)}` : ''}${c.current ? '' : '. It is made again with the next video'}`, !isGif(c.how))),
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
