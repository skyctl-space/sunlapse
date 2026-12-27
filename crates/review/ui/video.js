'use strict';
// What is made: the video and its speed, copies of it in other sizes, and its pictures as files; one frame alone; and the panel Finished.
const SIZES = [[tr('video.size.phone'), 1080, 1920], [tr('video.size.post'), 1080, 1350], [tr('video.size.square'), 1080, 1080], [tr('video.size.wide'), 1920, 1080], ['4K', 3840, 2160]];
const isGif = c => c.gif != null, isPage = c => c.page != null, isSize = (c, w, h) => !isGif(c) && !isPage(c) && c.width === w && c.height === h;
const sizeName = c => isGif(c) ? 'GIF' : isPage(c) ? tr('video.page') : SIZES.find(z => isSize(c, z[1], z[2]))?.[0];
/** As a copy is called within a sentence. */
const copyWord = c => isGif(c) ? 'GIF' : lower(sizeName(c) ?? sized(c.width, c.height));
/** Each copy has a name of its own: with several of one size, the second and the next ones have a number. */
const nameOfCopy = i => { const name = c => sizeName(c) ?? tr('video.ownSize'), n = name(wants.copies[i]), k = wants.copies.slice(0, i + 1).filter(c => name(c) === n).length; return k > 1 ? `${n} (${k})` : n; };
const even = n => clamp(Math.round(n / 2) * 2, 64, 8192);
const STEPS = [['aligned', tr('video.stage.aligned'), tr('video.stage.aligned.what')], ['sharpened', tr('video.stage.sharpened'), tr('video.stage.sharpened.what')], ['finished', tr('video.stage.finished'), tr('video.stage.finished.what')]];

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
const editCopy = f => wanted(tr(active === 'files' ? 'video.undo.files' : 'video.undo.copy'), () => f(copyNow() ?? wants.files));
const editCut = f => wanted(tr(active === 'files' ? 'video.undo.files' : 'video.undo.copy'), () => f(cutNow()));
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
function addCopy(c) { carry = false; wanted(tr('video.undo.copy'), w => { w.copies.push(c); active = w.copies.length - 1; }); built = ''; panel(); refresh(); }
function removeCopy(i) { wanted(tr('video.undo.copy'), w => { w.copies.splice(i, 1); active = active === i ? w.copies.length ? Math.min(i, w.copies.length - 1) : null : active > i ? active - 1 : active; }); built = ''; panel(); refresh(); }
const openCopy = i => { active = i; built = ''; panel(); refresh(); };
let pace = null;                                           // the speed from before the slider moved
const setPace = v => { pace ??= s.fps; s.fps = v; sync(); path(); guide(); clearTimeout(setPace.timer); setPace.timer = setTimeout(savePace, 500); };
const savePace = attempt(async () => {
  const old = pace, fps = s?.fps; pace = null; if (old == null || old === fps) return;
  await change('speed', { fps }); did(tr('video.undo.speed'), () => change('speed', { fps: old })); refresh();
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
  const file = tauri ? await shell('choose_logo') : prompt(tr('video.logo.choose')); if (!file) return;
  edit(t, tr('video.undo.logo'), o => { o.mark = { size: .15, margin: .02, x: 1, y: 1, opacity: 1, ...mem.mark, ...o.mark, file }; }); keep('mark', copyOf(state(t).mark)); panel();
});
/** A logo on this copy, on the finished files, or on one picture: nine places, or any other. */
function markRows() {
  const t = target, now = () => state(t)?.mark, put = f => edit(t, tr('video.undo.logo'), f), m = now(), last = mem.mark?.file, box = el('input', { type: 'checkbox', checked: !!m, data: { id: 'logo' } });
  box.onchange = () => { if (!box.checked) { keep('mark', copyOf(now())); put(o => { o.mark = null; }); } else if (last) put(o => { o.mark = { ...mem.mark }; }); else { box.checked = false; return chooseMark(t); } panel(); };
  const first = el('label', { className: 'tick' }, box, el('span', { textContent: tr('video.logo.tick') }), el('span', { className: 'gap' }), m && el('span', { className: 'soft cut', textContent: nameOf(m.file), title: m.file }), m && flat(tr('days.change'), 'logo choose', e => { e.preventDefault(); chooseMark(t); }));
  if (!m) return [first];
  const spots = el('div', { className: 'spots', role: 'group', aria: { label: tr('video.logo.where') } }, ['top', 'middle', 'bottom'].flatMap((a, y) => ['left', 'middle', 'right'].map((b, x) => {
    const title = tr(`video.spot.${a}.${b}`), n = el('button', { title, aria: { label: title }, data: { id: `spot ${x}${y}` }, onclick: () => put(o => { o.mark.x = x / 2; o.mark.y = y / 2; }) });
    syncs.push(() => { const m = now(); n.setAttribute('aria-pressed', m?.x === x / 2 && m?.y === y / 2); }); return n;
  })));
  const k = (label, key, more) => knob(label, tr('video.logo'), o => o.mark && +(o.mark[key] * 100).toFixed(2), (o, v) => { o.mark[key] = +(v / 100).toFixed(4); }, { step: .5, digits: 1, ...more }), bad = text(tr('video.logo.bad'), 'amber');
  syncs.push(() => (bad.hidden = !badMarks.has(now()?.file)));
  return [first, bad, el('div', { className: 'markplace' }, spots, el('div', {}, k(tr('video.logo.size'), 'size', { min: 1, max: 100, least: 1, most: 100, tip: tr('video.logo.size.hint') }), k(tr('video.logo.margin'), 'margin', { max: 10, most: 50, step: .1, tip: tr('video.logo.margin.hint') }), k(tr('video.logo.opacity'), 'opacity', { min: 5, max: 100, least: 0, step: 1, digits: 0 }))),
    t !== 'one' && text(tr('video.logo.drag'), 'soft')];
}
const cutButtons = () => el('div', { className: 'pair' }, el('button', { textContent: tr('video.fill'), title: tr('video.fill.hint'), data: { id: 'crop fill' }, onclick: () => cropTo(1) }), canHaveBars() && el('button', { textContent: tr('video.whole'), title: tr('video.whole.hint'), data: { id: 'crop whole' }, onclick: () => cropTo(wholeZoom()) }), el('button', { textContent: tr('video.center'), data: { id: 'crop center' }, onclick: () => cropTo(zoomOut(), .5, .5) }));
/** A new page has the time zone of the last one, but not its title. */
const freshPage = () => { const zone = (mem.copies ?? []).find(isPage)?.page.zone; return { title: '', ...(zone && { zone }) }; };
/** In which time zone the page tells its times. For another one than where it was recorded, the day has to know them in UTC. */
function zoneRow(c) {
  if (!s.utc) return null;
  const now = c.page.zone ?? '', names = Intl.supportedValuesOf?.('timeZone').filter(z => z !== 'UTC') ?? [], one = (value, words) => el('option', { value, textContent: words }), few = [['', tr('video.zone.recorded')], ['UTC', 'UTC'], ['viewer', tr('video.zone.viewer')]];
  if (now && !few.some(z => z[0] === now) && !names.includes(now)) names.unshift(now);
  const pick = el('select', { data: { id: 'copy zone' }, title: tr('video.zone.hint'), onchange: () => editCopy(o => { if (pick.value) o.page.zone = pick.value; else delete o.page.zone; }) }, few.map(z => one(...z)), el('optgroup', { label: tr('video.zone.all') }, names.map(z => one(z, z.replaceAll('_', ' ')))));
  pick.value = now; return el('label', { className: 'row' }, el('span', { textContent: tr('video.zone') }), pick);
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
    note.textContent = k > 1.05 ? tr('video.scale.larger', { x: num(k, 1) }) : k < .95 ? tr('video.scale.smaller', { x: Math.round(k * 100) }) : tr('video.scale.same'); note.className = k > 2 ? 'amber' : 'soft';
  });
  const most = isGif(c) && [el('div', { className: 'row' }, el('span', { textContent: tr('video.most') }), choices(tr('video.most.label'), 'copy most', MOST.map(m => [m, m ? String(m) : tr('video.most.any'), m ? tr('video.most.mb', { x: m }) : tr('video.most.any.hint')]), () => copyNow()?.gif, v => { editCopy(o => { o.gif = v; }); panel(); })),
    text(tr(c.gif ? 'video.most.fit' : 'video.most.large'), c.gif ? 'soft' : 'amber')];
  const title = isPage(c) && el('input', { type: 'text', maxLength: 200, value: c.page.title, placeholder: tr('video.page.titleHint'), data: { id: 'copy title' }, oninput: () => editCopy(o => { o.page.title = title.value; }) });
  const page = title && [text(tr('video.page.what'), 'soft'), el('label', { className: 'row' }, el('span', { textContent: tr('video.page.title') }), title), zoneRow(c)];
  return [most, page, text(tr('video.drag'), 'soft'),
    knob(tr('video.zoom'), tr('video.zoom.of'), o => o.zoom, (o, v) => { o.zoom = Math.max(v, +wholeZoom().toFixed(4)); }, { min: .3, max: 4, least: .02, most: 8, places: 2, tip: tr('video.zoom.hint') }), cutButtons(), note,
    el('div', { className: 'wh' }, box('width', tr('video.width')), '×', box('height', tr('video.height')), el('span', { className: 'soft', textContent: tr('video.pixels') }), el('span', { className: 'gap' }), el('button', { textContent: tr('video.turn'), title: tr('video.turn.hint'), data: { id: 'copy turn' }, onclick: () => { editCopy(o => { [o.width, o.height] = [o.height, o.width]; }); cropTo(cutNow().zoom); panel(); } })),
    el('label', { className: 'tick' }, own, el('span', { textContent: tr('video.copySpeed') })), c.fps != null && [knob(tr('video.copySpeed.fps'), tr('video.copySpeed.of'), o => o.fps, (o, v) => { o.fps = v; }, { min: 1, max: 60, step: 1, digits: 0 })],
    markRows(), laidRow(),
    el('div', { className: 'backs' }, flat(tr(isGif(c) ? 'video.more.gif' : isPage(c) ? 'video.more.page' : 'video.more.size'), 'copy more', () => addCopy({ ...copyOf(copyNow()), x: .5, y: .5 })), flat(tr('video.saveCopy'), 'copy export', () => exportCopy(active), { disabled: !s.video || isBusy(), title: tr(s.video ? 'video.saveCopy.now' : 'video.saveCopy.later') }),
      flat(tr('video.likeThis'), 'copy still', () => oneFrame({ part: 'copy ' + active, mark: copyNow().mark, overlay: !!copyNow().overlay }), { title: tr('video.likeThis.hint') }))];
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
  fits: [tr('video.kind.fits'), tr('video.kind.fits.what'), 4, 'fits'], tiff: [tr('video.kind.tiff'), tr('video.kind.tiff.what'), 2, 'tif'],
  png: ['PNG', tr('video.kind.png.what'), .45, 'png'], jpeg: ['JPEG', tr('video.kind.jpeg.what'), .3, 'jpg'],
};
const fileKind = p => p.stage === 'finished' ? p.shown ?? 'tiff' : p.tiff ? 'tiff' : 'fits';
const oneBytes = p => { const z = oneSize(p); return z.w * z.h * (s.colored || p.stage === 'finished' ? 3 : 1) * KINDS_OF_FILE[fileKind(p)][2]; };
/** The kind of file, for all frames or for one: `get` and `set` reach the choice. */
function kindRows(get, set, id) {
  const how = text('', 'soft'), offer = (...kinds) => choices(tr('video.kind'), id + ' kind', kinds.map(k => [k, ...KINDS_OF_FILE[k]]), () => fileKind(get()), v => set(o => { if (o.stage !== 'finished') o.tiff = v === 'tiff'; else if (v === 'tiff') delete o.shown; else o.shown = v; })), whole = offer('fits', 'tiff'), shown = offer('tiff', 'png', 'jpeg');
  syncs.push(() => { const { stage } = get(); how.textContent = STEPS.find(x => x[0] === stage)[2] + (stage === 'finished' && saved.color.pixinsight ? ' ' + tr('video.stage.pixinsight') : ''); whole.hidden = stage === 'finished'; shown.hidden = !whole.hidden; });
  return [choices(tr('video.stage'), id + ' stage', STEPS.map(([v, t]) => [v, t]), () => get().stage, v => set(o => { o.stage = v; if (v !== 'finished') { o.mark = null; delete o.overlay; delete o.shown; } })), how, whole, shown];
}
const SHAPES = [['whole', tr('video.whole')], ...SIZES.slice(0, 4).map(([n, w, h]) => [`${w}x${h}`, tr('video.part', { what: lower(n) })]), ['any', tr('video.part.any')]];
const shapeOf = p => !p ? 'whole' : isUsual(p) ? `${p.width}x${p.height}` : 'any';
/** The part in another shape. It stays where it is. The first one of any shape begins with what one sees. */
function shaped(p, v) {
  if (v === 'whole') return null;
  if (v !== 'any') { const [width, height] = v.split('x').map(Number); return { ...PLAIN, ...p, width, height }; }
  if (!p) return seen() ?? partAt([1 / 6, 1 / 6, 2 / 3, 2 / 3]);
  const { w, h } = sizeNow(), [x, y, cw, ch] = cropOf(w, h, p, Math.max(1, p.zoom)); return partAt([x / w, y / h, cw / w, ch / h]);
}
const partRow = (id, list, onchange) => el('label', { className: 'row' }, el('span', { textContent: tr('video.part.which') }), el('select', { data: { id }, onchange: e => onchange(e.target.value) }, list.map(([value, textContent]) => el('option', { value, textContent }))));
function filesRows() {
  const get = () => wants.files ?? freshFiles(), set = f => { wanted(tr('video.undo.files'), w => f(w.files)); panel(); };
  const pick = partRow('files part', SHAPES, v => set(o => { o.part = shaped(o.part, v); })), note = text('', 'soft');
  syncs.push(() => { if (!wants.files) return; pick.lastElementChild.value = shapeOf(wants.files.part); note.textContent = tr('video.files.drag', { size: pixels(oneSize(wants.files)) }); });
  return [kindRows(get, set, 'files'), pick, wants.files.part && [note, cutButtons()], wants.files.stage === 'finished' && [markRows(), laidRow()],
    el('div', { className: 'backs' }, flat(tr('video.saveFiles'), 'files export', exportFiles, { disabled: !s.video || isBusy(), title: tr(s.video ? 'video.saveFiles.now' : 'video.saveFiles.later') }))];
}
PANELS.video = {
  sign: () => [wants.copies.map(c => [c.width, c.height, c.gif, isPage(c), c.fps != null, c.mark?.file, c.overlay]), isBlank(laid), wants.files && [wants.files.stage, fileKind(wants.files), wants.files.overlay, shapeOf(wants.files.part), wants.files.mark?.file], active, s.editor, kept().length, sizeNow(), !!s.video, isBusy(), mem.copies?.length, mem.mark?.file],
  make() {
    const w = wants, n = kept().length, len = el('span', { className: 'soft' }), used = new Set(), range = el('input', { type: 'range', min: 3, max: 60, step: 1, aria: { label: tr('video.speed.label') }, data: { id: 'speed' }, oninput: () => setPace(+range.value) }), out = el('output'), room = el('span', { className: 'soft num' }), last = (mem.copies ?? []).filter(c => c.width);
    syncs.push(() => { range.value = s.fps; range.style.setProperty('--at', clamp((s.fps - 3) / 57, 0, 1)); out.textContent = tr('video.speed.is', { x: s.fps }); len.textContent = tr('video.long', { time: lengthNow() }); room.textContent = bytes(n * oneBytes(wants.files ?? freshFiles())); });
    const row = (name, width, height, i, kind) => {
      const about = !kind ? sized(width, height) : 'gif' in kind ? tr('video.gif.what') : tr('video.page.short');
      const c = i >= 0 ? w.copies[i] : null, on = active === i && !!c, box = el('input', { type: 'checkbox', checked: !!c, aria: { label: `${name}, ${about}` }, data: { id: `copy ${name}` }, onchange: () => box.checked ? addCopy(freshCopy(width, height, kind)) : removeCopy(i) });
      if (c) used.add(i);
      return el('div', { className: 'copy' + (on ? ' on' : '') }, el('div', { className: 'line' }, el('label', { className: 'tick' }, box, el('span', { textContent: name }), el('span', { className: 'soft num', textContent: about })), el('span', { className: 'gap' }), c && !on && flat(tr('video.show'), 'show copy ' + i, () => openCopy(i), { aria: { label: tr('video.show.copy', { name }) } })), on && el('div', { className: 'inside' }, within('copy', () => copyRows(c))));
    };
    const presets = SIZES.map(([name, wide, high]) => row(name, wide, high, w.copies.findIndex(c => isSize(c, wide, high))));
    presets.push(row('GIF', ...wholeSize(640), w.copies.findIndex(isGif), { gif: 10 }), row(tr('video.page'), ...wholeSize(1280), w.copies.findIndex(isPage), { page: freshPage() }));
    return [el('div', { className: 'h' }, el('h2', { textContent: tr('path.station.video') }), len),
      text(tr('video.full', { size: pixels({ w: filmSize()[0], h: filmSize()[1] }) })),
      el('label', { className: 'slide pace' }, el('span', { textContent: tr('video.speed') }), range, out),
      group(tr('video.copies'), !w.copies.length && last.length > 0 && flat(tr('video.copies.last', { what: listed(last.map(copyWord)) }), 'copies last', () => { wanted(tr('video.undo.copies'), x => { x.copies = last.map(({ overlay, ...c }) => ({ ...PLAIN, ...copyOf(c), ...(isPage(c) && { page: { ...c.page, title: '' } }), ...(overlay && !isBlank(laid) && { overlay }), x: .5, y: .5 })); active = 0; }); panel(); refresh(); }),
        presets, w.copies.map((c, i) => !used.has(i) && row(nameOfCopy(i), c.width, c.height, i, isGif(c) ? { gif: c.gif } : isPage(c) ? { page: c.page } : null)), flat(tr('video.otherSize'), 'copy own', () => addCopy({ width: 1600, height: 1200, ...PLAIN }))),
      group(s.editor ? tr('video.files.forEditor', { name: s.editor }) : tr('video.files.for'), el('div', { className: 'copy' + (active === 'files' && w.files ? ' on' : '') }, el('div', { className: 'line' }, el('label', { className: 'tick' },
        el('input', { type: 'checkbox', checked: !!w.files, data: { id: 'files' }, onchange: e => { const on = e.target.checked; wanted(tr('video.undo.files'), x => { x.files = on ? freshFiles() : null; active = on ? 'files' : x.copies.length ? 0 : null; }); panel(); refresh(); } }),
        el('span', { textContent: tr('video.files.all', { n }) }), room), el('span', { className: 'gap' }), w.files && active !== 'files' && flat(tr('video.show'), 'show files', () => openCopy('files'))), w.files && active === 'files' && el('div', { className: 'inside' }, within('files', filesRows))),
        !w.files && text(tr('video.files.one'), 'soft'))];
  },
};

// ---- somewhere else ----------------------------------------------------------------------------------------------------------------
const folderOf = to => to.replace(/[\\/][^\\/]*$/, '');
const exportCopy = attempt(async i => {
  await flush(); const how = copyOf(wants.copies[i]), to = tauri ? await shell('choose_export', { date: s.date, how, folder: mem.folder ?? null }) : prompt(tr('video.saveAs'), mem.folder || '');
  if (!to) return;
  keep('folder', folderOf(to)); await start('export', { date: s.date, how, to });
});
const exportFiles = attempt(async () => {
  await flush(); const how = copyOf(wants.files), to = tauri ? await shell('choose_pictures', { date: s.date, how, still: null, folder: mem.folder ?? null }) : prompt(tr('video.saveIn'), mem.folder || '');
  if (!to) return;
  keep('folder', to); await start('pictures', { date: s.date, how, to, still: null, replace: !!tauri }); // the system asked already whether what is there may be replaced
});
/** Something was saved somewhere else: where it is, and what one can do with it. */
function exported() {
  const show = attempt(() => shell('reveal', { date: s.date, what: 'exported' })), kind = work.exports;
  sheet(tr('video.saved'), [text(nameOf(work.export)), text(folderOf(work.export), 'soft path')], [[tr('base.close'), null], kind === 'video' || kind === 'page' ? [tr(kind === 'page' ? 'video.openPage' : 'page.play'), () => shell('open_video', { date: s.date, exported: true })] : kind === 'still' && s.editor && [tr('video.openIn', { name: s.editor }), () => shell('exported_in_editor')], [showIn, show, { className: 'pri' }]].filter(Boolean));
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
  const only = p => p && { ...PLAIN, width: p.width, height: p.height, zoom: p.zoom, x: p.x, y: p.y }, parts = [['whole', tr('video.whole')], ['seen', tr('video.one.seen'), seen()], ...wants.copies.map((c, k) => ['copy ' + k, tr('video.one.asCopy', { name: nameOfCopy(k) }), only(c)]), ['files', tr('video.one.asFiles'), only(wants.files?.part)]].filter(([v, , p]) => p || v === 'whole');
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
    name.textContent = `SunLapse ${s.date} ${f.clock.length === 6 ? f.clock : `No. ${f.clock}`} ${o.stage}.${KINDS_OF_FILE[fileKind(o)][3]}`; size.textContent = `${tr(oneBytes(o) < 1e6 ? 'video.one.size' : 'video.one.about', { size: pixels(oneSize(o)), bytes: bytes(oneBytes(o)) })}${s.video ? '' : ' ' + tr('video.one.noVideo')}`; box.checked = over();
    fillIn(logo, JSON.stringify([isDone(), how.mark?.file, mem.mark?.file]), () => isDone() && apart(ofLogo = [], markRows)); follow(); draw();
  };
  single = { how, change(f) { f(how); keep('one', { stage: like ? last.stage ?? 'sharpened' : how.stage, tiff: how.tiff, shown: how.shown, over: how.over, logo: !!how.mark, by: s.editor }); if (how.mark) keep('mark', copyOf(how.mark)); update(); } };
  const rows = apart(stay, () => kindRows(wanted, f => single.change(h => { const o = wanted(), was = isDone(), k = kind(); f(o); h.stage = o.stage; h.tiff = o.tiff; if (was && isDone()) h[k] = fileKind(o); }), 'one'));
  const pick = partRow('one part', parts, v => single.change(h => { h.part = v; })); pick.lastElementChild.value = how.part;
  const wait = isBusy() ? tr('video.one.wait') : '';
  const make = async (name, args) => { size.textContent = tr('video.one.moment'); try { await call(name, { date: s.date, how: wanted(), ...args }); await finished(); } catch (e) { update(); throw e; } };
  const open = async () => { await flush(); await make('still', { frame: f.name }); await shell('exported_in_editor'); };
  const save = async () => {
    await flush(); const to = tauri ? await shell('choose_pictures', { date: s.date, how: wanted(), still: f.name, folder: mem.folder ?? null }) : prompt(tr('video.saveAs'), mem.folder || ''); if (!to) return true;
    keep('folder', folderOf(to)); await make('pictures', { to, still: f.name, replace: !!tauri }); exported(); return true;
  };
  sheet(tr('video.one'), [el('div', { className: 'one' }, film, el('div', {}, name, size, rows, parts.length > 1 ? pick : text(tr('video.one.part'), 'soft'), logo, !isBlank(laid) && el('label', { className: 'tick', title: tr('video.one.laid.hint') }, box, tr('video.one.laid'))))], [[tr('video.one.cancel'), null], [tr('video.one.save'), save, { disabled: !!wait, title: wait, className: first('save') }], s.editor && [tr('video.openIn', { name: s.editor }), open, { disabled: !!wait, title: wait, className: first('open') }]].filter(Boolean), 'wide');
  update();
}

// ---- the panel Finished ------------------------------------------------------------------------------------------------------------
const showIn = tr('base.showIn.' + OS);
PANELS.done = {
  sign: () => [s.video, s.extras, s.disk, behind(), s.size.aligned, s.editor],
  make() {
    const v = s.video, x = s.extras, folder = nameOf(s.dir), z = s.size.aligned ?? s.size.now, n = s.frames.filter(f => f.in_video).length, act = (name, args) => attempt(() => shell(name, { date: s.date, ...args }));
    const block = (name, sub, tip, ...buttons) => el('div', { className: 'file' }, el('b', { textContent: name, title: tip ?? '' }), el('span', { className: 'soft', textContent: sub }), el('div', { className: 'pair' }, buttons));
    const extra = (file, name, sub, canOpen) => block(name, sub, file, el('button', { textContent: showIn, data: { id: 'show ' + name }, onclick: act('reveal_extra', { file }) }), canOpen && el('button', { textContent: tr('days.open'), data: { id: 'open ' + name }, onclick: act('open_extra', { file }) }));
    const links = [[tr('video.done.copy'), () => { active = null; station('video'); }], [s.editor ? tr('video.done.filesFor', { name: s.editor }) : tr('video.done.files'), () => { active = wants.files ? 'files' : null; station('video'); }], [s.editor ? tr('video.done.oneIn', { name: s.editor }) : tr('video.done.one'), () => oneFrame()], ...(s.overlay ? [[tr(s.overlay.body === 'sun' ? 'video.done.measureSun' : 'video.done.measure'), () => measure(true)]] : []), [tr('video.done.look'), () => station('look')], [tr('video.done.frames'), () => station('frames')]], free = freeable();
    return [head(tr('path.station.done'), behind() ? tr('video.done.behind') : tr('video.done.made', { time: when(v.at, true) })),
      block(`SunLapse ${s.date} full.mov`, `${pixels({ w: Math.floor(z.w / 2) * 2, h: Math.floor(z.h / 2) * 2 })}, ${count(n, 'frame')}, ${lengthOf(v.seconds)}, ${bytes(v.size)}`, s.dir, el('button', { className: behind() ? '' : 'pri', textContent: showIn, data: { id: 'show video' }, onclick: act('reveal', { what: 'video' }) }), el('button', { textContent: tr('video.done.player'), data: { id: 'open video' }, onclick: act('open_video', { exported: false }) })),
      x.copies.filter(c => c.file).map(c => extra(c.file, nameOf(c.file), `${isGif(c.how) ? c.pixels ? `GIF, ${sized(...c.pixels)}` : 'GIF' : isPage(c.how) ? `${tr('video.page')}, ${sized(c.how.width, c.how.height)}` : `${sizeName(c.how) ?? tr('video.ownSize')}, H.264`}${c.size ? `, ${bytes(c.size)}` : ''}${c.current ? '' : `. ${tr('video.done.copyAgain')}`}`, !isGif(c.how))),
      x.files?.folder && extra(x.files.folder, nameOf(x.files.folder), `${tr('video.done.count', { n: x.files.count, kind: fileKind(x.files.how).toUpperCase() })}, ${bytes(x.files.bytes)}${x.files.current ? '' : `. ${tr('video.done.filesAgain')}`}`),
      text(tr('video.done.folder', { folder }), 'soft where'),
      group(tr('video.done.on'), el('ul', { className: 'rows links' }, [...links, free > 1e6 && [tr('video.done.free', { bytes: bytes(free) }), freeSpace]].filter(Boolean).map(([t, f]) => el('li', {}, el('button', { className: 'flat', data: { id: 'to ' + t.slice(0, 9) }, onclick: f }, el('span', { textContent: t }), icon('right'))))))];
  },
};
/** The working files: everything but the finished pictures and the videos. */
const freeable = () => s.disk.stages.filter(d => d.stage !== 'finish').reduce((a, d) => a + d.bytes, 0);
function freeSpace() {
  const free = freeable(), rest = s.disk.stages.reduce((a, d) => a + d.bytes, 0) - free + s.disk.videos;
  if (isBusy()) return sheet(tr('video.free.busy'), [text(tr('video.free.busy.why'))]);
  sheet(tr('video.free.ask', { bytes: bytes(free) }), [rest > 1e6 && text(tr(s.video ? 'video.free.videosStay' : 'video.free.picturesStay', { all: bytes(free + rest), rest: bytes(rest) })), text(`${tr(rest > 1e6 ? 'video.free.rest' : 'video.free.these')} ${tr('video.free.again', { time: about(s.disk.again), bin: BIN })}`)],
    [[tr('video.free.keep'), null], [tr('video.free.go', { bytes: bytes(free), bin: BIN }), async () => { await change('drop', { stages: ['blink', 'align', 'calibrate'] }); edition++; refresh(); toast(tr('video.free.done', { bytes: bytes(free), bin: BIN })); }, { className: 'pri' }]]);
}
