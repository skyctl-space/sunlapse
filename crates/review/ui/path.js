'use strict';
// The path from the pictures to the video: its stations, the line that guides (back, what to do here, and on), what will be made, and the work.
const STATION = { stacks: tr('path.station.stacks'), frames: tr('path.station.frames'), look: tr('path.station.look'), video: tr('path.station.video'), done: tr('path.station.done') };
const STEP = { stack: tr('path.step.stack'), align: tr('path.step.align'), sharpen: tr('path.step.sharpen'), color: tr('path.step.color'), video: tr('path.step.video'), more: '' };
const stations = () => [...(s ? s.videos?.new : opening?.videos) ? ['stacks'] : [], 'frames', 'look', 'video', 'done'];
/** Whether the window says what to do. Without that, the button that starts the work is in the path. */
const guided = () => mem.guide !== false;
/** A trial stack makes room for everything else; all other work has to come to its end first. */
const isBusy = () => work.running && !(work.trying && work.doing);
const runsHere = () => isBusy() && !work.trying && !work.export && !work.opening && s?.date === work.date;
const stepOf = id => s.plan.steps.find(x => x.id === id) ?? {};
/** The copies and files that a start makes: those that lack, or with another video all copies, and the files if their pictures are others. */
const lacking = () => { const x = s.extras.copies, c = stepOf('video').todo ? x.length : x.filter(c => !c.current).length; return [c, stepOf('more').frames > c]; };
/** Which of them, as the end of a key: there is a sentence for each case. */
const copiesAndFiles = () => { const [c, f] = lacking(); return c && f ? c === 1 ? 'copyFiles' : 'copiesFiles' : f ? 'files' : c === 1 ? 'copy' : 'copies'; };

/** The video itself has not all that was decided since; a copy that lacks is another thing. Without any frame there is nothing to make of it. */
const behind = () => s.plan.steps.some(x => x.todo && x.id !== 'more') || !kept().length;
/** The frames that were recorded after the last one of the video, and will be in it. */
const since = () => { const last = s.frames.findLastIndex(f => f.in_video); return s.frames.flatMap((f, i) => i > last && f.verdict.keep && !f.verdict.by_user ? [i] : []); };
/** What is decided but not in the video yet, by the station where that was. */
function news() {
  const n = {}; if (!s?.video) return n;
  // with another video the copies are made again, too: that is no news then
  const x = s.extras, wanted = e => !e.current && (!stepOf('video').todo || !(e.file ?? e.folder)), c = x.copies.filter(wanted).length, more = [c === 1 ? tr('path.news.copy') : c && tr('path.news.copies'), x.files && wanted(x.files) && tr('path.news.files')];
  if (stepOf('stack').todo && stepOf('stack').frames >= stepOf('stack').of) n.stacks = tr('path.news.stacks');
  const came = since().length, other = s.frames.filter(f => f.in_video !== f.verdict.keep).length > came;
  if (came || other) n.frames = listed([came && count(came, s.videos?.new ? 'newVideo' : 'newPicture'), other && tr('path.news.frames')].filter(Boolean));
  if (differs()) n.look = tr('path.news.look');
  // the video of an earlier version does not tell its speed; when nothing but the video has to be made, it is that
  const pace = s.video.fps != null ? Math.abs(s.video.fps - s.fps) > .001 : stepOf('video').todo && !stepOf('color').todo && !came && !other;
  const v = [pace && tr('path.news.speed'), ...more].filter(Boolean); if (v.length) n.video = listed(v);
  if (s.plan.todo && !Object.keys(n).length) n.frames = tr('path.news.settings');
  return n;
}

// ---- the stations and the button --------------------------------------------------------------------------------------------------
function says(id) {
  const copies = wants.copies.length;
  switch (id) {
    case 'stacks': return howName(s.videos.how);
    case 'frames': return tr('path.says.frames', { x: kept().length, all: s.frames.length });
    case 'look': return lookSays();
    case 'video': return !kept().length ? tr('path.says.noFrames') : [lengthNow(), copies && count(copies, 'copy'), wants.files && tr('path.says.files')].filter(Boolean).join(' + ');
    default: return tr(runsHere() ? 'path.says.making' : !s.video ? 'path.says.notYet' : behind() ? 'path.says.behind' : 'path.says.current');
  }
}
const leftNow = () => work.left ?? work.plan?.reduce((a, x) => a + x.seconds * (1 - x.part), 0) ?? null;
function leftSays(say = lasting) { const t = leftNow(), part = work.part ?? 0; return t == null || t < 1.5 && part < .5 ? tr('path.percent', { x: Math.round(part * 100) }) : t < 1.5 ? tr('path.almost') : tr('path.left', { time: say(t) }); }
/** The button: what it does now, and its second line. Nothing to do, no button. */
function button() {
  if (!s) return { id: 'wait', name: tr('path.make.video'), off: true, sub: '…' };
  if (isBusy() && !work.trying) {
    const other = work.date !== s.date;
    return { id: 'stop', name: tr(stopping ? 'path.stopping' : 'path.stop'), off: stopping, title: other ? tr('path.stop.other', { day: theDay(work.date) }) : tr(work.export ? 'path.stop.saving' : 'path.stop.hint'), sub: work.opening ? tr('path.readingPart', { x: Math.round((work.part ?? 0) * 100) }) : other ? `${leftSays(seconds)}, ${theDay(work.date, true)}` : leftSays() };
  }
  const p = s.plan; if (!p.todo && !unsaved && !loose) return null;
  const only = p.steps.every(x => x.todo === (x.id === 'more'));
  return { id: 'run', name: tr(!s.video ? 'path.make.video' : only ? 'path.make.' + copiesAndFiles() : 'path.make.update'), off: isBusy() || !kept().length, title: isBusy() ? tr('path.make.wait') : !kept().length ? tr('path.make.allOut') : `${CMD}+${tr('key.return')}`, sub: about(p.seconds) };
}
function path() {
  const nav = $('path'); nav.hidden = !s && !opening; if (nav.hidden) return;
  const list = stations(), n = news(), b = guided() ? null : button(), fin = tab === 'done' || !!s?.video;
  fillIn(nav, JSON.stringify([list, tab, !!s, fin, Object.keys(n), b && [b.id, b.name, b.off, b.title]]), () => {
    const one = id => el('button', { className: 'st', disabled: !s || id === 'done' && !fin, data: { id: 'st ' + id, station: id }, aria: s && tab === id ? { current: 'step' } : {}, onclick: () => station(id) }, el('i', { className: 'nr', textContent: list.indexOf(id) + 1 }), el('b', { textContent: STATION[id] }), el('span'), n[id] && el('i', { className: 'new', title: tr('path.notIn') }));
    return [list.slice(0, -1).map(id => [one(id), icon('right')]),
      b && [el('button', { className: 'go' + (b.id === 'stop' ? '' : ' pri'), disabled: b.off, title: b.title ?? '', data: { id: 'go' }, onclick: () => b.id === 'stop' ? halt() : run() }, el('b', { textContent: b.name }), el('span')), icon('right')], one('done')];
  });
  for (const e of nav.querySelectorAll('.st')) { const t = s ? says(e.dataset.station) : '…', x = e.querySelector('span'); if (x.textContent !== t) { x.textContent = t; e.title = s ? t : ''; } }
  const x = nav.querySelector('.go span'); if (x && x.textContent !== b.sub) x.textContent = b.sub;
}
/** Goes to another station. */
const rolled = new Set();
function station(id) {
  if (!s || !stations().includes(id) || id === 'done' && !s.video) return;
  carry = false; if (measuring) measure(false); if (id === tab) return;
  const was = tab; if (playing && (was === 'done' || id === 'done')) play(false);
  tab = id; compare = 'new'; holding = false; shown = 'both'; from = null; toast(); built = ''; $('panel').scrollTop = 0;
  if (id === 'video' && cutNow() == null) active = wants.copies.length ? 0 : wants.files ? 'files' : null;
  if (['look', 'video', 'done'].includes(id) && !reel().includes(at)) at = reel().find(i => i > at) ?? reel().at(-1) ?? at; // not one that is left out
  if (id === 'frames' && was === 'done') at = since()[0] ?? at;
  const first = id === 'frames' && was === 'stacks' && !s.video && !rolled.has(s.date); // the draft of a night is seen here for the first time
  if (first) { rolled.add(s.date); at = kept()[0] ?? 0; }
  refresh();
  if (calm.matches) return;
  if (id === 'done' || first && present()?.ready.size) play(true); else if (first) { roll = true; draft(); }
}

// ---- the sentence, and what will be made --------------------------------------------------------------------------------------------
/** What a start makes again of a finished day. */
function again() {
  const todo = ['stack', 'align', 'sharpen', 'color'].map(stepOf).filter(x => x.todo), [first, ...rest] = todo, all = x => x.frames >= x.of, z = s.size.aligned, w = word(), n = first?.frames;
  if (!first) return tr(!stepOf('video').todo ? 'path.again.only.' + copiesAndFiles() : stepOf('more').todo ? 'path.again.videoAnd.' + copiesAndFiles() : 'path.again.video');
  if (all(first)) return tr('path.again.' + (first.id === 'align' && z && (Math.abs(z.w - s.size.now.w) > 2 || Math.abs(z.h - s.size.now.h) > 2) ? 'size' : first.id));
  if (rest.some(all)) return tr(`path.again.then.${first.id}.${w}`, { n });
  return tr('path.again.few.' + w, { n });
}
/** What to do now: a few words, and a sentence. */
function sentence() {
  if (!s) return opening ? [tr('path.moment'), tr('path.moment.opening')] : [tr(days?.length ? 'path.yourDays' : 'path.welcome'), homeSays()];
  if (measuring) return [tr('path.measure'), tr(tool === 'north' ? 'path.measure.north' : 'path.measure.stays')];
  if (carry && tab === 'video') return [tr('path.carry'), tr('path.carry.size')];
  const p = s.plan, night = s.videos?.new, w = word(), bad = those(rejected).length, out = s.frames.length - kept().length, copies = wants.copies.length;
  if (work.running && work.opening && work.date === s.date) return s.new ? [tr('path.came'), tr(areVideos(s) ? 'path.came.videos' : 'path.came.pictures', { n: s.new })] : [tr('path.moment'), tr('path.moment.again')];
  if (runsHere()) return [tr('path.making'), tr(begun && begun.sign !== decided() ? 'path.making.changed' : 'path.making.wait')];
  if (work.running && work.export && work.exports !== 'still') return [tr('path.saving'), tr(work.exports === 'pictures' ? 'path.saving.files' : 'path.saving.copy', { folder: nameOf(folderOf(work.export)) })];
  if (isFinding() && work.date === s.date) return [tr('path.finding'), tr('path.finding.how', { left: leftSays() })];
  if (!kept().length) return [tr('path.none.' + w), [bad === s.frames.length ? `${tr('path.unusable.' + w)} ${tr(tab === 'frames' ? 'path.reasons.here' : 'path.reasons.there')}` : tr('path.allOut.' + w), tr('path.takeBack')].join(' ')];
  if (s.video && p.todo) return [tr('path.notIn'), `${big(listed(Object.values(news())))}. ${again()}`];
  if (tab === 'done') return [tr('path.ready'), tr('path.ready.stays')];
  if (s.video) return [TODO[tab], tr('path.change.' + tab)];
  if (tab === 'stacks') return [TODO.stacks, tr('path.first.stacks')];
  if (tab === 'frames') return [tr(night ? 'path.watch.night' : 'path.watch.day'), [tr(night ? 'path.draft.night' : 'path.draft.day'), bad ? tr('path.badOut.' + w, { n: bad }) : out ? tr('path.youLeft.' + w, { n: out }) : tr('path.noneOut.' + w), tr(out ? 'path.disturbs.another' : 'path.disturbs.any')].join(' ')];
  if (tab === 'look') return [TODO.look, tr('path.first.look')];
  return [TODO.video, copies ? tr(wants.files ? 'path.also.copiesFiles' : 'path.also.copies', { n: copies }) : tr(wants.files ? 'path.also.files' : 'path.also.ask')];
}
const TODO = { stacks: tr('path.todo.stacks'), frames: tr('path.todo.frames'), look: tr('path.todo.look'), video: tr('path.todo.video') };
/** The way on from here, always in the same place: the next station, or the button that makes the video. */
function onward() {
  if (!s) return null;
  const b = button(), l = stations(), next = l[l.indexOf(tab) + 1];
  if (measuring) return b?.id === 'stop' && (runsHere() || work.export) ? b : null;
  if (b && (runsHere() || s.video || tab === 'video')) return b;
  return next ? { id: 'next', to: next, name: tr('path.next', { station: STATION[next] }), title: tr('path.next.hint') } : null;
}
/** The way back. From measuring it leads to where one came from. */
const backward = () => { const l = stations(); return s && (measuring ? tab : l[l.indexOf(tab) - 1]); };
function guide() {
  const [head, t] = sentence(), quiet = !guided() && !!s, p = s?.plan, mine = runsHere(), on = quiet ? null : onward(), to = quiet ? null : backward(), b = !quiet && on?.id === 'next' ? button() : null;
  // what will be made is told where it is decided: before the first video at the end of the path, and then with every change
  const row = s && (mine || p.todo && !measuring && (quiet || !!s.video || tab === 'video') && !(isBusy() && !work.trying && work.date === s.date));
  const [h, x] = [$('say').children[0], $('say').children[1]]; if (h.textContent !== head) h.textContent = head; if (x.textContent !== t) x.textContent = t;
  $('say').hidden = quiet; $('guide').hidden = (quiet || !t) && !row; $('guide').dataset.station = s ? tab : '';
  fillIn($('back'), String(to), () => to && el('button', { className: 'back', title: tr('path.back.hint'), data: { id: 'back', station: to }, onclick: () => station(to) }, icon('left'), el('span', { textContent: tr(measuring ? 'path.backTo' : 'path.back', { station: STATION[to] }) })));
  const ask = quiet || opening ? '' : !s ? tr('path.howItWorks') : TOUR[tab] && !measuring && kept().length ? tr('path.showMe') : '';
  fillIn($('show'), ask, () => ask && el('button', { className: 'ask', title: tr(s ? 'path.showMe.hint' : 'path.howItWorks.hint'), aria: { label: ask }, data: { id: 'show' }, onclick: () => s ? tour() : help() }, icon('ask'), el('span', { textContent: ask })));
  fillIn($('then'), JSON.stringify([on && [on.id, on.name, on.off, on.title], b?.id === 'run' && !b.off && b.sub]), () => on && [
    b?.id === 'run' && !b.off && el('button', { className: 'now', textContent: tr('path.now'), title: tr('path.now.hint', { time: b.sub }), data: { id: 'now' }, onclick: () => run() }),
    el('button', { className: 'ahead ' + on.id, disabled: !!on.off, title: on.title ?? '', data: { id: on.id === 'next' ? 'next' : 'go', station: on.to ?? 'done' }, onclick: () => on.id === 'next' ? station(on.to) : on.id === 'stop' ? halt() : run() }, el('b', { textContent: on.name }), on.sub != null && el('span'), on.id === 'next' && icon('right'))]);
  const sub = $('then').querySelector('.ahead span'); if (sub && sub.textContent !== on.sub) sub.textContent = on.sub;
  const ids = row ? Object.keys(STEP).filter(id => p.steps.some(x => x.id === id) || mine && work.plan.some(x => x.id === id)) : [], of = id => mine ? work.plan.find(x => x.id === id) : p.steps.find(x => x.id === id && x.todo);
  fillIn($('made'), JSON.stringify([ids.map(id => [id, !!of(id)]), mine, p?.first, row && copiesAndFiles()]), () => row && [el('span', { className: 'cap', textContent: tr(mine ? 'path.made.now' : p.first ? 'path.made.first' : 'path.made.again') }),
    el('ul', { className: 'work' }, ids.map(id => el('li', { className: !of(id) ? '' : mine || p.first ? 'todo' : 'again', data: { step: id } }, el('b', { textContent: STEP[id] || tr('path.more.' + copiesAndFiles()) }), el('span'), el('i'))))]);
  for (const e of $('made').querySelectorAll('li')) {
    const x = of(e.dataset.step), some = x && !mine && e.dataset.step !== 'more' && x.frames < stepOf(e.dataset.step).of, part = mine ? x?.part ?? 0 : 0, words = !x ? tr('path.made.stays') : part >= 1 ? tr('path.made.done') : part > 0 ? tr('path.percent', { x: Math.round(part * 100) }) : some ? count(x.frames, word()) : seconds(x.seconds);
    if (e.children[1].textContent !== words) e.children[1].textContent = words;
    e.style.setProperty('--p', part); e.classList.toggle('doing', part > 0 && part < 1); e.classList.toggle('done', part >= 1);
  }
}

// ---- the work ---------------------------------------------------------------------------------------------------------------------
const STOPPED = tr('path.stopped');
let begun = null, stopping = false, timer = 0, startedAt = 0; // begun: which day, what was decided for it then, where the user was, and how many frames it had
/** All that the user decided for the video. A start takes in the pictures that came since, which is no decision. */
const decided = () => JSON.stringify([[...s.extras.copies, s.extras.files].some(x => x?.how.overlay) && s.overlay?.laid, s.frames.flatMap(f => f.verdict.by_user ? [f.name, f.verdict.keep] : []), saved.sharpening, saved.color, s.fps, wantsOf(s), s.videos?.how, s.field?.back, s.colors?.joined, s.average?.minutes, s.subject]);
/** Begins something long, once what was changed is saved. */
async function start(name, args) { if (playing && name !== 'prepare') play(false); await flush(); await call(name, args); startedAt = performance.now(); stopping = false; await poll(); if (s) refresh(); }
const run = attempt(async from => {
  if (!s || isBusy()) return;
  await flush(); if (!s.plan.todo && !from) return;
  begun = { date: s.date, sign: decided(), tab, frames: s.frames.length }; toast(); await start('run', { date: s.date, from });
});
const halt = attempt(async () => {
  if (!work.running || performance.now() - startedAt < 700) return; // a double click on the button that starts it
  stopping = true; path(); guide(); await call('stop'); await poll();
});
/** Waits for the end of something short that was begun just now. */
async function finished() { await poll(); while (work.running) await sleep(60); if (work.error) throw work.error; }

async function poll() {
  clearTimeout(timer);
  let w; try { w = await call('work'); } catch (e) { return fail(e); }
  const was = work, ended = w.runs !== was.runs && !w.running; work = w;
  if (runsHere() && begun?.date !== w.date) begun = { date: w.date, sign: decided(), tab: null, frames: s.frames.length }; // it was begun before the window was loaded
  if (ended) { stopping = false; await over(was.running ? was : w).catch(fail); }
  moving();
  if (work.running) { clearTimeout(timer); timer = setTimeout(poll, 250); }
}
/** Shows how far it is. */
function moving() {
  if (opening && !s) reading();
  if (!s && !opening) homeMoves();
  path(); guide(); if (!s) return;
  if (!playing) { panel(); see(); tools(); }
}
/** Something came to its end: well, stopped, or with an error. */
async function over(was) {
  const w = work, here = s?.date === w.date, well = !w.error && !w.stopped;
  if (w.error && !(w.exports === 'still' && w.export)) fail(w.error);
  if (w.export) { if (w.exports !== 'still') { if (well) exported(); else if (w.stopped) toast(tr('path.stopped.saving')); } return; }
  if (opening?.reads && w.opening) { const last = opening.back; opening = null; if (well || last) return open(well ? w.date : last); refresh(); return loadDays(); }
  if (!here) {
    if (!s) loadDays();
    if (!w.trying && !w.opening) { if (well) toast(tr('path.readyOf', { day: theDay(w.date) }), [tr('days.open'), () => open(w.date)]); else if (w.stopped) toast(STOPPED); }
    begun = null; return;
  }
  const had = new Set(w.opening ? s.frames.map(f => f.name) : []), goes = w.opening && playing; if (goes) play(false);
  turn++; if (!(was.trying && was.doing)) edition++;       // a trial stack changes nothing of what is shown now
  await reload();
  if (was.trying) {
    if (was.doing === 'Trying settings' && s.videos?.best && well && !isHow(s.videos.best, s.videos.how)) { await chooseWay(s.videos.best); toast(tr('path.suits', { how: howName(s.videos.best) }), true); }
    if (was.doing === 'Looking how the view turned') return fieldFound();
    refresh(); return tryStack();
  }
  if (w.opening) {
    forget(); refresh(); if (goes) play(true);
    const came = s.frames.filter(f => !had.has(f.name)), out = came.filter(rejected).length, n = came.length; if (!n || n === s.frames.length) return;
    return toast(!out ? tr('path.read', { n }) : n === 1 ? tr('path.read.andOut') : tr('path.read.someOut', { all: n, n: out }), [tr('path.show'), () => { if (playing) play(false); station('frames'); go(s.frames.findIndex(f => f.name === came[0].name)); }]);
  }
  if (w.stopped) toast(STOPPED);
  else if (well) {
    const more = begun ? s.frames.length - begun.frames : 0, came = more > 0 ? tr('path.isIn', { n: more }) : '';
    if (begun?.sign === decided() && begun.tab === tab && !unsaved && !isOpen()) { station('done'); if (came) toast(came); } else toast(`${tr('path.ready')}${came && `. ${came}`}`, [tr('path.show'), () => station('done')]);
  }
  begun = null; refresh();
}
