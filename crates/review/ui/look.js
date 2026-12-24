'use strict';
// The panel Look: looks to start with, five sliders, earlier looks, and behind them every single setting.
const SLIDERS = [['detail', 'Detail', -100, 100, 'How much is sharpened'], ['grain', 'Less grain', 0, 100, 'Averages places that look the same, before anything is sharpened'], ['bright', 'Brightness', -100, 100, ''], ['prom', 'Prominences', -100, 100, 'What is outside the disc, on its own'], ['sat', 'Color', 0, 200, 'How strong the colors are']];
const signed = (id, v) => id === 'sat' ? `${v} %` : v > 0 && id !== 'grain' ? `+${v}` : String(v);
let looks = [], tiles = '';                                // the looks to start with, and for which day and frame their pictures were made
const pictureOfLook = new Map();                           // by the look's id
/** The looks to start with, each with a small picture of the typical frame of this day. */
const loadLooks = latest(async () => {
  const date = s?.date, typical = samples().find(x => x[0] === 'Typical')?.[1] ?? kept()[0]; if (!date || typical == null) return;
  const sign = JSON.stringify([date, s.frames[typical].name, s.pixinsight, saved.color.pixinsight, s.subject]); if (sign === tiles) return;
  const list = await call('starts', { date }); if (s?.date !== date) return;
  tiles = sign; looks = exact(list); pictureOfLook.clear(); built = ''; if (tab === 'look') panel();
  let frame = -1;                                          // while the draft is still reading, one near to it
  while (frame < 0) { if (s?.date !== date) return; frame = read.has(typical) ? typical : nearest(present(), typical); if (frame < 0) await sleep(100); }
  for (const l of looks) {
    const b = await tried(frame, 'processed', l).catch(() => null); if (s?.date !== date) return;
    if (b) pictureOfLook.set(l.id, b); paintTiles();
  }
});
/** A small picture of a frame with these adjustments. */
async function tried(i, show, l, how) {
  const v = await call('live', { date: s.date, frame: s.frames[i].name, show, sharpening: l.sharpening, color: l.color, ...(how ? { how } : { small: true }) }), r = await fetch(address(i, 'live', v.id));
  if (!r.ok) throw await r.text(); return createImageBitmap(await r.blob());
}
/** Draws the picture into a tile as large as it goes, the top of a disc rather than its middle. */
function cover(c, b, low = .3) {
  const r = devicePixelRatio, w = c.width = Math.round(c.clientWidth * r), h = c.height = Math.round(c.clientHeight * r); if (!w || !b?.width) return;
  const k = Math.max(w / b.width, h / b.height), W = b.width * k, H = b.height * k; c.getContext('2d').drawImage(b, (w - W) / 2, (h - H) * low, W, H);
}
/** Where a planet is in its picture, which is mostly sky: left, top, width and height in pixels of it. */
const bodies = new WeakMap();
function bodyIn(b) {
  if (!bodies.has(b)) {
    const w = 96, h = Math.max(1, Math.round(w * b.height / b.width)), c = el('canvas', { width: w, height: h }), g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(b, 0, 0, w, h);
    const d = g.getImageData(0, 0, w, h).data, light = Array.from({ length: w * h }, (_, i) => Math.max(d[4 * i], d[4 * i + 1], d[4 * i + 2])), top = Math.max(...light), at = light.flatMap((v, i) => v > .3 * top ? [i] : []), xs = at.map(i => i % w), ys = at.map(i => Math.floor(i / w));
    const [x, y] = [Math.min(...xs), Math.min(...ys)], k = b.width / w; bodies.set(b, [x * k, y * k, (Math.max(...xs) + 1 - x) * k, (Math.max(...ys) + 1 - y) * k]);
  }
  return bodies.get(b);
}
/** Draws a planet into a tile as large as it goes. */
function closeUp(c, b) {
  const r = devicePixelRatio, w = c.width = Math.round(c.clientWidth * r), h = c.height = Math.round(c.clientHeight * r); if (!w || !b?.width) return;
  const [x, y, bw, bh] = bodyIn(b), k = Math.min(.86 * w / bw, .86 * h / bh, 3 * r); c.getContext('2d').drawImage(b, w / 2 - (x + bw / 2) * k, h / 2 - (y + bh / 2) * k, b.width * k, b.height * k);
}
function paintTiles() { for (const c of all('canvas[data-look]')) { const b = pictureOfLook.get(c.dataset.look); if (b) (s.subject === 'planet' ? closeUp : cover)(c, b); } }

const isMiddle = d => !d || same({ ...MIDDLE, ...d }, MIDDLE);
const nameOfLook = l => l.start?.id === 'own' || !l.start ? 'Own settings' : looks.find(x => x.id === l.start.id)?.name ?? s.start?.name ?? 'Own settings';
const lookSays = () => { const n = unsaved ? nameOfLook(look) : s.start?.name ?? 'Own settings'; return isMiddle(look.start?.dials) ? n : `${n}, changed`; };
const takeLook = attempt(async l => {
  if (playing) play(false);
  await flush(); const base = { sharpening: l.sharpening, color: l.color }, start = { id: l.id, base, dials: { ...MIDDLE } }, old = lookArgs(saved);
  if (l.id === saved.start?.id && isMiddle(saved.start.dials)) return;
  wish = ''; showing = 'processed'; compare = 'new';
  Object.assign(look, exact({ ...base, start })); unsaved = true; words = `the look “${l.name}”`; sync(); nudge(); // at once, then saved
  await save(); if (same(old, lookArgs(saved))) refresh();
});
const backToStart = () => { look.start.dials = { ...MIDDLE }; dialing = true; touched('the sliders'); };
/** The looks a video of this day was made with, the latest first, and the present one if none had it. */
function earlier() {
  const now = [s.looks.sharpening.now, s.looks.color.now], film = [s.looks.sharpening.video, s.looks.color.video], is = (e, n) => e.sharpening === n[0] && e.color === n[1], list = [...(s.looks.earlier ?? [])].reverse(); if (!list.length) return null;
  const on = list.find(e => is(e, now));
  return group('Earlier looks', el('ul', { className: 'rows' },
    !on && el('li', {}, el('b', { textContent: list[0].number + 1 }), el('span', { className: 'cut' }, `now, ${lookSays()}`), el('span', { className: 'soft', textContent: 'on the screen' })),
    list.map(e => el('li', {}, el('b', { textContent: e.number }), el('span', { className: 'cut', textContent: e.name, title: e.name }), el('span', { className: 'soft', textContent: is(e, film) ? 'in the video' : when(e.at) }),
      e === on ? el('span', { className: 'soft', textContent: 'on the screen' }) : flat('Take it', 'take ' + e.number, () => newLook('use', { sharpening: e.sharpening, color: e.color }, `look ${e.number}`), { aria: { label: `Take look ${e.number}` } })))));
}
const filmStands = () => s.looks.sharpening.video != null && s.looks.color.video != null;
const partsOpen = () => ['Noise', 'Deconvolution', 'Wavelets', 'Unsharp masks', 'Tone curve', 'Outside the disc', 'Brightness before sharpening', 'White balance', 'Color curves', 'Local contrast'].map(isShut);

PANELS.look = {
  // a value moves in the slider that is there; what is folded is made again when it says something else
  sign() {
    const d = look.sharpening, c = look.color, open = !isShut('all look');
    return [s.subject, s.colored, s.hdr, s.pixinsight, s.start?.can, looks.map(l => l.id), s.looks.earlier?.length, s.looks.sharpening.now, s.looks.color.now, s.video?.at, look.start?.id, painter(), c.pixinsight, s.looks.color.process, shown, samples(), new Date().toDateString(), open && [partsOpen(), channel, d.masks.map(m => !!m.adaptive), !!d.normalize, !!d.outside, d.wavelets?.layers.length, d.dark > 0, c.contrast.length, [d.tone, c[channel]].map(t => t.gamma != null), s.looks.sharpening.versions.length, s.looks.color.versions.length]];
  },
  make() {
    loadLooks();
    const can = s.start?.can ?? [], two = s.hdr && can.includes('prom'), list = two ? [SLIDERS[3], ...SLIDERS.filter(x => x[0] !== 'prom')] : SLIDERS, w = painter();
    syncs.push(paintTiles);
    return [head('Look', 'one for all frames'),
      el('div', { className: 'looks', role: 'group', aria: { label: 'Start with a look' } }, looks.map(l => {
        const b = el('button', { data: { id: 'look ' + l.id }, onclick: () => takeLook(l) }, el('canvas', { data: { look: l.id } }), el('span', { textContent: l.name }));
        syncs.push(() => b.setAttribute('aria-pressed', look.start?.id === l.id && (painter() !== '') === !!l.color.pixinsight)); return b;
      })),
      w ? processPart() : s.pixinsight && !looks.some(l => l.id === 'pixinsight') && flat('Color it with your own PixInsight process…', 'own process', () => paintWith('alone')),
      list.filter(([id]) => can.includes(id)).map(([id, name, min, max, tip]) => {
        const range = el('input', { type: 'range', min, max, step: 1, aria: { label: name }, data: { id: 'dial ' + id } }), out = el('output');
        range.oninput = () => dial(id, +range.value, lower(name)); range.ondblclick = () => dial(id, MIDDLE[id], lower(name));
        syncs.push(() => { const v = look.start?.dials?.[id] ?? MIDDLE[id]; range.value = v; range.style.setProperty('--at', (v - min) / (max - min)); out.textContent = signed(id, v); });
        return [el('label', { className: 'slide', title: `${tip}${tip ? '. ' : ''}A double click brings back the middle` }, el('span', { textContent: name }), range, out),
          id === 'prom' && text(two ? 'From the long exposure. The disc stays as it is.' : 'With one exposure they get grainy when they get much brighter.', 'soft under')];
      }),
      backs(),
      group('Check it on', el('div', { className: 'three' }, samples().map(([name, i]) => {
        const b = el('button', { title: 'Shows this frame (S goes through them)', data: { id: 'check ' + name }, onclick: () => go(i) }, el('b', { textContent: name }), el('span', { textContent: short(s.frames[i].clock) }));
        syncs.push(() => b.setAttribute('aria-pressed', at === i && !playing)); return b;
      }))),
      earlier(),
      everything('look', 'All settings for the look', () => [
        painters(), el('h3', { textContent: 'Sharpening' }), versions('sharpening'), within('sharpening', () => sharpeningParts(look.sharpening)),
        el('h3', { textContent: 'Color' }), versions('color'), w === 'alone' ? text('Your process icon makes the color.', 'soft') : within('color', () => colorParts(look.color))])];
  },
};
/** Two ways back: to the look one began with, and to the one the video has. */
function backs() {
  const a = flat('Back to the start of this look', 'to start', backToStart), b = flat('Back to the look of the video', 'to video', () => newLook('use', { sharpening: s.looks.sharpening.video, color: s.looks.color.video }, 'the look of the video'));
  syncs.push(() => { a.hidden = isMiddle(look.start?.dials); b.hidden = !filmStands() || !differs(); });
  return el('div', { className: 'backs' }, a, b);
}
