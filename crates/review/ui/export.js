'use strict';
// The last, optional step: a copy of the finished video in another size, with a part of the picture, another speed and a logo.
const SIZES = [['Full HD', 1920, 1080], ['4K', 3840, 2160], ['Upright, for a phone', 1080, 1920], ['Upright, 4:5', 1080, 1350], ['Square', 1080, 1080]];
const even = n => clamp(Math.round(n / 2) * 2, 64, 8192);

/** The frame on a picture of this size: left, top, width, height. It stays on the picture, or in its middle where it is larger. The Rust side has the same. */
function cropOf(w, h) {
  const shape = out.width / out.height, cw = Math.min(w, h * shape) / out.zoom, ch = cw / shape, put = (mid, all, part) => part >= all ? (all - part) / 2 : clamp(mid * all - part / 2, 0, all - part);
  return [put(out.x, w, cw), put(out.y, h, ch), cw, ch];
}
const picSize = () => { const z = s.size.aligned || s.size.now; return [Math.floor(z.w / 2) * 2, Math.floor(z.h / 2) * 2]; };
/** The zoom at which the whole picture is in the frame. */
const wholeZoom = () => { const [w, h] = picSize(), a = out.width / out.height; return Math.min(w, h * a) / Math.max(w, h * a); };
/** Sets the zoom and makes the frame's middle what is really in it, so that a move begins from there. */
function cropTo(zoom, x = out.x, y = out.y) {
  edit('', o => {
    o.zoom = +clamp(zoom, wholeZoom(), 8).toFixed(4); [o.x, o.y] = [clamp(x, 0, 1), clamp(y, 0, 1)];
    const [w, h] = picSize(), [cx, cy, cw, ch] = cropOf(w, h); o.x = +((cx + cw / 2) / w).toFixed(5); o.y = +((cy + ch / 2) / h).toFixed(5);
  });
}
const cropBy = k => cropTo(out.zoom * k);

const crop = $('crop'), mark = $('mark'), grip = $('mark-size');
let framed = [0, 0, 1, 1];                                 // where the frame is in the view
function frame(x, y, w, h) {
  framed = [x, y, w, h]; Object.assign(crop.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  const m = out.mark; mark.hidden = grip.hidden = !m; if (!m) return;
  if (mark.dataset.file !== m.file) { mark.dataset.file = m.file; mark.src = `${tauri ? tauri.core.convertFileSrc('', 'frame') : '/frame/'}logo?${encodeURIComponent(m.file)}`; }
  const mw = m.size * w, mh = mark.naturalWidth ? mw * mark.naturalHeight / mark.naturalWidth : 0, edge = m.margin * w;
  const left = edge + (w - mw - 2 * edge) * m.x, top = edge + (h - mh - 2 * edge) * m.y, [gx, gy] = gripAt(m);
  Object.assign(mark.style, { width: mw + 'px', left: left + 'px', top: top + 'px', opacity: m.opacity });
  Object.assign(grip.style, { left: left + mw * gx - 11 + 'px', top: top + mh * gy - 11 + 'px' }); grip.classList.toggle('other', gx !== gy); grip.hidden = !mh;
}
/** The corner of the logo that changes its size: the one towards the middle, away from the frame's own corners. */
const gripAt = m => [m.x > .5 ? 0 : 1, m.y > .5 ? 0 : 1];
/** Changes the logo's size. What is at an edge or in the middle stays there; otherwise the corner opposite to the grip does. */
function logoTo(size, from = out.mark) {
  const [, , w, h] = framed, tall = mark.naturalHeight / mark.naturalWidth || 1, edge = from.margin * w, [gx, gy] = gripAt(from);
  size = clamp(size, .01, 1);
  const at = (k, all, was, now, far) => { const room = all - now - 2 * edge; if ([0, .5, 1].includes(k) || room < 1) return k; const start = edge + (all - was - 2 * edge) * k; return +clamp((start + (far ? 0 : was - now) - edge) / room, 0, 1).toFixed(4); };
  edit('', o => { o.mark.size = +size.toFixed(4); o.mark.x = at(from.x, w, from.size * w, size * w, gx); o.mark.y = at(from.y, h, from.size * w * tall, size * w * tall, gy); });
}
mark.onload = () => { markBad(''); if (s) paint(); };
mark.onerror = () => markBad('This picture is not there or could not be read. Choose it again, or remove it.');
function markBad(text) { mark.dataset.bad = text; const p = $('mark-bad'); if (p) { p.textContent = text; p.hidden = !text; } exportEnd(); }

crop.onpointerdown = e => {
  if (e.button || !drawn || e.pointerType === 'touch' && !e.isPrimary) return;
  e.preventDefault(); crop.focus({ preventScroll: true }); crop.setPointerCapture(e.pointerId);
  const corner = e.target.dataset.corner, onGrip = e.target === grip, onMark = e.target === mark, b = viewer.getBoundingClientRect(), [px, py, pw, ph] = place(drawn), [fx, fy, fw, fh] = framed, first = { ...out, mark: out.mark && { ...out.mark } };
  if (corner) {                                            // the opposite corner stays where it is
    const right = corner.includes('e'), low = corner.includes('s'), ax = right ? fx : fx + fw, ay = low ? fy : fy + fh, shape = fw / fh;
    crop.onpointermove = m => {
      const w = Math.max(20, right ? m.clientX - b.left - ax : ax - m.clientX + b.left, (low ? m.clientY - b.top - ay : ay - m.clientY + b.top) * shape), z = clamp(first.zoom * fw / w, wholeZoom(), 8), W = first.zoom * fw / z, H = W / shape;
      cropTo(z, (ax + (right ? W : -W) / 2 - px) / pw, (ay + (low ? H : -H) / 2 - py) / ph);
    };
  } else if (onGrip) {
    const m0 = first.mark, a = mark.getBoundingClientRect(), g = gripAt(m0), still = [m0.x, m0.y].map((k, i) => k === .5 ? .5 : 1 - g[i]);
    const wide = (at, start, all, i) => (at - start - all * still[i]) / (g[i] - still[i]);
    crop.onpointermove = m => logoTo(Math.max(wide(m.clientX, a.left, a.width, 0), wide(m.clientY, a.top, a.height, 1) * a.width / a.height) / fw, m0);
  } else if (onMark) {
    const m0 = first.mark, free = [fw - mark.offsetWidth - 2 * m0.margin * fw, fh - mark.offsetHeight - 2 * m0.margin * fw];
    const at = (from, moved, room) => { if (Math.abs(room) < 1) return from; const v = clamp(from + moved / room, 0, 1), near = [0, .5, 1].find(n => Math.abs(n - v) < .03); return +(near ?? v).toFixed(4); };
    crop.onpointermove = m => edit('', o => { o.mark.x = at(m0.x, m.clientX - e.clientX, free[0]); o.mark.y = at(m0.y, m.clientY - e.clientY, free[1]); });
  } else crop.onpointermove = m => cropTo(out.zoom, first.x + (m.clientX - e.clientX) / pw, first.y + (m.clientY - e.clientY) / ph);
};
crop.onpointerup = crop.onpointercancel = () => (crop.onpointermove = null);
crop.onkeydown = e => {
  const step = (e.shiftKey ? .05 : .005), go = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
  if (!go || e.metaKey || e.ctrlKey) return;
  e.preventDefault(); e.stopPropagation(); cropTo(out.zoom, out.x + go[0], out.y + go[1]);
};

function sizeRow() {
  const pick = el('select', { aria: { label: 'Usual sizes' }, data: { id: 'export size' }, onchange: e => { const z = SIZES[+e.target.value]; if (z) { edit('', o => { [, o.width, o.height] = z; }); cropTo(out.zoom); } } },
    ...SIZES.map(([name, w, h], i) => el('option', { value: i, textContent: `${name}, ${w} × ${h}` })), el('option', { value: 'own', textContent: 'Own size', disabled: true }));
  const box = (key, label) => {
    const b = el('input', { type: 'number', min: 64, max: 8192, step: 2, aria: { label }, data: { id: 'export ' + key } });
    b.onchange = () => { if (b.valueAsNumber > 0) { edit('', o => { o[key] = even(b.valueAsNumber); }); cropTo(out.zoom); } b.value = out[key]; };
    b.onkeydown = e => { if (e.key === 'Enter') { b.blur(); b.focus(); b.select(); } };
    syncs.push(() => { if (document.activeElement !== b) b.value = out[key]; }); return b;
  };
  const turn = el('button', { textContent: 'Turn', title: 'Upright instead of wide, or back', data: { id: 'export turn' }, onclick: () => { edit('', o => { [o.width, o.height] = [o.height, o.width]; }); cropTo(out.zoom); } });
  const note = el('p', { className: 'soft' });
  syncs.push(() => {
    const i = SIZES.findIndex(z => z[1] === out.width && z[2] === out.height); pick.value = i < 0 ? 'own' : i;
    const k = out.width / cropOf(...picSize())[2];
    note.textContent = k > 1.05 ? `The picture is made ${k.toFixed(1)} times larger than it was recorded, which does not add detail.` : k < .95 ? `The picture is made smaller, to ${Math.round(k * 100)} %.` : 'The picture keeps its size, pixel for pixel.';
    note.className = k > 2 ? 'amber' : 'soft';
  });
  return [pick, el('div', { className: 'wh' }, box('width', 'Width in pixels'), '×', box('height', 'Height in pixels'), el('span', { className: 'soft', textContent: 'pixels' }), turn), note];
}
const chooseMark = attempt(async () => {
  const file = tauri ? await shell('choose_logo') : prompt('Logo (PNG, JPEG or WebP)'); if (!file) return;
  edit('', o => { o.mark = { size: .15, margin: .02, x: 1, y: 1, opacity: 1, ...mem.mark, file }; }); keep('mark', plain(out.mark)); look();
});
function markRows() {
  const m = out.mark, last = mem.mark?.file;
  if (!m) return [el('div', { className: 'markfile' }, el('button', { textContent: 'Choose a picture…', data: { id: 'mark choose' }, onclick: chooseMark }),
    last && el('button', { className: 'flat cut', textContent: `Use ${nameOf(last)}`, title: last, data: { id: 'mark last' }, onclick: () => { edit('', o => { o.mark = { ...mem.mark }; }); look(); } })),
  el('p', { className: 'soft', textContent: 'Your logo or name over the video. A PNG keeps its transparent parts.' })];
  const spots = el('div', { className: 'spots', role: 'group', aria: { label: 'Where the logo goes' } }, ...['top', 'middle', 'bottom'].flatMap((a, y) => ['left', 'middle', 'right'].map((b, x) => {
    const n = el('button', { title: a === b ? 'In the middle' : `${big(a)} ${b}`, aria: { label: a === b ? 'In the middle' : `${big(a)} ${b}` }, data: { id: `spot ${x}${y}` }, onclick: () => edit('', o => { o.mark.x = x / 2; o.mark.y = y / 2; }) });
    syncs.push(() => n.setAttribute('aria-pressed', out.mark?.x === x / 2 && out.mark?.y === y / 2)); return n;
  })));
  const k = (label, key, more) => knob(label, 'Logo', o => o.mark && +(o.mark[key] * 100).toFixed(2), (o, v) => { o.mark[key] = +(v / 100).toFixed(4); }, { step: .5, digits: 1, ...more });
  return [el('div', { className: 'markfile' }, el('span', { className: 'cut', textContent: nameOf(m.file), title: m.file }), el('button', { className: 'flat', textContent: 'Change…', data: { id: 'mark choose' }, onclick: chooseMark }),
    cross('Remove the logo', () => { keep('mark', plain(out.mark)); edit('', o => { o.mark = null; }); markBad(''); look(); })),
  el('p', { id: 'mark-bad', className: 'amber', hidden: !mark.dataset.bad, textContent: mark.dataset.bad || '' }),
  el('div', { className: 'markplace' }, spots, el('div', {}, k('Size, %', 'size', { min: 1, max: 100, least: 1, most: 100, tip: 'Its width, compared with that of the video' }), k('Margin, %', 'margin', { max: 10, most: 50, step: .1, tip: 'The distance from the edge' }), k('Opacity, %', 'opacity', { min: 5, max: 100, least: 0, step: 1, digits: 0 }))),
  el('p', { className: 'soft', textContent: 'Drag the logo on the picture to move it. The blue dot or a pinch changes its size.' })];
}
const copySeconds = () => s.video.seconds * s.fps / speed();
const lasts = n => n < 9.95 ? n.toFixed(1) : Math.round(n);
function speedRow() {
  const note = el('p', { className: 'soft' });
  syncs.push(() => { speeds(); exportEnd(); note.textContent = `${s.video ? `The copy lasts ${lasts(copySeconds())} seconds. ` : ''}Press play to see it this fast.`; });
  return [knob('Frames/s', 'Speed', speed, (o, v) => { o.fps = v; }, { min: 1, max: 60, step: 1, tip: 'How many frames of the day are shown in one second' }), note];
}
function exportPanel() {
  all('#best button').forEach(b => b.remove()); $('revert-line').hidden = true;
  const sign = JSON.stringify([s.date, 'export', out.mark?.file, s.video?.at, s.size.aligned]);
  if (sign !== looked && !pressed) {
    looked = sign; syncs = []; editor = null; $('best').replaceChildren();
    refill($('knobs'),
      el('p', { className: 'soft lead', textContent: 'The full video is ready without this. Here you make a copy of it for showing it somewhere.' }),
      part('Size', null, ...sizeRow()),
      part('Part of the picture', null,
        knob('Zoom', 'Part of the picture', o => o.zoom, (o, v) => { o.zoom = Math.max(v, +wholeZoom().toFixed(4)); }, { min: .3, max: 4, least: .02, most: 8, tip: '1 fills the video with as much of the picture as possible' }),
        el('div', { className: 'wh' }, el('button', { textContent: 'Fill', title: 'As much of the picture as possible, without bars', data: { id: 'crop fill' }, onclick: () => cropTo(1) }), el('button', { textContent: 'Whole picture', title: 'All of it, with black bars where it does not reach', data: { id: 'crop whole' }, onclick: () => cropTo(wholeZoom()) }), el('button', { textContent: 'Center', data: { id: 'crop center' }, onclick: () => cropTo(out.zoom, .5, .5) })),
        el('p', { className: 'soft', textContent: 'Drag the frame on the picture to move it, or its corners to change its size.' })),
      part('Speed', null, ...speedRow()),
      part('Logo', null, ...markRows()));
  }
  sync(); exportEnd();
}
/** The end of the panel: what will be made, and what became of the last one. */
function exportEnd() {
  const box = $('export-end'); box.hidden = !exporting() || !s; if (box.hidden) return;
  const v = s.video, mine = work.export && work.date === s.date, busy = work.running, done = mine && !busy && !work.stopped && !work.error;
  const text = !v ? 'Make the video first. The copy is made from it.' : done ? `Saved as ${nameOf(work.export)}.` : mine && !busy && work.stopped ? 'Stopped. Nothing was saved.' : s.next.stale ? 'Your latest changes are not in the video yet, so they will not be in the copy.' : `${lasts(copySeconds())} seconds, H.264, plays everywhere.`;
  refill(box, el('p', { className: done ? '' : v && s.next.stale ? 'amber' : 'soft', textContent: text, title: done ? work.export : '' }),
    done && el('div', {}, el('button', { textContent: 'Play', data: { id: 'exported play' }, onclick: attempt(() => shell('open_video', { date: s.date, exported: true })) }), el('button', { textContent: MAC ? 'Show in Finder' : 'Show the file', data: { id: 'exported show' }, onclick: attempt(() => shell('reveal', { date: s.date, what: 'exported' })) })),
    el('button', { className: 'pri', textContent: mine && busy ? 'Exporting…' : 'Export…', disabled: !v || busy || !!(out.mark && mark.dataset.bad), title: busy && !mine ? 'Wait until the present work is done' : '', data: { id: 'export' }, onclick: exportNow }));
}
const exportNow = attempt(async () => {
  const how = plain(out), to = tauri ? await shell('choose_export', { date: s.date, width: how.width, height: how.height, folder: mem.folder ?? null }) : prompt('Save as', mem.folder || '');
  if (!to) return;
  keep('folder', to.replace(/[\\/][^\\/]*$/, '')); if (how.mark) keep('mark', how.mark);
  await start('export', { date: s.date, how, to });
});
