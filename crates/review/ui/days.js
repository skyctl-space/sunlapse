'use strict';
// The list of days, the first start, and opening a day.
let days = null, conf = null, trouble = '';                // the list, the settings, and why the list could not be read
let opening = null;                                        // a day that is not there yet: {date, reads: whether its pictures are read for the first time, videos, back}
const span = d => d.from && d.to ? (a => a[0] === a[1] ? a[0] : tr('days.span', { from: a[0], to: a[1] }))([d.from, d.to].map(short)) : ''; // a single picture has only one time
/** The name of a day where it tells more than the date and what it shows: that of a folder, or with a second camera. */
const ownName = d => [d.day, d.title, `${d.day} ${d.title}`].includes(d.date) ? '' : d.date;
/** Whether it was recorded on its date. For a folder without times that is only a guess. */
const isDated = d => isDate(d.day) && !!(d.from || d.kind === 'skyctl' || !ownName(d));
/** What a day shows. A planet has its own name, everything else comes in one of these words from the Rust side. */
const titleOf = d => hasWords('title.' + d.title) ? tr('title.' + d.title) : d.title;
/** What tells one day from all others: what it shows, its date, and its own name. */
const tells = d => [titleOf(d), isDated(d) && day(d.day), ownName(d)].filter(Boolean);
/** A day in a sentence: its date, and what it shows if something else was recorded then, too. */
function theDay(name, brief) {
  const d = days?.find(d => d.date === name), on = brief ? shortDay : day; if (!d || ownName(d)) return isDate(name) ? on(name) : name;
  if (!days.some(o => o !== d && o.day === d.day)) return on(d.day);
  if (brief) return d.day === s?.day ? titleOf(d) : `${titleOf(d)} ${on(d.day)}`;
  return hasWords(`days.of.${d.title}`) ? tr(`days.of.${d.title}`, { day: on(d.day) }) : tr('days.of', { what: titleOf(d), day: on(d.day) });
}

// ---- the list ---------------------------------------------------------------------------------------------------------------------
const loadDays = latest(async () => {
  conf = await call('settings').catch(e => { fail(e); return conf; }); trouble = '';
  try { days = conf?.sessions.state === 'offline' ? [] : await call('days'); } catch (e) { days = []; trouble = wordsOf(e); }
  if (!s && !opening) { home(); guide(); }
});
const pictureCount = d => [d.kind === 'skyctl' ? tr('days.fromSkyctl', { n: d.stacks }) : d.from ? count(d.stacks, d.kind === 'videos' ? 'video' : 'picture') : tr(d.kind === 'videos' ? 'days.videosNoTimes' : 'days.noTimes', { n: d.stacks }), d.exposures > 1 && tr(d.exposures === 2 ? 'days.twoExposures' : 'days.exposures', { x: d.exposures })].filter(Boolean).join(', ');
/** The pictures that came since a day was read. */
const areVideos = d => d.videos || d.kind === 'videos', newOnes = d => count(d.new, areVideos(d) ? 'newVideo' : 'newPicture');
const thereAre = d => tr(areVideos(d) ? 'days.thereAreVideos' : 'days.thereAre', { n: d.new });
const madeNow = d => isBusy() && !work.trying && !work.export && !work.opening && work.date === d.date;
function stateOf(d) {
  if (madeNow(d)) { const sum = work.plan.reduce((a, x) => a + x.seconds, 0), part = sum ? work.plan.reduce((a, x) => a + x.seconds * x.part, 0) / sum : 0; return tr('days.beingMade', { x: Math.round(part * 100) }); }
  if (d.new) return newOnes(d);
  return ['new', 'draft', 'changed', 'done'].includes(d.state) ? tr('days.state.' + d.state, { time: lengthOf(d.seconds ?? 0) }) : '';
}
function home() {
  const c = conf, fresh = days?.find(d => d.state === 'new' || d.new), busy = isBusy(), box = $('list');
  if (days) fillIn(box, JSON.stringify([days, busy, trouble, c?.sessions, c?.ffmpeg.state, c?.usual]), () => {
    const more = el('button', { textContent: tr('days.settings'), data: { id: 'to settings' }, onclick: () => settings() });
    if (c?.sessions.state === 'offline') return el('div', { className: 'hello' }, el('h2', { textContent: tr('days.offline') }), el('p', { className: 'path', textContent: tr('days.offlineWhy', { path: c.sessions.path }) }), el('div', { className: 'pair' }, el('button', { className: 'pri', textContent: tr('days.lookAgain'), data: { id: 'again' }, onclick: () => loadDays() }), more));
    if (trouble) return el('div', { className: 'hello' }, el('h2', { textContent: tr('days.unread') }), text(trouble), el('div', { className: 'pair' }, el('button', { className: 'pri', textContent: tr('days.lookAgain'), data: { id: 'again' }, onclick: () => loadDays() }), more));
    if (!days.length) return hello();
    const lack = c?.sessions.state === 'internal' ? tr('days.internal') : c?.ffmpeg.state === 'missing' ? tr('days.noFfmpeg') : '';
    return el('div', { className: 'days' }, lack && el('div', { className: 'lack' }, text(lack, 'amber'), more),
      el('ul', {}, days.map(d => el('li', { data: { day: d.date } }, el('span', { className: 'cover' }, d.cover && el('img', { loading: 'lazy', src: `${pictures}${encodeURIComponent(d.date)}/-/cover/-?${d.video ?? ''}`, alt: '', decoding: 'async', draggable: false, onerror: e => e.target.remove() })),
        el('div', {}, el('b', { textContent: titleOf(d) }), el('span', { textContent: isDated(d) ? [day(d.day), span(d)].filter(Boolean).join(', ') : d.date }), el('span', { className: 'soft cut', textContent: [pictureCount(d), isDated(d) && ownName(d)].filter(Boolean).join(', '), title: d.folder ?? '' })),
        el('span', { className: 'state' + (d.state === 'new' || d.state === 'changed' || d.new ? ' fresh' : '') }), el('button', { className: d === fresh && !busy ? 'pri' : '', textContent: tr('days.open'), aria: { label: tr('days.openDay', { day: tells(d).join(', ') }) }, disabled: !d.session && busy, title: !d.session && busy ? tr('days.openLater') : '', data: { id: 'open ' + d.date }, onclick: () => pick(d) }),
        d.session ? el('button', { className: 'flat bin', title: tr('days.remove'), aria: { label: tr('days.removeDay', { day: tells(d).join(', ') }) }, disabled: busy, data: { id: 'remove ' + d.date }, onclick: () => removeDay(d) }, icon('bin')) : el('span')))),
      el('div', { className: 'under' }, el('button', { disabled: busy, title: busy ? tr('days.oneAtATime') : OPENS, data: { id: 'folder' }, onclick: () => openFolder() }, icon('folder'), tr(WIN ? 'days.folder.win' : 'days.folder')), text(tr('days.byItself'), 'soft'), c?.sessions.state === 'unset' && whereTo()));
  });
  homeMoves();
}
/** What changes in the list while something is made. */
function homeMoves() {
  if (days && isBusy() !== ($('list').querySelector('[data-id=folder]')?.disabled ?? isBusy())) return home();
  for (const li of $('list').querySelectorAll('li[data-day]')) { const d = days.find(d => d.date === li.dataset.day), e = li.querySelector('.state'), t = d ? stateOf(d) : ''; if (e.textContent !== t) e.textContent = t; }
}
function homeSays() {
  const [n, changed] = ['new', 'changed'].map(x => days?.filter(d => d.state === x).length), more = days?.filter(d => d.new) ?? [], first = days?.find(d => d.state === 'new');
  return !days || conf?.sessions.state === 'offline' || trouble ? '' : !days.length ? tr('days.say.none') : isBusy() && work.plan?.length ? [tr('days.say.making', { day: theDay(work.date) }), n && tr('days.say.later'), days.some(d => d.session && d.date !== work.date) && tr('days.say.others')].filter(Boolean).join(' ')
    : n ? n === 1 ? big(tr('days.say.new', { day: theDay(first.date) })) : tr('days.say.manyNew', { x: n }) : more.length ? more.length === 1 ? tr(areVideos(more[0]) ? 'days.say.cameVideos' : 'days.say.came', { n: more[0].new, day: theDay(more[0].date) }) : tr('days.say.cameMany', { x: more.length }) : changed ? tr('days.say.changed', { n: changed }) : tr('days.say.nothing');
}

/** Takes a day out of the list. What somebody recorded is never touched. */
const removeDay = attempt(async d => {
  const r = await call('remains', { date: d.date }), made = listed([r.video && 'video', 'looks', 'files', r.stacks && 'stacks'].filter(Boolean).map(x => tr('days.bin.' + x)));
  sheet(tr('days.bin.ask'), [text(tells(d).join(', '), 'day-name'), text(big(tr('days.bin.what', { what: made, bin: BIN, bytes: bytes(r.bytes) }))), text(tr(r.stacks ? 'days.bin.videosStay' : 'days.bin.picturesStay')), el('p', { className: 'path soft', textContent: r.left }), r.recorded && text(tr('days.bin.skyctl'), 'soft')],
    [[tr('days.bin.keep'), null], [tr('days.bin.go', { bin: BIN }), async () => { days = await call('remove', { date: d.date }); const { [d.date]: _, ...rest } = mem.places ?? {}; keep('places', rest); home(); guide(); toast(tr('days.bin.done', { bin: BIN })); }, { className: 'pri' }]]);
});
/** Scrolls until the whole row is seen above the line with the folder. */
const wholeRow = e => { const box = $('list'); box.style.scrollPaddingBottom = `${box.querySelector('.under')?.offsetHeight ?? 0}px`; e.closest('li')?.scrollIntoView({ block: 'nearest' }); };
$('list').addEventListener('focusin', e => { if (!mouse) wholeRow(e.target); }); // a click must not move what is clicked
/** The arrows go from day to day, beginning with the first one that is seen. Return opens it. */
function dayKeys(key) {
  const box = $('list'), l = [...box.querySelectorAll('li button:not(.bin, :disabled)')], rows = l.map(b => b.closest('li')), i = l.indexOf(document.activeElement); if (!l.length) return false;
  const top = box.getBoundingClientRect().top, seen = Math.max(0, rows.findIndex(r => r.getBoundingClientRect().top >= top)), page = Math.max(1, Math.floor(box.clientHeight / rows[0].offsetHeight) - 1), now = i < 0 ? seen : i;
  const to = { arrowdown: i < 0 ? seen : i + 1, arrowup: i < 0 ? seen : i - 1, pagedown: now + page, pageup: now - page, home: 0, end: l.length - 1 }[key]; if (to == null) return false;
  land(l[clamp(to, 0, l.length - 1)]); return true;
}

// ---- the first start ----------------------------------------------------------------------------------------------------------------
const OPENS = tr(WIN ? 'days.opens.win' : 'days.opens');
/** Where the videos go, and that one can change it. */
function whereTo() {
  const c = conf?.sessions, to = c?.path ? { path: c.path, free: c.free } : conf?.usual, tight = to?.free != null && to.free < 20e9;
  return to && el('div', { className: 'where-to' }, el('p', { className: tight ? 'amber' : 'soft' }, ...trParts(to.free == null ? 'days.goTo' : tight ? 'days.goToTight' : 'days.goToFree', { path: el('b', { className: 'path', textContent: to.path }) }, to.free != null && { free: bytes(to.free) })), flat(tr('days.change'), 'place', () => chooseHome()));
}
function hello() {
  return el('div', { className: 'hello first' }, el('h2', { textContent: tr('days.where') }),
    el('button', { className: 'pri big', data: { id: 'folder' }, onclick: () => openFolder() }, icon('folder'), el('span', {}, el('b', { textContent: tr('days.openFolder') }), el('small', { textContent: OPENS }))),
    el('button', { className: 'big', data: { id: 'skyctl' }, onclick: () => skyctl() }, icon('folder'), el('span', {}, el('b', { textContent: tr('days.skyctl') }), el('small', { textContent: tr('days.skyctlHint') }))),
    text(tr('days.onlyRead'), 'soft'), whereTo(), el('h3', { textContent: tr('days.howItGoes') }), wayThere());
}
const chooseHome = attempt(async () => { const p = await pickPath('folder', tr('settings.sessions.choose')); if (p) { conf = await call('set', { key: 'sessions', value: p }); await loadDays(); } });
const skyctl = attempt(async () => { const p = await pickPath('folder', tr('settings.source.choose')); if (p) { conf = await call('set', { key: 'source', value: p }); await loadDays(); } });
/** A place for the videos is taken by itself, if none was chosen. */
async function settled() { conf ??= await call('settings'); if (conf.sessions.state === 'unset') conf = await call('begin'); }

// ---- opening a day ------------------------------------------------------------------------------------------------------------------
const pick = attempt(async d => { if (d.session) return open(d.date); await settled(); await call('prepare', { date: d.date }); await reads({ date: d.date }); });
/** Pictures that SkyCtl did not make. */
const openFolder = attempt(async () => {
  const folder = await pickPath('folder', tr(WIN ? 'days.pick.win' : 'days.pick')); if (!folder) return;
  await flush(); await settled(); const d = await call('folder', { folder });
  if (d.session) await open(d.date); else await reads({ date: d.date });
});
/** Others are in the folder of the videos now than when it was read. */
const reread = attempt(async () => { const { date } = s; await flush(); await call('reread', { date }); await reads({ date, videos: true, back: date }); });
/** The videos of a day that has stacks of them already make another day. */
const restack = attempt(async () => { const { date } = s; await flush(); await call('restack', { date }); await reads({ date, videos: true, back: date }); });
const closeDay = () => { s = null; forget(); layDown(); };
/** A day is read for the first time. When that is done it opens. */
async function reads(o) { if (playing) play(false); opening = { ...o, reads: true }; closeDay(); refresh(); reading(); startedAt = 0; stopping = false; await poll(); }
function reading() {
  const w = work, mine = opening.reads && w.running && w.opening; if (!mine) return waiting(tr(opening.reads ? 'days.reading' : 'days.opening'));
  if (w.doing) opening.videos = true;
  const v = opening.videos, part = v ? w.doing ? .7 * w.part : .7 + .3 * w.part : w.part;
  waiting(v ? tr('days.readingVideos') : w.frames ? tr('days.judging', { n: w.frames }) : tr('days.judgingAll'), part, tr('days.filesOnlyRead'));
}
const stay = d => mem.places?.[d];
/** Opens a day that was read before. A finished one shows its video; every other one is as it was left. */
const open = attempt(async (date, launch) => {
  if (playing) play(false);
  await flush(); opening = { date }; closeDay(); refresh(); setTimeout(() => opening?.date === date && !opening.reads && reading(), 300);
  let v; try { v = await call('session', { date }); } catch (e) { if (opening?.date === date) { opening = null; refresh(); loadDays(); } throw e; }
  if (opening?.date !== date) return;                      // another one was chosen meanwhile, or the list
  opening = null; turn++; edition++; undo = []; from = null; holding = unsaved = loose = false; compare = 'new'; showing = 'processed'; shown = 'both'; zoom = 0; active = null; wish = ''; howTo = null; built = ''; at = 0;
  for (const x of [failed, trials, whole]) x.clear();
  for (const k in held) delete held[k];
  toast(); take(v);
  const p = stay(date), list = stations(), i = s.frames.findIndex(f => f.name === p?.frame), fine = s.video && !behind();
  tab = fine && !launch ? 'done' : p && list.includes(p.tab) && (p.tab !== 'done' || s.video) ? p.tab : s.video ? 'done' : list[0];
  at = tab === 'done' && !launch ? reel()[0] ?? 0 : i >= 0 ? i : tab === 'stacks' || calm.matches ? samples()[1]?.[1] ?? 0 : kept()[0] ?? 0;
  if (tab === 'video') active = wants.copies.length ? 0 : wants.files ? 'files' : null;
  roll = !p && !s.video && tab === 'frames'; if (roll) rolled.add(date);
  keep('day', date); refresh(); if (!launch) land($('time'));
  if (tab === 'done' && !launch && !calm.matches) play(true);
  if (s.new && !isBusy()) takeIn();
});
/** Reads and judges the pictures that came since the day was read. One can go on meanwhile. */
const takeIn = attempt(() => start('prepare', { date: s.date }));
/** SkyCtl may have recorded more of the day that is open. */
const lookFor = async () => { const old = s.new; await reload(); if (s?.new > old) { refresh(); toast(thereAre(s), [tr('days.takeIn', { n: s.new }), takeIn]); } };
/** Back to the list. What is being made goes on. */
const toDays = attempt(async () => {
  const last = s?.date; if (playing) play(false);
  if (opening?.reads && work.opening) call('stop').catch(() => {});
  await flush(); opening = null; closeDay(); undo = []; toast(); keep('day', null); refresh(); await loadDays(); const e = named('open ' + last); land(e); if (e) wholeRow(e);
});
