'use strict';
// Days from videos: how many pictures of each video are put together. It is decided on single videos, stacked while one looks at them.
const isHow = (a, b) => !!a && !!b && a.keep === b.keep && a.patches === b.patches;
const howName = h => `Best ${Math.round(h.keep * 100)} %`;
/** Whether there is a stack of this frame made in this way: by the run, or for trying. */
const isStacked = (i, how = s.videos.how) => isHow(how, s.videos.how) && !s.frames[i].rough || s.videos.trials.some(t => t.frame === s.frames[i].name && isHow(t.how, how));
const suggested = () => s.videos.best ?? s.videos.ways.find(h => h.keep === .2 && h.patches) ?? s.videos.ways[0];
/** The suggestion, one that is far from it, and the chosen one if it is neither. */
function waysShown() { const a = suggested(), b = s.videos.ways.find(h => h.patches === a.patches && h.keep === (a.keep > .5 ? .2 : .8)); return [a, b, ...([a, b].some(h => isHow(h, s.videos.how)) ? [] : [s.videos.how])].filter(Boolean); }

// ---- trial stacks ------------------------------------------------------------------------------------------------------------------
let trier = 0, trial = null;                               // the one that is being made: {frame, how}
const isTrial = () => work.running && work.doing === 'Stacking one video', trialNow = () => isTrial() && s?.date === work.date ? trial : null;
const isFinding = () => work.running && work.doing === 'Trying settings';
const byItself = () => mem.trials !== false;                // whether the video that one stops at is stacked without being asked
let wished = '';                                           // the frame whose video somebody wants stacked, where that is not done by itself
const waysHere = () => tab === 'stacks' ? [s.videos.how, ...waysShown()] : [s.videos.how];
function wantedTrial(asked = byItself() || wished === s?.frames[at]?.name) {
  if (!asked || !s?.videos?.new || !s.videos.count || playing || !['stacks', 'frames', 'look'].includes(tab)) return null;
  const f = s.frames[at]; if (!f.verdict.keep || f.given) return null; // the recorder left only a stack of it
  const how = waysHere().find(h => !isStacked(at, h) && !failed.has(f.name + JSON.stringify(h)));
  return how ? { frame: f.name, how } : null;
}
const failed = new Set();
const couldTry = () => !byItself() && !wantedTrial() && !isBusy() && !!wantedTrial(true);
const stackThis = () => { wished = s.frames[at].name; refresh(); };
/** Ends the one that is being made when nobody looks at that video any more: it needs most of the computer. */
function letGo() {
  if (!isTrial()) return; const t = trialNow();
  if (!t || playing || s.frames[at]?.name !== t.frame || !waysHere().some(h => isHow(h, t.how))) { trial = null; call('stop', { trying: true }).catch(() => {}); }
}
/** Stacks the video one stays on, as it will be in the timelapse. */
function tryStack() {
  const go = () => { const w = wantedTrial(), t = trialNow(); return w && !(work.running && !isTrial()) && !(t?.frame === w.frame && isHow(t.how, w.how)) ? w : null; };
  clearTimeout(trier); if (!go()) return;
  trier = setTimeout(async () => {
    const w = go(); if (!w) return;
    trial = w; try { await call('trial', { date: s.date, ...w }); } catch (e) { failed.add(w.frame + JSON.stringify(w.how)); fail(e); }
    await poll();
  }, 700);
}

// ---- the panel -------------------------------------------------------------------------------------------------------------------
const chooseWay = attempt(async how => {
  if (playing) play(false);
  const old = s.videos.how; if (isHow(old, how)) return;
  await flush(); await change('stacking', { how }); did('the way of stacking', () => change('stacking', { how: old })); refresh();
});
const findWay = attempt(async () => { await start('ways', { date: s.date }); });
const trials = new Map();                                  // pictures of trial stacks, by frame, way and look
async function paintWays() {
  for (const c of all('canvas[data-how]')) {
    const i = at, f = s.frames[i], how = JSON.parse(c.dataset.how), has = isStacked(i, how), t = trialNow(), key = JSON.stringify([s.date, i, how, look.sharpening, look.color, f.rough]), note = c.nextElementSibling;
    note.textContent = has ? trials.get(key) === false ? 'It could not be shown' : '' : t?.frame === f.name && isHow(t.how, how) ? `Stacking video ${i + 1}…` : f.given ? 'Only the recorder’s stack is there, no video' : f.verdict.keep ? 'Not stacked yet' : 'This one is left out'; note.hidden = !note.textContent;
    if (!has) { c.getContext('2d').clearRect(0, 0, c.width, c.height); continue; }
    if (trials.has(key)) { const b = trials.get(key); if (b) closeUp(c, b); continue; }
    trials.set(key, null); drop(trials, 24);
    try { const b = await tried(i, 'processed', look, f.given ? null : how); trials.set(key, b); if (at === i && c.isConnected) closeUp(c, b); } catch { trials.set(key, false); }
  }
}
PANELS.stacks = {
  sign: () => [byItself(), s.videos?.how, s.videos?.best, s.videos?.scores, s.videos?.count, isBusy(), isFinding(), samples(), isShut('all ways')],
  make() {
    const v = s.videos, best = suggested(), far = waysShown()[1];
    syncs.push(paintWays);
    return [head('Stacks', 'one frame from each video'),
      text('A video has hundreds of pictures, some sharp and some blurred by the air. How many of them should be put together?'),
      el('div', { className: 'ways', role: 'group', aria: { label: 'How many pictures of a video' } }, waysShown().map(h => el('button', { aria: { pressed: isHow(h, v.how) }, data: { id: 'way ' + JSON.stringify(h) }, onclick: () => chooseWay(h) },
        el('span', { className: 'tile' }, el('canvas', { data: { how: JSON.stringify(h) } }), el('i')), el('b', { textContent: howName(h) }),
        el('span', { textContent: isHow(h, best) ? `${far && h.keep > far.keep ? 'Smoother' : 'Crisp, a little more grain'}. SunLapse suggests this.` : isHow(h, far) ? h.keep > best.keep ? 'Smoother, but softer. It takes longer.' : 'Crisper, but with more grain.' : `Your choice, ${h.patches ? 'in small patches' : 'the whole picture'}.` })))),
      group('Tried on', el('div', { className: 'three' }, samples().map(([name, i]) => {
        const b = el('button', { data: { id: 'try ' + name }, onclick: () => go(i) }, el('b', { textContent: name }), el('span', { textContent: `Video ${i + 1}` })); syncs.push(() => b.setAttribute('aria-pressed', at === i)); return b;
      })), text(`Or stop at any video in the line below. One takes ${about(v.seconds_each)}.`, 'soft'),
        el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: byItself(), data: { id: 'by itself' }, onchange: e => { keep('trials', e.target.checked ? null : false); wished = ''; refresh(); } }), 'Stack each video I stop at'),
        !byItself() && text('Off: “Stack this video”, on the picture, stacks the one that you see.', 'soft')),
      everything('ways', 'All 12 ways', () => [text(v.scores ? 'How much detail each way brings out; the best is 100. SunLapse suggests the fewest pictures that reach 75: the fewer, the sharper they are.' : 'The sharpest pictures of a video are put together. In small patches, each part of the picture is laid on the others on its own.', 'soft'), table(v), !v.scores && v.count > 0 && (isFinding() ? finding() : [el('div', { className: 'pair' }, el('button', { textContent: 'Find out which is best', title: 'Stacks three of the videos in all 12 ways', disabled: isBusy(), data: { id: 'find way' }, onclick: findWay })), text('This tries all of them on three videos and takes some minutes. You can go on meanwhile.', 'soft')])]),
      !v.count && text('The videos are not there now. Connect their drive before you start.', 'amber'),
      text('Nothing else is stacked before you start. The draft is made from a few pictures of each video.', 'soft')];
  },
};
/** How far it is with trying all ways. */
function finding() {
  const t = text('', 'soft'), m = el('i'); syncs.push(() => { t.textContent = stopping ? 'Stopping…' : `Trying them on three videos, ${leftSays()}`; m.style.transform = `scaleX(${work.part ?? 0})`; });
  return [el('div', { className: 'meter' }, m), t, el('div', { className: 'pair' }, el('button', { textContent: 'Stop', data: { id: 'find stop' }, onclick: halt }))];
}
function table(v) {
  const keeps = [...new Set(v.ways.map(h => h.keep))], score = h => v.scores?.find(x => isHow(x.how, h))?.score, best = Math.max(...(v.scores ?? []).map(x => x.score));
  return el('table', {}, el('tr', {}, el('th', { textContent: 'Pictures' }), keeps.map(k => el('th', { textContent: `${Math.round(k * 100)} %` }))), [[false, 'Whole picture'], [true, 'Small patches']].map(([patches, name]) => el('tr', {}, el('th', { textContent: name }),
    keeps.map(k => { const h = { keep: k, patches }, x = score(h); return el('td', {}, el('button', { textContent: x == null ? '·' : Math.round(x / best * 100), title: `${howName(h)}, ${patches ? 'in small patches' : 'the whole picture'}`, aria: { label: `${howName(h)}, ${name.toLowerCase()}`, pressed: isHow(h, v.how) }, data: { id: `cell ${k} ${patches}` }, onclick: () => chooseWay(h) })); }))));
}

// ---- days that an earlier version stacked ------------------------------------------------------------------------------------------
function restacking(v, busy) {
  return [text(v.how ? `Stacked from videos with ${Math.round(v.how.keep * 100)} % of the pictures${v.how.patches ? ', in small patches' : ''}.${v.count ? '' : ' The videos are not there now.'}` : `There are also ${count(v.count, 'video')} of this day.`),
    v.count > 0 && el('button', { textContent: 'Stack the videos again…', title: 'Makes another day, where you choose how they are stacked. This one stays as it is', disabled: busy, data: { id: 'again' }, onclick: () => restack() })];
}
