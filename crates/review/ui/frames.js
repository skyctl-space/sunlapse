'use strict';
// The frames of the day: the line under the picture, leaving out and taking back, and the panel Frames.
const BODIES = { sun: 'the Sun', moon: 'the Moon', planet: 'a planet' }, EDGE = { sun: 'The Sun’s edge', moon: 'The Moon’s edge', planet: 'The planet' };
const SORTS = { header: 'the time in the files', clock: 'the time in the names', name: 'the name', file: 'the date of the files' };
const GRADES = { soft: 'Soft', noisy: 'Grainy', patchy: 'Patches of different brightness', dim: 'Dimmer than the others', dark: 'Dark' };
const HINTS = { soft: 'Thin clouds or bad air. In the draft they show as a short blur.', dim: 'Often thin clouds. In the draft they show as a short flicker.' };
const cause = f => ({ bump: s.subject === 'planet' ? 'The planet had moved in the picture' : 'The mount had moved', dark: 'Too dark', dim: 'Clouds, much dimmer than the others', patchy: GRADES.patchy, 'no limb': `${EDGE[s.subject]} was not found`, 'too small': 'It would make the picture smaller' })[f.verdict.reason.split(':')[0]] ?? 'Other reasons';
/** The reasons are written for a log; this is the same one in a few words. The full text is in the tooltip. */
function brief(r) {
  const n = r.match(/([\d.]+) %/)?.[1], x = r.match(/noise ([\d.]+) times/)?.[1];
  if (/^bump/.test(r)) return `the picture is ${n} % larger without it`;
  if (/^too small/.test(r)) return `only ${r.match(/\d+ x \d+/)[0].replace('x', '×')} pixels`;
  if (/level .* median/.test(r)) return `${n} % of the usual light`;
  if (/sharpness .* median/.test(r)) return `${n} % of the usual sharpness`;
  if (x) return `${x} times the usual noise`;
  if (/^patchy|tiles|patchwork/.test(r)) return `tiles differ by ${n} %`;
  return r.replace(/^[^:]*: /, '');
}
const isMarked = f => f.verdict.keep && !f.verdict.by_user && !!f.grade && f.grade !== 'good';
const those = test => s.frames.flatMap((f, i) => test(f) ? [i] : []);
const problems = () => those(f => isMarked(f) || rejected(f));
const why = f => rejected(f) ? `${lower(cause(f))}, ${brief(f.verdict.reason)}` : !f.verdict.keep ? 'left out by you' : isMarked(f) ? `${lower(GRADES[f.grade] ?? f.grade)}, ${brief(f.note)}` : '';
/** By how much the picture could be larger without the frames that were left out since it was aligned, in percent. */
const gain = () => s.size.aligned && !s.next.field ? Math.max(0, Math.round(s.realign_gain * 100)) : 0;
const selected = () => { const a = Math.min(at, from ?? at), b = Math.max(at, from ?? at); return Array.from({ length: b - a + 1 }, (_, k) => a + k); };
/** Three frames to check a look on: of the sharpest, one in the middle, and the poorest that is kept. */
function samples() {
  const all = kept(), can = tab === 'stacks' ? all.filter(i => !s.frames[i].given) : all, by = (can.length ? can : all).sort((a, b) => s.frames[b].sharp - s.frames[a].sharp); // to try a way of stacking it takes a video
  const three = [by[0], by[by.length >> 1], by.at(-1)];
  return ['Sharpest', 'Typical', 'Poorest'].map((name, k) => [name, three[k]]).filter(([, i], k) => i != null && three.indexOf(i) === k);
}

// ---- deciding ------------------------------------------------------------------------------------------------------------------
const decide = attempt(async (frames, keep, fine) => {
  if (playing) play(false);
  const list = frames.filter(i => fine ? isMarked(s.frames[i]) : s.frames[i].verdict.keep !== keep);
  if (!list.length) return;
  const old = list.map(i => ({ frame: s.frames[i].name, verdict: s.frames[i].verdict })), first = s.frames[list[0]], before = sizeNow(), could = gain();
  await change('decide', { frames: old.map(o => o.frame), keep, ...(fine && { reason: 'fine' }) });
  const what = `${list.length === 1 ? time(first.clock) : count(list.length, word())} ${fine ? 'marked as fine' : keep ? 'taken back' : 'left out'}`, now = sizeNow(), k = now.w && before.w ? now.w * now.h / before.w / before.h : 1;
  did(what, async () => { await change('restore_verdicts', { verdicts: old }); at = Math.max(0, s.frames.findIndex(f => f.name === old[0].frame)); from = null; });
  if (list.length > 1) from = null;
  toast(what + (k < .995 ? `. The whole picture gets smaller, ${pixels(now)}` : k > 1.005 ? `. The whole picture gets larger, ${pixels(now)}` : gain() > could ? `. Aligned again, the picture would be ${gain()} % larger` : ''), true);
  refresh();
});
function leave() {
  if (playing) return play(false);                         // the eye is later than the video: stop first, then choose the frame
  const f = selected(); decide(f, !f.some(i => s.frames[i].verdict.keep));
}
const back = attempt(async () => { await flush(); const u = undo.at(-1); if (!u) return; toast(); await u.run(); undo.splice(undo.indexOf(u), 1); refresh(); });
/** Notes a step that can be taken back. What was told before it is over. */
function did(text, run) { undo.push({ text, run }); toast(); }
let fading = 0;
/** One line over the window for some seconds, with a way back (`true`) or something else to do: [words, what]. */
function toast(t, more) {
  clearTimeout(fading); $('toast').hidden = !t; if (!t) return;
  const b = $('toast').lastElementChild, [label, run] = more === true ? ['Undo', back] : more ?? ['Close', () => {}];
  $('toast').firstElementChild.textContent = t; b.textContent = label; b.onclick = () => { toast(); run(); };
  fading = setTimeout(() => toast(), 9000);
}
function nextOf(l, back) { if (l.length) go(back ? l.filter(i => i < at).at(-1) ?? l.at(-1) : l.find(i => i > at) ?? l[0]); }

// ---- below the picture ---------------------------------------------------------------------------------------------------------
const RATES = [[1, 'Full speed'], [.5, 'Half speed'], [.25, 'Quarter speed'], [.125, 'Very slow']];
function foot() {
  const f = s.frames[at], sel = selected(), n = sel.length, w = word(), done = tab === 'done', l = $('leave');
  $('clock').textContent = time(f.clock);
  let t = `${w} ${at + 1} of ${s.frames.length}`, color = 'soft';
  if (n > 1) [t, color] = [`${n} ${w}s selected, ${time(s.frames[sel[0]].clock)} to ${time(s.frames[sel.at(-1)].clock)}`, 'blue'];
  else if (done) t += f.in_video ? '' : ', not in this video';
  else if (!f.verdict.keep) [t, color] = [`${t}, left out`, 'coral'];
  else if (isMarked(f)) [t, color] = [`${t}, still in: ${why(f)}`, 'amber'];
  if (n === 1 && f.exposures > 1) t += `, ${f.exposures} exposures`;
  $('about-frame').textContent = t; $('about-frame').className = 'cut ' + color; $('about-frame').title = f.verdict.keep ? f.note || '' : f.verdict.reason;
  const some = sel.some(i => s.frames[i].verdict.keep);
  l.textContent = playing ? 'Stop here' : (some ? 'Leave out' : 'Take back') + (n > 1 ? ` ${n} ${w}s` : ''); l.classList.toggle('many', !playing && n > 1 && some);
  $('unselect').hidden = n < 2; $('problem').hidden = l.hidden = done; $('problem').disabled = !problems().length;
  $('undo').disabled = !undo.length; $('undo').title = undo.length ? `Undo: ${undo.at(-1).text} (${CMD}+Z)` : 'Nothing to undo';
  $('slow').textContent = RATES.find(r => r[0] === rate)[1];
  const c = $('time'); c.setAttribute('aria-valuemax', s.frames.length); c.setAttribute('aria-valuenow', at + 1); c.setAttribute('aria-valuetext', `${time(f.clock)}, ${t}`);
  timeline();
}
function timeline() {
  const c = $('time'), g = c.getContext('2d'), r = devicePixelRatio, w = c.clientWidth, h = c.clientHeight, n = s.frames.length; if (!w) return;
  if (c.width !== Math.round(w * r) || c.height !== Math.round(h * r)) { c.width = Math.round(w * r); c.height = Math.round(h * r); }
  g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, h);
  const d = w / n, low = h - 22, thin = d > 8 ? d - 2 : d > 3 ? d - 1 : d * .8;
  if (from !== null) { const a = selected(); g.fillStyle = '#3d5874'; g.fillRect(a[0] * d, 0, a.length * d, h); }
  g.font = `11px ${getComputedStyle(document.body).fontFamily}`; g.textBaseline = 'bottom';
  let hour = '', last = -99; const numbered = !!s.pictures?.numbered, ten = [5, 10, 20, 50, 100, 200, 500, 1000].find(k => k * d > 60) || 5000;
  s.frames.forEach((f, i) => {
    const x = i * d, part = numbered ? Math.floor((i + 1) / ten) : f.clock.slice(0, 2), marked = isMarked(f);
    if (part !== hour) {
      hour = part;
      if (x - last > 44 && x < w - 34) { g.fillStyle = '#ababab'; g.fillText(numbered ? i + 1 : `${f.clock.slice(0, 2)}:${f.clock.slice(2, 4)}`, x + 1, h); last = x; }
    }
    if (!f.verdict.keep) { g.fillStyle = '#f0705a'; g.fillRect(x, low + 2, Math.max(2, thin), 5); return; }
    const v = Math.max(3, Math.min(1, f.sharp) * (low - 14));
    g.fillStyle = marked ? '#f0c04a' : '#8f8f8f'; g.fillRect(x, low - v, thin, v);
    if (marked) { g.beginPath(); g.arc(x + thin / 2, 6, 2.4, 0, 7); g.fill(); }
  });
  for (const t of s.flips) {
    const i = s.frames.findIndex(f => f.clock === t); if (i < 0) continue;
    g.fillStyle = '#cfcfcf'; for (let y = 0; y < low; y += 6) g.fillRect(i * d, y, 1, 3);
    const note = 'turned from here', wide = g.measureText(note).width + 6, x = [i * d + 5, i * d - wide].find(x => x >= 0 && x + wide <= w && !s.frames.some((f, k) => isMarked(f) && (k + 1) * d > x - 4 && k * d < x + wide));
    if (x != null) g.fillText(note, x, 13);                // where no dot is
  }
  g.fillStyle = '#fff'; g.fillRect(clamp((at + .5) * d - 1, 0, w - 2), 0, 2, h - 14);
}
const strip = $('time'), hit = e => clamp(Math.floor((e.clientX - strip.getBoundingClientRect().left) / strip.clientWidth * s.frames.length), 0, s.frames.length - 1);
strip.onpointerdown = e => {                               // a drag moves through the day; with Shift it selects
  if (e.button || !s) return;
  strip.setPointerCapture(e.pointerId); if (playing) play(false);
  const start = hit(e), old = from ?? at;                  // Shift and a click: up to there. Shift and a drag: what was dragged over
  const move = m => { const i = hit(m); if (i === at && m !== e) return; at = i; const first = e.shiftKey ? (m === e ? old : start) : null; from = first === i ? null : first; toast(); refresh(); };
  move(e); strip.onpointermove = move;
};
strip.onpointerup = strip.onpointercancel = () => (strip.onpointermove = null);

// ---- the panel -------------------------------------------------------------------------------------------------------------------
const PANELS = {};                                         // for each station: what its content depends on, and how it is made
let syncs = [], editors = [], built = '', pressed = false;
const sync = () => syncs.forEach(f => f());
/** The panel is built again only when its parts are others; a value moves in the slider that is there. */
function panel() {
  const own = PANELS[measuring ? 'measure' : tab], none = !kept().length && !measuring && tab !== 'frames' && tab !== 'done', sign = JSON.stringify([s.date, tab, measuring, none || own.sign()]);
  if (sign !== built && !pressed) { built = sign; syncs = []; editors = []; refill($('panel'), none ? [head(STATION[tab]), text(`All ${word()}s are left out. Take back those that are good first.`), el('div', { className: 'pair' }, el('button', { textContent: 'Go to Frames', data: { id: 'to frames' }, onclick: () => station('frames') }))] : own.make()); }
  sync();
}
const head = (title, note) => el('div', { className: 'h' }, el('h2', { textContent: title }), note && el('span', { className: 'soft', textContent: note }));
const group = (title, ...kids) => el('section', { className: 'group' }, title && el('h3', {}, title), kids);
const flat = (textContent, id, onclick, more = {}) => el('button', { className: 'flat', textContent, onclick, ...more, data: { id, ...more.data } });
const isShut = id => !mem['open ' + id];
/** A heading that opens what belongs to it. It stays open if it is left open. */
function fold(id, title, cls, sum, make) {
  const shut = isShut(id), turn = () => { keep('open ' + id, shut || null); built = ''; panel(); };
  return el('section', { className: cls }, el('div', { className: 'name' }, el('button', { className: 'fold', data: { id: 'fold ' + id }, aria: { expanded: !shut }, onclick: turn }, icon('down'), el('span', { textContent: title }), shut && sum && el('span', { className: 'soft cut', textContent: sum }))), !shut && make());
}
/** Every single setting there is, for those who want it. */
const everything = (id, title, make) => fold('all ' + id, title, 'every', '', make);
/** A small picture that is fetched when it comes into view, and not before the draft is read: hundreds of them would keep it waiting. */
const eye = new IntersectionObserver(l => { for (const e of l) if (e.isIntersecting) fetchThumb(e.target); }, { root: $('panel'), rootMargin: '200px' }), late = new Set();
function fetchThumb(img) {
  const i = +img.dataset.frame, d = present(); if (!s?.frames[i]) return;
  if (kept().length && (!d || d.reading)) return late.add(img);
  eye.unobserve(img); img.onerror = () => { img.onerror = null; img.src = address(i, 'stack', '-', 'thumb'); };
  img.src = rejected(s.frames[i]) || !d?.ready.has(i) ? address(i, 'small', '-') : address(i, 'draft', d.id);
}
function lazy() { const l = [...late]; late.clear(); l.filter(i => i.isConnected).forEach(fetchThumb); }
const whole = new Set();                                   // the groups of which all pictures are shown
function thumbs(id, frames, some = 12) {
  const few = whole.has(id) || frames.length <= some ? frames : frames.slice(0, some - 1);
  syncs.push(() => all('.thumbs [data-frame]').forEach(b => b.setAttribute('aria-current', +b.dataset.frame === at)));
  return el('div', { className: 'thumbs' }, few.map(i => {
    const f = s.frames[i], t = `${time(f.clock)}: ${why(f)}`, img = el('img', { alt: '', decoding: 'async', data: { frame: i } }); eye.observe(img);
    return el('button', { title: t, aria: { label: `Show ${t}` }, data: { id: `f${i}`, frame: i }, onclick: () => go(i) }, img);
  }), few.length < frames.length && el('button', { className: 'rest', textContent: `+${frames.length - few.length}`, title: 'Show all of them', aria: { label: `Show all ${frames.length}` }, data: { id: 'all ' + id }, onclick: () => { whole.add(id); built = ''; panel(); } }));
}

PANELS.frames = {
  sign: () => [s.frames.map(f => +f.verdict.keep + +f.verdict.by_user * 2).join(''), s.size, s.realign_gain, s.field, s.colors, s.average, s.subject, s.pictures, s.skipped.length, s.videos && [s.videos.count, s.videos.how, s.videos.new, s.videos.came, s.videos.gone, s.videos.alone], s.next.field, s.new, isBusy(), isShut('all frames'), !s.video && freeable()],
  make() {
    const n = kept().length, out = those(rejected), mine = those(f => !f.verdict.keep && f.verdict.by_user), check = those(isMarked), w = word();
    const split = (l, name) => { const g = new Map(); for (const i of l) { const k = name(s.frames[i]); g.set(k, [...(g.get(k) ?? []), i]); } return [...g]; };
    return [head('Frames', `${n} of ${s.frames.length} go into the video`),
      s.new > 0 && el('div', { className: 'line' }, el('span', { textContent: thereAre(s) }), el('span', { className: 'gap' }), flat(s.new === 1 ? 'Take it in' : 'Take them in', 'take in', takeIn, { disabled: isBusy() })),
      otherVideos(),
      out.length > 0 && group(`Left out for you, ${out.length}`, split(out, cause).map(([name, l]) => el('div', { className: 'why' }, el('div', { className: 'line' }, el('span', { textContent: name }), el('span', { className: 'soft', textContent: l.length }), el('span', { className: 'gap' }), flat('Take back', 'back ' + name, () => decide(l, true), { aria: { label: `Take back: ${name}` } })), thumbs(name, l)))),
      mine.length > 0 && group(`Left out by you, ${mine.length}`, thumbs('mine', mine), el('div', { className: 'pair' }, el('button', { textContent: mine.length > 1 ? 'Take all back' : 'Take back', data: { id: 'back mine' }, onclick: () => decide(mine, true) }))),
      split(check, f => f.grade).map(([grade, l]) => group(`${GRADES[grade] ?? big(grade)}, but still in, ${l.length}`, text(HINTS[grade] ?? 'They look worse than the others. Play shows whether that disturbs.', 'soft'), thumbs(grade, l),
        el('div', { className: 'pair' }, el('button', { textContent: l.length > 1 ? 'Leave them out' : 'Leave it out', data: { id: 'out ' + grade }, onclick: () => decide(l, false) }), el('button', { textContent: l.length > 1 ? 'They are fine' : 'It is fine', title: 'They stay in the video and are not marked any more', data: { id: 'fine ' + grade }, onclick: () => decide(l, true, true) })))),
      !out.length && !mine.length && !check.length && text(`Every ${w} is in the video, and none looked worse than the others.`, 'soft'),
      group('What SunLapse worked out', workedOut(),
        gain() > 0 && [text(`Without the frames that are left out now, the picture could be ${gain()} % larger.`), el('div', { className: 'pair' }, el('button', { textContent: `Align again for ${gain()} % more picture`, title: `Makes every frame again, ${about(s.disk.again)}`, disabled: isBusy(), data: { id: 'realign' }, onclick: () => run('align') }))],
        flat('Correct something…', 'wrong', () => { if (isShut('all frames')) keep('open all frames', true); built = ''; panel(); $('panel').querySelector('.every')?.scrollIntoView({ block: 'start', behavior: calm.matches ? 'auto' : 'smooth' }); $('order-of').focus({ preventScroll: true }); })),
      everything('frames', 'All settings for frames', frameSettings)];
  },
};
/** What is different in the folder of the videos since it was read. */
function otherVideos() {
  const v = s.videos; if (!v?.new) return null;
  const alone = those(f => f.verdict.keep && v.alone.includes(f.name)), says = [v.came > 0 && `there ${v.came === 1 ? 'is' : 'are'} ${count(v.came, 'new video')}`, v.gone > 0 && `${count(v.gone, 'video')} ${v.gone === 1 ? 'is' : 'are'} not there any more`].filter(Boolean);
  return [says.length > 0 && [text(`${big(listed(says))}.`, 'amber'), el('div', { className: 'pair' }, el('button', { textContent: 'Read the folder again', title: 'Takes in the new videos, and leaves out what cannot be stacked. What you decided about the others stays', disabled: isBusy(), data: { id: 'reread' }, onclick: () => reread() }))],
    alone.length > 0 && [text(`The ${alone.length === 1 ? 'video of one frame is' : `videos of ${alone.length} frames are`} not there any more. ${alone.length === 1 ? 'Its stack stays' : 'Their stacks stay'} in the timelapse. If you recorded or cut them again under other names, leave these out.`, 'soft'), el('div', { className: 'pair' }, el('button', { textContent: alone.length === 1 ? 'Leave it out' : 'Leave them out', data: { id: 'out alone' }, onclick: () => decide(alone, false) }))]];
}
/** What was found out about the day by itself. */
function workedOut() {
  const c = s.colors, m = s.average?.minutes, far = c && Math.max(c.red, c.blue), most = Math.max(...s.frames.map(f => f.exposures)), flip = s.flips.map(short);
  const rows = [['Pictures of', BODIES[s.subject]], most > 1 && ['Exposures', `${most} in each round, put together into one picture`], ['Order', SORTS[s.pictures?.by ?? 'header']],
    flip.length > 0 && ['Turned', `all from ${listed(flip)} on, because the mount flipped`],
    s.field.turned >= 1 && ['Field', `the view turned by ${s.field.turned}° over the day, ${s.field.back ? 'every frame is turned back' : 'and stays as recorded'}`],
    m > 0 && ['Averaged', `with neighbors up to ${count(m, 'minute')} away, for less noise`],
    far >= .1 && ['Colors', c.joined ? 'laid on each other' : `up to ${far.toFixed(1)} pixels apart, as recorded`],
    sizeNow().w > 0 && ['Picture', `${pixels(sizeNow())}, what all frames share`], s.skipped.length > 0 && ['Not used', `${count(s.skipped.length, 'file')}, see All settings`]];
  return el('dl', { className: 'facts' }, rows.filter(Boolean).map(([a, b]) => [el('dt', { textContent: a }), el('dd', { textContent: b })]));
}

// ---- what can be corrected about a day --------------------------------------------------------------------------------------------
/** One decision for the whole day, with a way back. */
const settle = (f, words) => attempt(async (...a) => { if (playing) play(false); const [args, old, name] = f(...a), t = words(...a); await change(name, args); did(lower(t), () => change(name, old)); toast(t, true); refresh(); });
const setAverage = settle(minutes => [{ minutes }, { minutes: s.average.minutes }, 'average'], minutes => minutes ? `Every picture is averaged with those up to ${count(minutes, 'minute')} away` : 'Every picture stays alone');
const joinColors = settle(() => [{ on: !s.colors.joined }, { on: s.colors.joined }, 'colors'], () => s.colors.joined ? 'The colors stay as recorded' : 'Red and blue are laid on green');
const derotate = settle(() => [{ on: !s.field.back }, { on: s.field.back }, 'derotate'], () => s.field.back ? 'The frames stay as recorded' : 'Every frame is turned back');
const useWhole = settle(() => [{ on: !s.small.whole }, { on: s.small.whole }, 'whole'], () => s.small.whole ? `Only the part around ${BODIES[s.subject]} is used` : 'The whole pictures are used');
/** Reads the pictures again in another order, or as pictures of something else. */
const reorder = attempt(async () => {
  const p = s.pictures, v = $('order-minutes')?.valueAsNumber, by = $('order-by')?.value ?? p?.by, minutes = v > 0 ? v : null, of = $('order-of').value;
  if (by === p?.by && minutes === (p?.minutes ?? null) && of === s.subject) return;
  await start('order', { date: s.date, by: by === p?.can[0] ? null : by, minutes, ...(of !== s.subject && { subject: of }) });
});
function frameSettings() {
  const p = s.pictures, busy = isBusy(), m = s.average, c = s.colors, far = c && Math.max(c.red, c.blue) >= .1, wide = p?.whole && s.subject === 'sun', v = s.videos;
  const pick = (id, label, list, value, onchange) => el('label', { className: 'row' }, el('span', { textContent: label }), el('select', { id, disabled: busy, value, data: { id }, onchange }, list.map(([value, textContent]) => el('option', { value, textContent }))));
  const chosen = (row, value) => { row.lastElementChild.value = value; return row; }, minutes = [...new Set([0, 1, 2, 3, 5, m?.minutes ?? 0])].sort((a, b) => a - b);
  return [busy && text('While something is being made, this stays as it is.', 'soft'),
    p && chosen(pick('order-of', 'Pictures of', Object.entries(BODIES), s.subject, reorder), s.subject),
    p && chosen(pick('order-by', 'Sorted by', p.can.map(c => [c, SORTS[c]]), p.by, reorder), p.by),
    !p && el('div', { id: 'order-of', tabIndex: -1 }, text('SkyCtl tells what the pictures show and in which order they were made.', 'soft')),
    p?.numbered && text(`The pictures do not tell their times, so they are numbered.${wide && !p.minutes ? ' With a mount that stays level, tell how many minutes are between two of them: then the turning of the Sun can be taken back.' : ''}`, 'soft'),
    p?.numbered && wide && el('label', { className: 'row' }, el('span', { textContent: 'Minutes between two' }), el('input', { id: 'order-minutes', type: 'number', min: .01, max: 1440, step: 'any', placeholder: '?', value: p.minutes ?? '', disabled: busy, data: { id: 'order-minutes' }, onchange: reorder, onkeydown: e => { if (e.key === 'Enter') e.target.blur(); } })),
    m && [chosen(pick('average', 'Average with neighbors', minutes.map(n => [n, n ? `up to ${count(n, 'minute')} away` : 'no']), String(m.minutes), e => setAverage(+e.target.value)), String(m.minutes)), text('Averaged pictures have less noise, so they can be sharpened more. What changes within these minutes gets softer.', 'soft')],
    (s.field.turned >= 1 || s.field.back) && [text(s.field.can ? `The camera’s view turned by ${s.field.turned}° over the day, as with a mount that stays level. ${s.field.back ? 'Every frame is turned back.' : 'The frames stay as recorded.'}` : `The camera’s view turned by ${s.field.turned}° over the day. The frames stay as recorded, and what you measure on them follows.`), s.field.can && el('button', { textContent: s.field.back ? 'Let it turn, as recorded' : 'Turn every frame back', disabled: busy, data: { id: 'derotate' }, onclick: () => derotate() })],
    s.small && [text(`${`T${BODIES[s.subject].slice(1)}`} is small in these pictures of ${pixels(s.small.of)}. ${s.small.whole ? 'They are used as a whole, which takes much more time and space.' : 'Only the part around it is used, so it is larger in the video.'}`), el('button', { textContent: s.small.whole ? `Use only the part around ${BODIES[s.subject]}` : 'Use the whole pictures', disabled: busy, data: { id: 'whole' }, onclick: () => useWhole() })],
    far && [text(`The air pulled the colors apart: red lies ${c.red.toFixed(1)} and blue ${c.blue.toFixed(1)} pixels beside green. ${c.joined ? 'They are laid on each other in every frame.' : 'They stay as recorded.'}`), el('button', { textContent: c.joined ? 'Leave them as recorded' : 'Lay them on each other', disabled: busy, data: { id: 'join' }, onclick: () => joinColors() })],
    v && !v.new && restacking(v, busy),
    !s.video && freeable() > 1e6 && [text(`What was made of this day so far takes ${bytes(freeable())} on the disk.`), el('button', { textContent: `Free ${bytes(freeable())}…`, disabled: busy, data: { id: 'free' }, onclick: freeSpace })],
    s.skipped.length > 0 && el('div', { className: 'unused' }, el('h3', { textContent: `Files not used, ${s.skipped.length}` }), s.skipped.slice(0, 200).map(([name, reason]) => el('p', { title: `${name}: ${reason}` }, el('span', { className: 'cut', textContent: name }), el('span', { className: 'soft', textContent: reason }))))];
}
