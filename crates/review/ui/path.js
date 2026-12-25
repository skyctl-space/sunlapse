'use strict';
// The path from the pictures to the video: its stations, the one button that starts the work, what will be made, a sentence that guides, and the work.
const STATION = { stacks: 'Stacks', frames: 'Frames', look: 'Look', video: 'Video', done: 'Finished' };
const STEP = { stack: 'Stack', align: 'Align', sharpen: 'Sharpen', color: 'Color', video: 'Video', more: '' };
const stations = () => [...(s ? s.videos?.new : opening?.videos) ? ['stacks'] : [], 'frames', 'look', 'video', 'done'];
/** A trial stack makes room for everything else; all other work has to come to its end first. */
const isBusy = () => work.running && !(work.trying && work.doing);
const runsHere = () => isBusy() && !work.trying && !work.export && !work.opening && s?.date === work.date;
const stepOf = id => s.plan.steps.find(x => x.id === id) ?? {};
/** The copies and files that a start makes: those that lack, or with another video all copies, and the files if their pictures are others. */
const lacking = () => { const x = s.extras.copies, c = stepOf('video').todo ? x.length : x.filter(c => !c.current).length; return [c, stepOf('more').frames > c]; };
const copiesAndFiles = () => { const [c, f] = lacking(); return c && f ? `${c === 1 ? 'copy' : 'copies'} and files` : f ? 'files' : c === 1 ? 'copy' : 'copies'; };

/** The video itself has not all that was decided since; a copy that lacks is another thing. Without any frame there is nothing to make of it. */
const behind = () => s.plan.steps.some(x => x.todo && x.id !== 'more') || !kept().length;
/** The frames that were recorded after the last one of the video, and will be in it. */
const since = () => { const last = s.frames.findLastIndex(f => f.in_video); return s.frames.flatMap((f, i) => i > last && f.verdict.keep && !f.verdict.by_user ? [i] : []); };
/** What is decided but not in the video yet, by the station where that was. */
function news() {
  const n = {}; if (!s?.video) return n;
  // with another video the copies are made again, too: that is no news then
  const x = s.extras, wanted = e => !e.current && (!stepOf('video').todo || !(e.file ?? e.folder)), c = x.copies.filter(wanted).length, more = [c === 1 ? 'a copy' : c && 'copies', x.files && wanted(x.files) && 'files'];
  if (stepOf('stack').todo && stepOf('stack').frames >= stepOf('stack').of) n.stacks = 'another way of stacking';
  const came = since().length, other = s.frames.filter(f => f.in_video !== f.verdict.keep).length > came;
  if (came || other) n.frames = listed([came && count(came, s.videos?.new ? 'new video' : 'new picture'), other && 'other frames'].filter(Boolean));
  if (differs()) n.look = 'another look';
  // the video of an earlier version does not tell its speed; when nothing but the video has to be made, it is that
  const pace = s.video.fps != null ? Math.abs(s.video.fps - s.fps) > .001 : stepOf('video').todo && !stepOf('color').todo && !came && !other;
  const v = [pace && 'another speed', ...more].filter(Boolean); if (v.length) n.video = listed(v);
  if (s.plan.todo && !Object.keys(n).length) n.frames = 'other settings for the frames';
  return n;
}

// ---- the stations and the button --------------------------------------------------------------------------------------------------
function says(id) {
  const copies = wants.copies.length;
  switch (id) {
    case 'stacks': return howName(s.videos.how);
    case 'frames': return `${kept().length} of ${s.frames.length}`;
    case 'look': return lookSays();
    case 'video': return !kept().length ? 'no frames' : [lengthNow(), copies && count(copies, 'copy', 'copies'), wants.files && 'files'].filter(Boolean).join(' + ');
    default: return runsHere() ? 'being made' : !s.video ? 'not yet' : behind() ? 'not updated' : 'up to date';
  }
}
const leftNow = () => work.left ?? work.plan?.reduce((a, x) => a + x.seconds * (1 - x.part), 0) ?? null;
function leftSays(say = lasting) { const t = leftNow(), part = work.part ?? 0; return t == null || t < 1.5 && part < .5 ? `${Math.round(part * 100)} %` : t < 1.5 ? 'almost ready' : `${say(t)} left`; }
/** The button: what it does now, and its second line. Nothing to do, no button. */
function button() {
  if (!s) return { id: 'wait', name: 'Make the video', off: true, sub: '…' };
  if (isBusy() && !work.trying) {
    const other = work.date !== s.date;
    return { id: 'stop', name: stopping ? 'Stopping…' : 'Stop', off: stopping, title: other ? `One at a time: this video can be started when that of ${theDay(work.date)} is ready` : work.export ? 'Ends the saving' : 'What is finished is kept, and the next start goes on from there', sub: work.opening ? `reading, ${Math.round((work.part ?? 0) * 100)} %` : other ? `${leftSays(seconds)}, ${theDay(work.date, true)}` : leftSays() };
  }
  const p = s.plan; if (!p.todo && !unsaved && !loose) return null;
  const only = p.steps.every(x => x.todo === (x.id === 'more'));
  return { id: 'run', name: !s.video ? 'Make the video' : only ? `Make ${lacking().every(Boolean) ? '' : 'the '}${copiesAndFiles()}` : 'Update the video', off: isBusy() || !kept().length, title: isBusy() ? 'One moment: PixInsight colors one frame' : !kept().length ? 'All frames are left out' : `${CMD}+Return`, sub: about(p.seconds) };
}
function path() {
  const nav = $('path'); nav.hidden = !s && !opening; if (nav.hidden) return;
  const list = stations(), n = news(), b = button(), fin = tab === 'done' || !!s?.video;
  fillIn(nav, JSON.stringify([list, tab, !!s, fin, Object.keys(n), b && [b.id, b.name, b.off, b.title]]), () => {
    const one = id => el('button', { className: 'st', disabled: !s || id === 'done' && !fin, data: { id: 'st ' + id, station: id }, aria: tab === id ? { current: 'step' } : {}, onclick: () => station(id) }, el('b', { textContent: STATION[id] }), el('span'), n[id] && el('i', { className: 'new', title: 'Not in the video yet' }));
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
  if (!first) return stepOf('video').todo ? `Only the video ${stepOf('more').todo ? `and the ${copiesAndFiles()} are` : 'is'} made again.` : `Only the ${copiesAndFiles()} ${copiesAndFiles() === 'copy' ? 'is' : 'are'} made. The video stays.`;
  if (all(first)) return { stack: 'With new stacks everything is made again.', align: `${z && (Math.abs(z.w - s.size.now.w) > 2 || Math.abs(z.h - s.size.now.h) > 2) ? 'The picture gets another size, so everything' : 'Everything'} is made again.`, sharpen: 'All but the alignment is made again.', color: 'Only color and video are made again.' }[first.id];
  if (rest.some(all)) return `${count(n, w)} ${n === 1 ? 'has' : 'have'} to be ${{ stack: 'stacked', align: 'aligned', sharpen: 'sharpened' }[first.id]}, then ${first.id === 'sharpen' ? 'color and video are' : 'the rest is'} made again.`;
  return `Only ${n === 1 ? `this ${w}` : `these ${n} ${w}s`} and the video are made.`;
}
function sentence() {
  if (!s) return opening ? ['SunLapse reads everything and makes a small draft. There is nothing to do yet.'] : [homeSays()];
  if (measuring) return [tool === 'north' ? 'Turn the grid until it fits. This is needed only once for each day.' : 'What you lay over the picture stays with this day. The video itself never shows it, but a copy or a single picture can.'];
  if (carry && tab === 'video') return ['Choose the size of the copy. It gets the measurements.'];
  const p = s.plan, night = s.videos?.new, w = word(), bad = those(rejected).length, out = s.frames.length - kept().length, copies = wants.copies.length;
  if (work.running && work.opening && work.date === s.date) return [s.new ? `${newOnes(s)} ${s.new === 1 ? 'is' : 'are'} read and judged. You can look around meanwhile.` : 'The pictures are read again. Then the draft is made anew.'];
  if (runsHere()) return [begun && begun.sign !== decided() ? 'Your last change was made after the start. It goes into the next video.' : 'Everything is being made now, without more questions. You can look around meanwhile.'];
  if (work.running && work.export && work.exports !== 'still') return [`${work.exports === 'pictures' ? 'The files are' : 'The copy is'} being saved in the folder “${nameOf(folderOf(work.export))}”.`];
  if (isFinding() && work.date === s.date) return [`SunLapse tries 12 ways of stacking on five of the videos, ${leftSays()}. You can go on meanwhile. Starting the video ends it.`];
  if (!kept().length) return [`${bad === s.frames.length ? `SunLapse could not use any of these ${w}s. The reasons are ${tab === 'frames' ? 'on the right' : 'in Frames'}` : `All ${w}s are left out, so there is nothing to make`}. Take back those that are good.`];
  if (s.video && p.todo) return [`Not in the video yet: ${listed(Object.values(news()))}. ${again()}`, tab === 'done' && since().length > 0 && 'frames'];
  if (tab === 'done') return ['Your video is ready. To change something, go to Frames, Look or Video. Nothing is made until you say so.'];
  if (s.video) return [{ frames: 'Leave frames out or take them back. You see at once what that means for the video.', look: 'Change the look. The video keeps the old one until you update it.', video: 'Another speed, a copy, or files for other programs.', stacks: 'Other stacks make everything again.' }[tab]];
  if (tab === 'stacks') return ['Compare the trial stacks. If you are not sure, keep what SunLapse suggests.', 'frames'];
  if (tab === 'frames') return [`This is a ${night ? 'rough draft of the night' : 'small draft of your day'}. ${bad ? `${count(bad, `bad ${w}`)} ${bad === 1 ? 'is' : 'are'} already left out.` : out ? `You left out ${count(out, w)}.` : `No ${w} was left out.`} If ${out ? 'another one' : 'one'} disturbs you, stop there and leave it out.`, 'look'];
  if (tab === 'look') return [`Choose how it should look, and check it on a sharp and on a poor frame. Play shows the whole ${night ? 'night' : 'day'} with it.`, 'video'];
  const more = [copies && (copies === 1 ? 'the copy' : `the ${copies} copies`), wants.files && 'the files'].filter(Boolean);
  return [more.length ? `${big(listed(more))} ${copies === 1 && !wants.files ? 'is' : 'are'} made in the same go. When you are ready, press “Make the video”.` : 'Do you need a copy for your phone, or files for other programs? If not, press “Make the video”.'];
}
function guide() {
  const [t, next] = sentence(), quiet = mem.guide === false && !!s, p = s?.plan, mine = runsHere(), row = s && (mine || p.todo && !(isBusy() && !work.trying && work.date === s.date));
  if ($('say').textContent !== t) $('say').textContent = t;
  $('say').hidden = quiet; $('guide').hidden = (quiet || !t) && !row;
  fillIn($('then'), String(quiet || next), () => !quiet && next ? el('button', { className: 'next', data: { id: 'next' }, onclick: () => station(next) }, `Next: ${STATION[next]}`, icon('right')) : null);
  const ids = row ? Object.keys(STEP).filter(id => p.steps.some(x => x.id === id) || mine && work.plan.some(x => x.id === id)) : [], of = id => mine ? work.plan.find(x => x.id === id) : p.steps.find(x => x.id === id && x.todo);
  fillIn($('made'), JSON.stringify([ids.map(id => [id, !!of(id)]), mine, p?.first, row && copiesAndFiles()]), () => row && [el('span', { className: 'cap', textContent: mine ? 'Being made' : p.first ? 'Will be made' : 'Made again' }),
    el('ul', { className: 'work' }, ids.map(id => el('li', { className: !of(id) ? '' : mine || p.first ? 'todo' : 'again', data: { step: id } }, el('b', { textContent: STEP[id] || big(copiesAndFiles()) }), el('span'), el('i'))))]);
  for (const e of $('made').querySelectorAll('li')) {
    const x = of(e.dataset.step), some = x && !mine && e.dataset.step !== 'more' && x.frames < stepOf(e.dataset.step).of, part = mine ? x?.part ?? 0 : 0, words = !x ? 'stays' : part >= 1 ? 'made' : part > 0 ? `${Math.round(part * 100)} %` : some ? count(x.frames, word()) : seconds(x.seconds);
    if (e.children[1].textContent !== words) e.children[1].textContent = words;
    e.style.setProperty('--p', part); e.classList.toggle('doing', part > 0 && part < 1); e.classList.toggle('done', part >= 1);
  }
}

// ---- the work ---------------------------------------------------------------------------------------------------------------------
const STOPPED = 'Stopped. What is finished is kept, and the next start goes on from there.';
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
  stopping = true; path(); await call('stop'); await poll();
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
  if (w.export) { if (w.exports !== 'still') { if (well) exported(); else if (w.stopped) toast('Stopped. Nothing was saved.'); } return; }
  if (opening?.reads && w.opening) { const last = opening.back; opening = null; if (well || last) return open(well ? w.date : last); refresh(); return loadDays(); }
  if (!here) {
    if (!s) loadDays();
    if (!w.trying && !w.opening) { if (well) toast(`The video of ${theDay(w.date)} is ready`, ['Open', () => open(w.date)]); else if (w.stopped) toast(STOPPED); }
    begun = null; return;
  }
  const had = new Set(w.opening ? s.frames.map(f => f.name) : []), goes = w.opening && playing; if (goes) play(false);
  turn++; if (!(was.trying && was.doing)) edition++;       // a trial stack changes nothing of what is shown now
  await reload();
  if (was.trying) {
    if (was.doing === 'Trying settings' && s.videos?.best && well && !isHow(s.videos.best, s.videos.how)) { await chooseWay(s.videos.best); toast(`${howName(s.videos.best)} suits these videos best, so it is chosen now`, true); }
    if (was.doing === 'Looking how the view turned') return fieldFound();
    refresh(); return tryStack();
  }
  if (w.opening) {
    forget(); refresh(); if (goes) play(true);
    const came = s.frames.filter(f => !had.has(f.name)), out = came.filter(rejected).length, n = came.length; if (!n || n === s.frames.length) return;
    return toast(`${count(n, 'new picture')} ${n === 1 ? 'was' : 'were'} read${out ? `, ${n === 1 ? 'and it was' : `${out} of them ${out === 1 ? 'was' : 'were'}`} left out` : ''}`, ['Show', () => { if (playing) play(false); station('frames'); go(s.frames.findIndex(f => f.name === came[0].name)); }]);
  }
  if (w.stopped) toast(STOPPED);
  else if (well) {
    const more = begun ? s.frames.length - begun.frames : 0, came = more > 0 ? `${count(more, 'new picture')} ${more === 1 ? 'is' : 'are'} in it` : '';
    if (begun?.sign === decided() && begun.tab === tab && !unsaved && !isOpen()) { station('done'); if (came) toast(came); } else toast(`Your video is ready${came && `. ${came}`}`, ['Show', () => station('done')]);
  }
  begun = null; refresh();
}
