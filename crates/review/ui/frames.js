'use strict';
// The frames of the day: the line under the picture, leaving out and taking back, and the panel Frames.
const BODIES = { sun: tr('frames.body.sun'), moon: tr('frames.body.moon'), planet: tr('frames.body.planet') }; // to stand alone, not in a sentence
const SORTS = { header: tr('frames.by.header'), clock: tr('frames.by.clock'), name: tr('frames.by.name'), file: tr('frames.by.file') };
const GRADES = { soft: tr('frames.grade.soft'), noisy: tr('frames.grade.noisy'), patchy: tr('frames.grade.patchy'), dim: tr('frames.grade.dim'), dark: tr('frames.grade.dark') };
const HINTS = { soft: tr('frames.hint.soft'), dim: tr('frames.hint.dim') };
const cause = f => ({ bump: tr(s.subject === 'planet' ? 'frames.cause.planetMoved' : 'frames.cause.bump'), dark: tr('frames.cause.dark'), dim: tr('frames.cause.dim'), patchy: GRADES.patchy, 'no limb': tr(`frames.edge.${s.subject}`), 'too small': tr('frames.cause.small') })[f.verdict.reason.split(':')[0]] ?? tr('frames.cause.other');
/** The reasons are written for a log; this is the same one in a few words. The full text is in the tooltip. */
function brief(r) {
  const here = x => x && num(+x, x.split('.')[1]?.length ?? 0), x = here(r.match(/([\d.]+) %/)?.[1]), noise = here(r.match(/noise ([\d.]+) times/)?.[1]);
  if (/^bump/.test(r)) return tr('frames.why.bump', { x });
  if (/^too small/.test(r)) return tr('frames.why.small', { size: r.match(/\d+ x \d+/)[0].replace('x', '×') });
  if (/level .* median/.test(r)) return tr('frames.why.light', { x });
  if (/sharpness .* median/.test(r)) return tr('frames.why.sharpness', { x });
  if (noise) return tr('frames.why.noise', { x: noise });
  if (/^patchy|tiles|patchwork/.test(r)) return tr('frames.why.tiles', { x });
  return fromRust(r.replace(/^[^:]*: /, ''));
}
const isMarked = f => f.verdict.keep && !f.verdict.by_user && !!f.grade && f.grade !== 'good';
const those = test => s.frames.flatMap((f, i) => test(f) ? [i] : []);
const problems = () => those(f => isMarked(f) || rejected(f));
const why = f => rejected(f) ? `${lower(cause(f))}, ${brief(f.verdict.reason)}` : !f.verdict.keep ? tr('frames.byYou') : isMarked(f) ? `${lower(GRADES[f.grade] ?? f.grade)}, ${brief(f.note)}` : '';
/** By how much the picture could be larger without the frames that were left out since it was aligned, in percent. */
const gain = () => s.size.aligned && !s.next.field ? Math.max(0, Math.round(s.realign_gain * 100)) : 0;
const selected = () => { const a = Math.min(at, from ?? at), b = Math.max(at, from ?? at); return Array.from({ length: b - a + 1 }, (_, k) => a + k); };
/** Three frames to check a look on: of the sharpest, one in the middle, and the poorest that is kept. */
function samples() {
  const all = kept(), can = tab === 'stacks' ? all.filter(i => !s.frames[i].given) : all, by = (can.length ? can : all).sort((a, b) => s.frames[b].sharp - s.frames[a].sharp); // to try a way of stacking it takes a video
  const three = [by[0], by[by.length >> 1], by.at(-1)];
  return ['sharpest', 'typical', 'poorest'].map((id, k) => [tr('frames.sample.' + id), three[k]]).filter(([, i], k) => i != null && three.indexOf(i) === k);
}

// ---- deciding ------------------------------------------------------------------------------------------------------------------
const decide = attempt(async (frames, keep, fine) => {
  if (playing) play(false);
  const list = frames.filter(i => fine ? isMarked(s.frames[i]) : s.frames[i].verdict.keep !== keep);
  if (!list.length) return;
  const old = list.map(i => ({ frame: s.frames[i].name, verdict: s.frames[i].verdict })), first = s.frames[list[0]], before = sizeNow(), could = gain();
  await change('decide', { frames: old.map(o => o.frame), keep, ...(fine && { reason: 'fine' }) });
  const what = tr(`frames.did.${fine ? 'fine' : keep ? 'back' : 'out'}.${list.length === 1 ? 'time' : word()}`, { time: time(first.clock), x: list.length }), now = sizeNow(), k = now.w && before.w ? now.w * now.h / before.w / before.h : 1;
  did(what, async () => { await change('restore_verdicts', { verdicts: old }); at = Math.max(0, s.frames.findIndex(f => f.name === old[0].frame)); from = null; });
  if (list.length > 1) from = null;
  toast(what + (k < .995 ? `. ${tr('frames.smaller', { size: pixels(now) })}` : k > 1.005 ? `. ${tr('frames.larger', { size: pixels(now) })}` : gain() > could ? `. ${tr('frames.couldGain', { x: gain() })}` : ''), true);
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
  const b = $('toast').lastElementChild, [label, run] = more === true ? [tr('page.undo'), back] : more ?? [tr('base.close'), () => {}];
  $('toast').firstElementChild.textContent = t; b.textContent = label; b.onclick = () => { toast(); run(); };
  fading = setTimeout(() => toast(), 9000);
}
function nextOf(l, back) { if (l.length) go(back ? l.filter(i => i < at).at(-1) ?? l.at(-1) : l.find(i => i > at) ?? l[0]); }

// ---- below the picture ---------------------------------------------------------------------------------------------------------
const RATES = [[1, tr('frames.rate.full')], [.5, tr('frames.rate.half')], [.25, tr('frames.rate.quarter')], [.125, tr('frames.rate.slow')]];
function foot() {
  const f = s.frames[at], sel = selected(), n = sel.length, w = word(), done = tab === 'done', l = $('leave');
  $('clock').textContent = time(f.clock);
  let t = tr(`frames.at.${w}`, { i: at + 1, all: s.frames.length }), color = 'soft';
  if (n > 1) [t, color] = [tr(`frames.selected.${w}`, { x: n, from: time(s.frames[sel[0]].clock), to: time(s.frames[sel.at(-1)].clock) }), 'blue'];
  else if (done) t += f.in_video ? '' : `, ${tr('frames.notInVideo')}`;
  else if (!f.verdict.keep) [t, color] = [`${t}, ${tr('frames.isOut')}`, 'coral'];
  else if (isMarked(f)) [t, color] = [`${t}, ${tr('frames.stillIn', { why: why(f) })}`, 'amber'];
  if (n === 1 && f.exposures > 1) t += `, ${tr('frames.exposures', { x: f.exposures })}`;
  $('about-frame').textContent = t; $('about-frame').className = 'cut ' + color; $('about-frame').title = fromRust(f.verdict.keep ? f.note || '' : f.verdict.reason);
  const some = sel.some(i => s.frames[i].verdict.keep);
  l.textContent = playing ? tr('frames.stopHere') : n > 1 ? tr(some ? `frames.leave.${w}` : `frames.takeBack.${w}`, { x: n }) : tr(some ? 'page.leave' : 'frames.takeBack'); l.classList.toggle('many', !playing && n > 1 && some);
  $('unselect').hidden = n < 2; $('problem').hidden = l.hidden = done; $('problem').disabled = !problems().length;
  $('undo').disabled = !undo.length; $('undo').title = undo.length ? tr('frames.undo', { what: undo.at(-1).text, cmd: CMD }) : tr('frames.noUndo');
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
    const note = tr('frames.turnedHere'), wide = g.measureText(note).width + 6, x = [i * d + 5, i * d - wide].find(x => x >= 0 && x + wide <= w && !s.frames.some((f, k) => isMarked(f) && (k + 1) * d > x - 4 && k * d < x + wide));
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
  if (sign !== built && !pressed) { built = sign; syncs = []; editors = []; refill($('panel'), none ? [head(STATION[tab]), text(tr(`frames.none.${word()}`)), el('div', { className: 'pair' }, el('button', { textContent: tr('frames.goTo'), data: { id: 'to frames' }, onclick: () => station('frames') }))] : own.make()); }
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
    const f = s.frames[i], p = { time: time(f.clock), why: why(f) }, img = el('img', { alt: '', decoding: 'async', data: { frame: i } }); eye.observe(img);
    return el('button', { title: tr('frames.thumb', p), aria: { label: tr('frames.showOne', p) }, data: { id: `f${i}`, frame: i }, onclick: () => go(i) }, img);
  }), few.length < frames.length && el('button', { className: 'rest', textContent: `+${frames.length - few.length}`, title: tr('frames.showAll'), aria: { label: tr('frames.showAllOf', { x: frames.length }) }, data: { id: 'all ' + id }, onclick: () => { whole.add(id); built = ''; panel(); } }));
}

PANELS.frames = {
  sign: () => [s.frames.map(f => +f.verdict.keep + +f.verdict.by_user * 2).join(''), s.size, s.realign_gain, s.field, s.colors, s.average, s.subject, s.pictures, s.skipped.length, s.videos && [s.videos.count, s.videos.how, s.videos.new, s.videos.came, s.videos.gone, s.videos.alone], s.next.field, s.new, isBusy(), isShut('all frames'), !s.video && freeable()],
  make() {
    const n = kept().length, out = those(rejected), mine = those(f => !f.verdict.keep && f.verdict.by_user), check = those(isMarked), w = word();
    const split = (l, name) => { const g = new Map(); for (const i of l) { const k = name(s.frames[i]); g.set(k, [...(g.get(k) ?? []), i]); } return [...g]; };
    return [head(STATION.frames, tr('frames.goIn', { n, all: s.frames.length })),
      s.new > 0 && el('div', { className: 'line' }, el('span', { textContent: thereAre(s) }), el('span', { className: 'gap' }), flat(tr('days.takeIn', { n: s.new }), 'take in', takeIn, { disabled: isBusy() })),
      otherVideos(),
      out.length > 0 && group(tr('frames.outForYou', { x: out.length }), split(out, cause).map(([name, l]) => el('div', { className: 'why' }, el('div', { className: 'line' }, el('span', { textContent: name }), el('span', { className: 'soft', textContent: l.length }), el('span', { className: 'gap' }), flat(tr('frames.takeBack'), 'back ' + name, () => decide(l, true), { aria: { label: tr('frames.takeBackAll', { what: name }) } })), thumbs(name, l)))),
      mine.length > 0 && group(tr('frames.outByYou', { x: mine.length }), thumbs('mine', mine), el('div', { className: 'pair' }, el('button', { textContent: tr(mine.length > 1 ? 'frames.takeAllBack' : 'frames.takeBack'), data: { id: 'back mine' }, onclick: () => decide(mine, true) }))),
      split(check, f => f.grade).map(([grade, l]) => group(tr('frames.but.' + (grade in GRADES ? grade : 'other'), { what: big(grade), x: l.length }), text(HINTS[grade] ?? tr('frames.hint.other'), 'soft'), thumbs(grade, l),
        el('div', { className: 'pair' }, el('button', { textContent: tr('frames.leaveOut', { n: l.length }), data: { id: 'out ' + grade }, onclick: () => decide(l, false) }), el('button', { textContent: tr('frames.fine', { n: l.length }), title: tr('frames.fineHint'), data: { id: 'fine ' + grade }, onclick: () => decide(l, true, true) })))),
      !out.length && !mine.length && !check.length && text(tr(`frames.allIn.${w}`), 'soft'),
      group(tr('frames.workedOut'), workedOut(),
        gain() > 0 && [text(tr('frames.gain', { x: gain() })), el('div', { className: 'pair' }, el('button', { textContent: tr('frames.realign', { x: gain() }), title: tr('frames.realignHint', { time: about(s.disk.again) }), disabled: isBusy(), data: { id: 'realign' }, onclick: () => run('align') }))],
        flat(tr('frames.correct'), 'wrong', () => { if (isShut('all frames')) keep('open all frames', true); built = ''; panel(); $('panel').querySelector('.every')?.scrollIntoView({ block: 'start', behavior: calm.matches ? 'auto' : 'smooth' }); $('order-of').focus({ preventScroll: true }); })),
      everything('frames', tr('frames.all'), frameSettings)];
  },
};
/** What is different in the folder of the videos since it was read. */
function otherVideos() {
  const v = s.videos; if (!v?.new) return null;
  const alone = those(f => f.verdict.keep && v.alone.includes(f.name)), { came, gone } = v;
  return [(came > 0 || gone > 0) && [text(!(gone > 0) ? tr('frames.came', { n: came }) : !(came > 0) ? tr('frames.gone', { n: gone }) : tr(came === 1 ? 'frames.cameGone.one' : 'frames.cameGone.more', { came, n: gone }), 'amber'), el('div', { className: 'pair' }, el('button', { textContent: tr('frames.reread'), title: tr('frames.rereadHint'), disabled: isBusy(), data: { id: 'reread' }, onclick: () => reread() }))],
    alone.length > 0 && [text(tr('frames.alone', { n: alone.length }), 'soft'), el('div', { className: 'pair' }, el('button', { textContent: tr('frames.leaveOut', { n: alone.length }), data: { id: 'out alone' }, onclick: () => decide(alone, false) }))]];
}
/** What was found out about the day by itself. */
function workedOut() {
  const c = s.colors, m = s.average?.minutes, far = c && Math.max(c.red, c.blue), most = Math.max(...s.frames.map(f => f.exposures)), flip = s.flips.map(short);
  const rows = [[tr('frames.of'), BODIES[s.subject]], most > 1 && [tr('frames.fact.exposures'), tr('frames.fact.exposures.is', { x: most })], [tr('frames.fact.order'), SORTS[s.pictures?.by ?? 'header']],
    flip.length > 0 && [tr('frames.fact.turned'), tr('frames.fact.turned.is', { times: listed(flip) })],
    s.field.turned >= 1 && [tr('frames.fact.field'), tr(s.field.back ? 'frames.fact.field.back' : 'frames.fact.field.stays', { x: s.field.turned })],
    m > 0 && [tr('frames.fact.averaged'), tr('frames.fact.averaged.is', { n: m })],
    far >= .1 && [tr('frames.fact.colors'), c.joined ? tr('frames.fact.colors.joined') : tr('frames.fact.colors.apart', { x: num(far, 1) })],
    sizeNow().w > 0 && [tr('frames.fact.picture'), tr('frames.fact.picture.is', { size: pixels(sizeNow()) })], s.skipped.length > 0 && [tr('frames.fact.skipped'), tr('frames.fact.skipped.is', { n: s.skipped.length })]];
  return el('dl', { className: 'facts' }, rows.filter(Boolean).map(([a, b]) => [el('dt', { textContent: a }), el('dd', { textContent: b })]));
}

// ---- what can be corrected about a day --------------------------------------------------------------------------------------------
/** One decision for the whole day, with a way back. */
const settle = (f, words) => attempt(async (...a) => { if (playing) play(false); const [args, old, name] = f(...a), t = words(...a); await change(name, args); did(lower(t), () => change(name, old)); toast(t, true); refresh(); });
const setAverage = settle(minutes => [{ minutes }, { minutes: s.average.minutes }, 'average'], minutes => minutes ? tr('frames.average.done', { n: minutes }) : tr('frames.average.off'));
const joinColors = settle(() => [{ on: !s.colors.joined }, { on: s.colors.joined }, 'colors'], () => tr(s.colors.joined ? 'frames.colors.off' : 'frames.colors.done'));
const derotate = settle(() => [{ on: !s.field.back }, { on: s.field.back }, 'derotate'], () => tr(s.field.back ? 'frames.field.off' : 'frames.field.done'));
const useWhole = settle(() => [{ on: !s.small.whole }, { on: s.small.whole }, 'whole'], () => s.small.whole ? tr(`frames.part.done.${s.subject}`) : tr('frames.whole.done'));
/** Reads the pictures again in another order, or as pictures of something else. */
const reorder = attempt(async () => {
  const p = s.pictures, v = $('order-minutes')?.valueAsNumber, by = $('order-by')?.value ?? p?.by, minutes = v > 0 ? v : null, of = $('order-of').value;
  if (by === p?.by && minutes === (p?.minutes ?? null) && of === s.subject) return;
  await start('order', { date: s.date, by: by === p?.can[0] ? null : by, minutes, ...(of !== s.subject && { subject: of }) });
});
/** How the field turned, and what is done about it. It is always there, so that nobody has to look for it; where there is no choice, it says why. */
function fieldRotation(busy) {
  const f = s.field, sun = s.subject === 'sun', can = sun && f.found && f.can, x = f.turned, little = x < 1;
  const says = !sun ? `frames.field.only.${s.subject}` : !f.found ? f.lacks ? 'frames.field.unknown' : 'frames.field.nothing' : f.back ? little ? 'frames.field.littleBack' : 'frames.field.isBack' : little ? 'frames.field.little' : can ? 'frames.field.stays' : 'frames.field.cannot';
  const box = el('select', { disabled: busy || !can, data: { id: 'derotate' }, onchange: () => derotate() }, [['off', tr('frames.field.let')], ['on', tr('frames.field.go')]].map(([value, textContent]) => el('option', { value, textContent })));
  box.value = f.back ? 'on' : 'off';
  return [el('label', { className: 'row' }, el('span', { textContent: tr('frames.field') }), box), text(tr(says, { x }), 'soft'),
    says === 'frames.field.unknown' && el('button', { textContent: tr('frames.field.look'), disabled: busy, data: { id: 'field' }, onclick: attempt(() => start('field', { date: s.date })) })];
}
function frameSettings() {
  const p = s.pictures, busy = isBusy(), m = s.average, c = s.colors, far = c && Math.max(c.red, c.blue) >= .1, wide = p?.whole && s.subject === 'sun', v = s.videos;
  const pick = (id, label, list, value, onchange) => el('label', { className: 'row' }, el('span', { textContent: label }), el('select', { id, disabled: busy, value, data: { id }, onchange }, list.map(([value, textContent]) => el('option', { value, textContent }))));
  const chosen = (row, value) => { row.lastElementChild.value = value; return row; }, minutes = [...new Set([0, 1, 2, 3, 5, m?.minutes ?? 0])].sort((a, b) => a - b);
  return [busy && text(tr('frames.busy'), 'soft'),
    p && chosen(pick('order-of', tr('frames.of'), Object.entries(BODIES), s.subject, reorder), s.subject),
    p && chosen(pick('order-by', tr('frames.sortedBy'), p.can.map(c => [c, SORTS[c]]), p.by, reorder), p.by),
    !p && el('div', { id: 'order-of', tabIndex: -1 }, text(tr('frames.bySkyctl'), 'soft')),
    p?.numbered && text([tr('frames.numbered'), wide && !p.minutes && tr('frames.numbered.level')].filter(Boolean).join(' '), 'soft'),
    p?.numbered && wide && el('label', { className: 'row' }, el('span', { textContent: tr('frames.minutes') }), el('input', { id: 'order-minutes', type: 'number', min: .01, max: 1440, step: 'any', placeholder: '?', value: p.minutes ?? '', disabled: busy, data: { id: 'order-minutes' }, onchange: reorder, onkeydown: e => { if (e.key === 'Enter') e.target.blur(); } })),
    m && [chosen(pick('average', tr('frames.average'), minutes.map(n => [n, n ? tr('frames.average.upTo', { n }) : tr('frames.average.no')]), String(m.minutes), e => setAverage(+e.target.value)), String(m.minutes)), text(tr('frames.average.what'), 'soft')],
    fieldRotation(busy),
    s.small && [text(`${tr(`frames.small.${s.subject}`, { size: pixels(s.small.of) })} ${tr(s.small.whole ? 'frames.whole.is' : 'frames.part.is')}`), el('button', { textContent: s.small.whole ? tr(`frames.part.go.${s.subject}`) : tr('frames.whole.go'), disabled: busy, data: { id: 'whole' }, onclick: () => useWhole() })],
    far && [text(`${tr('frames.colors.apart', { red: num(c.red, 1), blue: num(c.blue, 1) })} ${tr(c.joined ? 'frames.colors.joined' : 'frames.colors.stay')}`), el('button', { textContent: tr(c.joined ? 'frames.colors.leave' : 'frames.colors.go'), disabled: busy, data: { id: 'join' }, onclick: () => joinColors() })],
    v && !v.new && restacking(v, busy),
    !s.video && freeable() > 1e6 && [text(tr('frames.disk', { bytes: bytes(freeable()) })), el('button', { textContent: tr('frames.free', { bytes: bytes(freeable()) }), disabled: busy, data: { id: 'free' }, onclick: freeSpace })],
    s.skipped.length > 0 && el('div', { className: 'unused' }, el('h3', { textContent: tr('frames.skipped', { x: s.skipped.length }) }), s.skipped.slice(0, 200).map(([name, reason]) => el('p', { title: name + COLON + fromRust(reason) }, el('span', { className: 'cut', textContent: name }), el('span', { className: 'soft', textContent: fromRust(reason) }))))];
}
