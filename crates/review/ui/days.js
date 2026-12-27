'use strict';
// The list of days, the first start, and opening a day.
let days = null, conf = null, trouble = '';                // the list, the settings, and why the list could not be read
let opening = null;                                        // a day that is not there yet: {date, reads: whether its pictures are read for the first time, videos, back}
const span = d => d.from && d.to ? [...new Set([d.from, d.to].map(short))].join(' to ') : ''; // a single picture has only one time
/** The name of a day where it tells more than the date and what it shows: that of a folder, or with a second camera. */
const ownName = d => [d.day, d.title, `${d.day} ${d.title}`].includes(d.date) ? '' : d.date;
/** Whether it was recorded on its date. For a folder without times that is only a guess. */
const isDated = d => isDate(d.day) && !!(d.from || d.kind === 'skyctl' || !ownName(d));
/** What tells one day from all others: what it shows, its date, and its own name. */
const tells = d => [d.title, isDated(d) && day(d.day), ownName(d)].filter(Boolean);
/** A day in a sentence: its date, and what it shows if something else was recorded then, too. */
function theDay(name, brief) {
  const d = days?.find(d => d.date === name), on = brief ? shortDay : day; if (!d || ownName(d)) return isDate(name) ? on(name) : name;
  if (!days.some(o => o !== d && o.day === d.day)) return on(d.day);
  if (brief) return d.day === s?.day ? d.title : `${d.title} ${on(d.day)}`;
  return `${{ Sun: 'the Sun', Moon: 'the Moon', Planet: 'the planet' }[d.title] ?? d.title} from ${on(d.day)}`;
}

// ---- the list ---------------------------------------------------------------------------------------------------------------------
const loadDays = latest(async () => {
  conf = await call('settings').catch(e => { fail(e); return conf; }); trouble = '';
  try { days = conf?.sessions.state === 'offline' ? [] : await call('days'); } catch (e) { days = []; trouble = wordsOf(e); }
  if (!s && !opening) { home(); guide(); }
});
const pictureCount = d => `${count(d.stacks, d.kind === 'videos' ? 'video' : 'picture')}${d.kind === 'skyctl' ? ' from SkyCtl' : d.from ? '' : ' without times'}${d.exposures > 1 ? `, ${d.exposures === 2 ? 'two' : d.exposures} exposures each` : ''}`;
/** The pictures that came since a day was read. */
const newOnes = d => count(d.new, d.videos || d.kind === 'videos' ? 'new video' : 'new picture');
const thereAre = d => `There ${d.new === 1 ? 'is' : 'are'} ${newOnes(d)}`;
const madeNow = d => isBusy() && !work.trying && !work.export && !work.opening && work.date === d.date;
function stateOf(d) {
  if (madeNow(d)) { const sum = work.plan.reduce((a, x) => a + x.seconds, 0), part = sum ? work.plan.reduce((a, x) => a + x.seconds * x.part, 0) / sum : 0; return `Being made, ${Math.round(part * 100)} %`; }
  if (d.new) return newOnes(d);
  return { new: 'New', draft: 'Draft, no video yet', changed: 'Changed, not in the video yet', done: `Video, ${lengthOf(d.seconds ?? 0)}` }[d.state] ?? '';
}
function home() {
  const c = conf, fresh = days?.find(d => d.state === 'new' || d.new), busy = isBusy(), box = $('list');
  if (days) fillIn(box, JSON.stringify([days, busy, trouble, c?.sessions, c?.ffmpeg.state, c?.usual]), () => {
    const more = el('button', { textContent: 'Settings…', data: { id: 'to settings' }, onclick: () => settings() });
    if (c?.sessions.state === 'offline') return el('div', { className: 'hello' }, el('h2', { textContent: 'Connect the drive with your videos' }), el('p', { className: 'path', textContent: `${c.sessions.path} is not there now. The videos, and everything that they are made of, are on it.` }), el('div', { className: 'pair' }, el('button', { className: 'pri', textContent: 'Look again', data: { id: 'again' }, onclick: () => loadDays() }), more));
    if (trouble) return el('div', { className: 'hello' }, el('h2', { textContent: 'Your days could not be read' }), text(trouble), el('div', { className: 'pair' }, el('button', { className: 'pri', textContent: 'Look again', data: { id: 'again' }, onclick: () => loadDays() }), more));
    if (!days.length) return hello();
    const lack = c?.sessions.state === 'internal' ? 'The videos go to the computer’s own disk, and a few days would fill it. Choose another folder, or allow this one.' : c?.ffmpeg.state === 'missing' ? 'ffmpeg was not found, and no video can be made without it.' : '';
    return el('div', { className: 'days' }, lack && el('div', { className: 'lack' }, text(lack, 'amber'), more),
      el('ul', {}, days.map(d => el('li', { data: { day: d.date } }, el('span', { className: 'cover' }, d.cover && el('img', { loading: 'lazy', src: `${pictures}${encodeURIComponent(d.date)}/-/cover/-?${d.video ?? ''}`, alt: '', decoding: 'async', draggable: false, onerror: e => e.target.remove() })),
        el('div', {}, el('b', { textContent: d.title }), el('span', { textContent: isDated(d) ? [day(d.day), span(d)].filter(Boolean).join(', ') : d.date }), el('span', { className: 'soft cut', textContent: [pictureCount(d), isDated(d) && ownName(d)].filter(Boolean).join(', '), title: d.folder ?? '' })),
        el('span', { className: 'state' + (d.state === 'new' || d.state === 'changed' || d.new ? ' fresh' : '') }), el('button', { className: d === fresh && !busy ? 'pri' : '', textContent: 'Open', aria: { label: `Open ${tells(d).join(', ')}` }, disabled: !d.session && busy, title: !d.session && busy ? 'It can be opened when the present work is done' : '', data: { id: 'open ' + d.date }, onclick: () => pick(d) }),
        d.session ? el('button', { className: 'flat bin', title: 'Remove this day…', aria: { label: `Remove ${tells(d).join(', ')}` }, disabled: busy, data: { id: 'remove ' + d.date }, onclick: () => removeDay(d) }, icon('bin')) : el('span')))),
      el('div', { className: 'under' }, el('button', { disabled: busy, title: busy ? 'One at a time: wait until the present work is done' : OPENS, data: { id: 'folder' }, onclick: () => openFolder() }, icon('folder'), WIN ? 'Open a folder of pictures…' : 'Open a folder of pictures or videos…'), text('What SkyCtl records appears here by itself, when its drive is connected.', 'soft'), c?.sessions.state === 'unset' && whereTo()));
  });
  homeMoves();
}
/** What changes in the list while something is made. */
function homeMoves() {
  if (days && isBusy() !== ($('list').querySelector('[data-id=folder]')?.disabled ?? isBusy())) return home();
  for (const li of $('list').querySelectorAll('li[data-day]')) { const d = days.find(d => d.date === li.dataset.day), e = li.querySelector('.state'), t = d ? stateOf(d) : ''; if (e.textContent !== t) e.textContent = t; }
}
function homeSays() {
  const [n, changed] = ['new', 'changed'].map(x => days?.filter(d => d.state === x).length), more = days?.filter(d => d.new) ?? [], draft = 'and after a few seconds you see a draft of it, moving.';
  return !days || conf?.sessions.state === 'offline' || trouble ? '' : !days.length ? 'SunLapse needs one thing from you: where your pictures are.' : isBusy() && work.plan?.length ? `The video of ${theDay(work.date)} is being made.${n ? ' New days can be opened when it is ready.' : ''}${days.some(d => d.session && d.date !== work.date) ? ' You can look at the others meanwhile.' : ''}`
    : n ? n === 1 ? `${big(theDay(days.find(d => d.state === 'new').date))} is new. Open it, ${draft}` : `${n} new days. Open one, ${draft}` : more.length ? `${more.length === 1 ? `${thereAre(more[0])} of ${theDay(more[0].date)}` : `${more.length} days have new pictures`}. Open the day, and they are taken in.` : `Nothing new. ${changed ? `${changed === 1 ? 'One day has' : `${changed} days have`} changes that are not in the video yet.` : 'Open a day to watch its video, or to change something in it.'}`;
}

/** Takes a day out of the list. What somebody recorded is never touched. */
const removeDay = attempt(async d => {
  const r = await call('remains', { date: d.date }), made = listed([r.video && 'its video', 'its adjustments', 'all working files', r.stacks && 'the stacks made from your videos'].filter(Boolean));
  sheet('Remove this day?', [text(tells(d).join(', '), 'day-name'), text(`${big(made)} go to the ${BIN}, ${bytes(r.bytes)} in all. The space is free once the ${BIN} is emptied.`), text(`Your ${r.stacks ? 'videos' : 'pictures'} stay where they are:`), el('p', { className: 'path soft', textContent: r.left }), r.recorded && text('As long as SkyCtl’s stacks are there, the day stays in the list as a new one.', 'soft')],
    [['Keep it', null], [`Move to the ${BIN}`, async () => { days = await call('remove', { date: d.date }); const { [d.date]: _, ...rest } = mem.places ?? {}; keep('places', rest); home(); guide(); toast(`The day was moved to the ${BIN}`); }, { className: 'pri' }]]);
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
const OPENS = 'The stacks of one day (FITS, TIFF, PNG), from any stacking program' + (WIN ? '' : ', or videos (SER)');
/** Where the videos go, and that one can change it. */
function whereTo() {
  const c = conf?.sessions, to = c?.path ? { path: c.path, free: c.free } : conf?.usual, tight = to?.free != null && to.free < 20e9;
  return to && el('div', { className: 'where-to' }, el('p', { className: tight ? 'amber' : 'soft' }, 'The videos, and all that they are made of, go to ', el('b', { className: 'path', textContent: to.path }), to.free != null ? `, where ${bytes(to.free)} are free. ${tight ? 'A day of 400 pictures needs 10 GB: choose another place.' : 'A day of 400 pictures needs about 10 GB.'}` : '.'), flat('Change…', 'place', () => chooseHome()));
}
function hello() {
  return el('div', { className: 'hello first' }, el('h2', { textContent: 'Where are your pictures?' }),
    el('button', { className: 'pri big', data: { id: 'folder' }, onclick: () => openFolder() }, icon('folder'), el('span', {}, el('b', { textContent: 'Open a folder…' }), el('small', { textContent: OPENS }))),
    el('button', { className: 'big', data: { id: 'skyctl' }, onclick: () => skyctl() }, icon('folder'), el('span', {}, el('b', { textContent: 'I record with SkyCtl…' }), el('small', { textContent: 'Choose its folder once, then its days appear here by themselves' }))),
    text('Your pictures are only read, never changed.', 'soft'), whereTo(), el('h3', { textContent: 'How it goes' }), wayThere());
}
const chooseHome = attempt(async () => { const p = await pickPath('folder', 'Choose where the videos and working files go'); if (p) { conf = await call('set', { key: 'sessions', value: p }); await loadDays(); } });
const skyctl = attempt(async () => { const p = await pickPath('folder', 'Choose SkyCtl’s data folder'); if (p) { conf = await call('set', { key: 'source', value: p }); await loadDays(); } });
/** A place for the videos is taken by itself, if none was chosen. */
async function settled() { conf ??= await call('settings'); if (conf.sessions.state === 'unset') conf = await call('begin'); }

// ---- opening a day ------------------------------------------------------------------------------------------------------------------
const pick = attempt(async d => { if (d.session) return open(d.date); await settled(); await call('prepare', { date: d.date }); await reads({ date: d.date }); });
/** Pictures that SkyCtl did not make. */
const openFolder = attempt(async () => {
  const folder = await pickPath('folder', WIN ? 'Choose a folder with stacks' : 'Choose a folder with stacks or videos'); if (!folder) return;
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
  const w = work, mine = opening.reads && w.running && w.opening; if (!mine) return waiting(opening.reads ? 'Reading the pictures' : 'Opening');
  if (w.doing) opening.videos = true;
  const v = opening.videos, part = v ? w.doing ? .7 * w.part : .7 + .3 * w.part : w.part;
  waiting(v ? 'Reading a few pictures of each video' : `Reading and judging ${w.frames ? count(w.frames, 'picture') : 'the pictures'}`, part, 'Your files are only read, never changed.');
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
const lookFor = async () => { const old = s.new; await reload(); if (s?.new > old) { refresh(); toast(thereAre(s), [s.new === 1 ? 'Take it in' : 'Take them in', takeIn]); } };
/** Back to the list. What is being made goes on. */
const toDays = attempt(async () => {
  const last = s?.date; if (playing) play(false);
  if (opening?.reads && work.opening) call('stop').catch(() => {});
  await flush(); opening = null; closeDay(); undo = []; toast(); keep('day', null); refresh(); await loadDays(); const e = named('open ' + last); land(e); if (e) wholeRow(e);
});
