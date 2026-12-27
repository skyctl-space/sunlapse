'use strict';
// The picture: which one is shown, where it comes from, and how it is drawn. While something moves it is the draft, which is there at once;
// as soon as the hand is still, the frame with every pixel takes its place. Both have the same cut, so nothing jumps.
const SHOWS = { processed: 'finished', calibrated: 'without color', aligned: 'only aligned', stack: 'as recorded', faint: 'faint smudges' };
let showing = 'processed';                                 // which step of the frames; "faint" is the recorded one with more contrast
let compare = 'new', holding = false;                      // the look of the video beside the present one: old, split or new
let shown = 'both';                                        // the disc or what is outside, alone, while one adjusts it
let zoom = 0, centre = [.5, .5], splitAt = .5;             // 0 is the whole picture, 1 every pixel of it, 2 twice as large
let rate = 1;                                              // how fast it plays here, compared with the video
let film = null;                                           // the adjustments of the video: {sharpening, color}
let saved = null, unsaved = false;                         // the adjustments of the day, and whether the panel has others
let also = new Map();                                      // settings key -> the frames that have a picture with them outside the stage's folder

const kept = () => s.frames.flatMap((f, i) => f.verdict.keep ? [i] : []);
/** The frames that are played: those of the video, or those that would be in it now. */
const reel = () => tab === 'done' ? s.frames.flatMap((f, i) => f.in_video ? [i] : []) : kept();
/** Left out by SunLapse: it is shown as it was recorded, because there one sees why. */
const rejected = f => !f.verdict.keep && !f.verdict.by_user;
const differs = () => !!s.video && !(same(film.sharpening, look.sharpening) && same(film.color, look.color));
const comparable = i => tab !== 'done' && !cropping() && (showing === 'processed' || showing === 'calibrated') && !rejected(s.frames[i]) && differs();
const mode = i => !comparable(i) ? 'new' : holding ? 'old' : compare;
/** The disc or its surroundings alone: only while the Sun is adjusted in two parts. */
const partly = () => shown !== 'both' && tab === 'look' && s.subject === 'sun' && !!look.sharpening.outside;

// ---- the drafts ------------------------------------------------------------------------------------------------------------------
const sets = new Map();                                    // what the Rust side told about each draft, by what it was asked with
let asked = null, drafter = 0, drafting = false, roll = false;
const step = () => showing === 'stack' || showing === 'faint' ? 'processed' : showing;
const askFor = (l, show = step()) => JSON.stringify({ show, ...(show !== 'aligned' && { sharpening: l.sharpening }), ...(show === 'processed' && { color: l.color }) });
/** The drafts that are of use now, the most urgent first. */
function needed() {
  if (!s || tab === 'done' || !kept().length) return [];
  const now = askFor(saved), m = mode(at);
  return m === 'old' ? [askFor(film), now] : m === 'split' ? [now, askFor(film)] : [now];
}
const present = () => s && saved ? sets.get(askFor(saved)) : null;
const read = new Set();                                    // the frames of which a small picture can be made with any adjustments
/** Has them made, one after the other, and looks how far they are. */
function draft(wait = 0) { clearTimeout(drafter); drafter = setTimeout(draftStep, wait); }
async function draftStep() {
  if (!s || drafting) return;
  const q = needed().find(q => { const d = sets.get(q); return !d || d.turn !== turn || d.running; }); if (!q) return;
  const date = s.date, mine = turn, going = asked === q && sets.get(q)?.turn === turn; let v = null;
  drafting = true;
  try { v = going ? await call('draft_work', { date }) : await call('draft', { date, ...JSON.parse(q), at }); } catch (e) { if (s?.date === date) fail(e); }
  drafting = false;
  if (s?.date !== date) return draft();
  if (!v) return;                                          // the next change asks again
  if (v.error) fail(v.error);
  if (v.reading && read.size === s.frames.length) read.clear(); // they are read again
  for (const i of v.reading ? v.ready : s.frames.keys()) read.add(i);
  asked = q; sets.delete(q); sets.set(q, { ...v, show: JSON.parse(q).show, ready: new Set(v.ready), missing: new Set(v.missing), turn: mine }); drop(sets, 4);
  if (roll && (v.ready.length || !v.running)) { roll = false; if (v.ready.length && !calm.matches) play(true); }
  if (!playing) { show(); see(); }
  if (!v.reading) lazy();
  draft(v.running ? 200 : 0);
}
/** The nearest frame that has a picture in a draft, or -1. */
function nearest(d, i) {
  if (!d?.ready.size) return -1;
  for (let k = 0; k < s.frames.length; k++) for (const j of [i + k, i - k]) if (d.ready.has(j) && (!k || s.frames[j].verdict.keep)) return j;
  return -1;
}

// ---- where a picture comes from ---------------------------------------------------------------------------------------------------
const address = (i, what, key, how) => `${pictures}${encodeURIComponent(s.date)}/${encodeURIComponent(s.frames[i].name)}/${what}/${key}${how ? '?' + how : ''}`;
/** A picture: of which frame, what it is, which cut it has (the draft's, a file's or the recorded one), and whether it has every pixel. */
const pictureOf = (i, kind, cut, large, what, key, how) => { const url = address(i, what, key, how); return { i, kind, cut, large, url, key: `${url}#${edition}` }; };
function recorded(i, large) {
  const faint = showing === 'faint', quick = !large && !faint && read.has(i); // the draft's small one, once it has read it
  return pictureOf(i, 'recorded', 'stack', large, quick ? 'small' : 'stack', '-', [large && 'full', faint && 'contrast'].filter(Boolean).join('&'));
}
const made = (i, key) => !!key && (s.frames[i].processed === key || !!also.get(key)?.has(i));
/** The finished picture in its file, if there is one. */
function filed(i, large) {
  const both = [s.keys.new.processed, s.keys.video?.processed]; if (tab === 'done') both.reverse();
  const key = both.find(k => made(i, k)) ?? s.frames[i].processed;
  return key ? pictureOf(i, 'filed', 'file', large, 'processed', key, large ? 'full' : '') : null;
}
/** The frame made now with these adjustments: with every pixel, or small, which follows the hand. */
function live(i, l, large, more) {
  const a = { date: s.date, frame: s.frames[i].name, show: step(), sharpening: l.sharpening, color: l.color, ...(large ? { full: true } : { small: true }), ...(partly() && { shown }), ...more };
  return { i, kind: 'live', cut: 'draft', large, live: a, key: JSON.stringify([a, edition, s.subject, s.field, s.colors?.joined, s.average?.minutes && s.average.minutes + s.frames.map(f => +f.verdict.keep).join(''), s.videos?.new && [s.videos.how, isStacked(i)]]) };
}
/** The same while an adjustment moves: the draft waits for it. */
const asTrial = p => ({ ...p, live: { ...p.live, trying: true } });
const broken = new Set();                                  // the ones that could not be made
const withPixInsight = l => showing === 'processed' && !!l.color.pixinsight;
function source(i, large, old) {
  if (tab === 'done') return filed(i, large) ?? recorded(i, large);
  if (showing === 'stack' || showing === 'faint' || rejected(s.frames[i])) return recorded(i, large);
  const l = old ? film : look;
  if (withPixInsight(l) && !unsaved && made(i, old ? s.keys.video?.processed : s.keys.new.processed)) return { ...filed(i, large), kind: 'tried' };
  if (large) { const p = live(i, l, true); return broken.has(p.key) ? filed(i, true) ?? recorded(i, true) : p; }
  const d = sets.get(askFor(old ? film : saved)), has = !!d?.ready.has(i);
  if (d && !d.running && !has) return filed(i, false) ?? recorded(i, false);
  if (!playing && read.has(i) && (!has || partly())) return live(i, l, false);
  return drafted(nearest(d, i), d) ?? former(i);
}
const drafted = (i, d) => i < 0 ? null : pictureOf(i, 'draft', 'draft', false, 'draft', d.id);
/** A frame as it was before the look was changed: it is there at once. */
function former(i) { const d = [...sets.values()].reverse().find(d => d.show === step() && d.ready.size); return drafted(nearest(d, i), d); }

const caches = { quick: { blobs: new Map(), maps: new Map(), keep: [1700, 64] }, large: { blobs: new Map(), maps: new Map(), keep: [40, 14] }, part: { blobs: new Map(), maps: new Map(), keep: [8, 3] } };
const GIVEN_UP = 'Another adjustment came first.';           // the whole picture of the one before is not wanted any more
const cacheOf = p => caches[p.live?.area ? 'part' : p.large ? 'large' : 'quick'];
function blob(p) {
  const c = cacheOf(p);
  if (!c.blobs.has(p.key)) {
    const slow = AbortSignal.timeout(p.live ? 60000 : 15000), get = async u => { const r = await fetch(u, { signal: slow }); if (!r.ok) throw await r.text(); return r.blob(); };
    const b = (p.live ? call('live', p.live).then(v => { if (v.given_up) throw GIVEN_UP; if (!p.live.area) learn(p, v); return get(address(p.i, 'live', v.id)).then(b => Object.assign(b, { area: v.area })); }) : get(p.url))
      .catch(e => { throw slow.aborted ? 'The picture does not arrive. Is the drive it is on connected and awake?' : e; });
    b.catch(() => c.blobs.delete(p.key));
    c.blobs.set(p.key, b); drop(c.blobs, c.keep[0]);
  }
  return c.blobs.get(p.key);
}
function bitmap(p) {
  const c = cacheOf(p), b = blob(p); let m = c.maps.get(p.key);
  if (m) c.maps.delete(p.key);                             // the ones used last are kept longest
  else {
    m = { ready: null, promise: b.then(async b => (m.ready = Object.assign(await createImageBitmap(b), { area: b.area }))) }; // of a part: where it lies
    m.promise.catch(() => c.maps.delete(p.key));
  }
  c.maps.set(p.key, m); drop(c.maps, c.keep[1], o => o.promise.then(x => x.close(), () => {}));
  return m.promise;
}
const there = p => cacheOf(p).maps.get(p.key)?.ready;
/** What is drawn for a frame: its picture and, for the comparison, the one with the look of the video. */
function layer(i, large) {
  const m = mode(i), main = source(i, large, m === 'old'), old = m === 'split' ? source(i, large, true) : null;
  return main && { i, main, old, sign: `${main.key} ${old?.key ?? ''}` };
}
const load = l => Promise.all([bitmap(l.main), l.old && bitmap(l.old)]);
const ready = l => !!l && !!there(l.main) && (!l.old || !!there(l.old));

let facts = { i: -1 };                                     // the histograms of the frame that was made last, for behind the curves
const roughs = new Set();                                  // the pictures that were made from a rough picture of a video
function learn({ i, key }, v) {
  if (v.rough) roughs.add(key);
  const color = v.before_color.even.length ? v.before_color : facts.i === i ? facts.color : null;
  facts = { i, sharpening: v.before_tone, color };
  if (i === at) editors.forEach(e => e.draw());
}

// ---- showing it ------------------------------------------------------------------------------------------------------------------
let drawn = null, coming = '', still = 0, due = null, waits = false;
function put(l) { drawn = l; paint(); see(); }
/** Shows the frame: at once as it is in the draft, then with every pixel. */
function show() {
  if (!s || playing) return;
  if (unsaved) return nudge();
  const l = layer(at, true);
  if (ready(l)) { clearTimeout(still); coming = ''; waits = false; return put(l); }
  const i = at, q = layer(i, false), sign = q?.sign, old = q?.main.kind === 'live' && drawn?.i !== i && former(i);
  if (old) { const o = { i, main: old, old: null, sign: old.key }; load(o).then(() => { if (s && !playing && at === i && drawn?.i !== i) put(o); }, () => {}); }
  if (q && drawn?.sign !== sign && drawn?.upTo !== l.sign && !(drawn?.main.large && drawn.i === at && coming === l.sign)) {
    if (ready(q)) put(q); else load(q).then(() => { if (s && !playing && !unsaved && !(drawn?.i === at && drawn.main.large && ready(layer(at, true))) && layer(at, false)?.sign === sign) put(q); }, () => {});
  }
  enlarge(l, 150);
}
/** Brings every pixel of it, when the hand has been still for a moment. */
function enlarge(l, wait) {
  if (coming === l.sign) return;
  clearTimeout(still); coming = l.sign; waits = false;
  const bring = async () => {
    clearTimeout(still); due = null;
    const slow = setTimeout(() => { waits = true; see(); }, 250); let bad = null;
    try { await load(l); } catch (e) { bad = e; }
    clearTimeout(slow);
    if (coming !== l.sign) return;
    coming = ''; waits = false; if (!s || playing) return;
    if (bad === GIVEN_UP) return enlarge(l, 220);
    if (!bad) put(l);
    else if (l.main.live && !broken.has(l.main.key)) { broken.add(l.main.key); if (!filed(at, true)) fail(bad); show(); }
    else { fail(bad); see(); }
  };
  due = bring; still = setTimeout(bring, wait);
}
/** What lies beside the adjusted part is wanted now: one looks somewhere else. */
const hurry = () => { if (drawn?.over) due?.(); };
/** What one sees of the picture while one looks closer, as parts of it: left, top, right, bottom. */
function inView(l) { const [x, y, w, h] = place(l), c = $('picture'); return [-x / w, -y / h, (c.clientWidth - x) / w, (c.clientHeight - y) / h].map(v => +clamp(v, 0, 1).toFixed(5)); }
const costs = [];                                          // milliseconds for a million pixels of such a part, the last few times
const costly = () => costs.length < 5 ? 0 : [...costs].sort((a, b) => a - b)[2]; // one that had to wait for something else does not count
/** While one looks closer at a frame that is there with every pixel, an adjustment changes what is on the screen, also with every pixel. Not if that takes too long. */
async function nudgeSeen(i) {
  if (!zoom || cropping() || drawn?.i !== i || !drawn.main.large || drawn.main.cut !== 'draft' || !ready(drawn)) return false;
  const base = drawn, area = inView(base), b = there(base.main), size = (area[2] - area[0]) * (area[3] - area[1]) * b.width * b.height / 1e6; if (size <= 0 || costly() * size > 250) return false;
  const p = asTrial(live(i, look, true, { area })), upTo = layer(i, true).sign, t = performance.now(); await bitmap(p); costs.push((performance.now() - t) / size); if (costs.length > 5) costs.shift();
  if (s && i === at && !playing && drawn?.main === base.main) put({ ...base, over: p, upTo }); return true;
}
/** While an adjustment moves: a small picture with what the panel has now, some 30 times a second, or a part of the large one. */
const nudge = latest(async () => {
  if (!s || !unsaved || playing) return;
  clearTimeout(still); due = null; coming = ''; waits = false; // the rest of the picture is made after the last change
  if (dialing || dialer) await dialed();
  if (!s || !unsaved) return;
  const i = at, l = rejected(s.frames[i]) ? layer(i, false) : { i, main: asTrial(live(i, look, false)), old: null };
  let seen = false; try { seen = !rejected(s.frames[i]) && await nudgeSeen(i); } catch { /* the small one goes on */ }
  if (!seen) try { await load(l); if (s && i === at && !playing) put(l); } catch { /* the one with every pixel tells what is wrong */ }
  if (s && unsaved && !playing && i === at && !pressed) enlarge(layer(at, true), seen ? 900 : 220); // not while the slider is held: it would only wait for this
});
/** Another day, or its pictures were made again. */
function forget() { sets.clear(); asked = null; drawn = null; coming = ''; clearTimeout(still); waits = false; facts = { i: -1 }; broken.clear(); roughs.clear(); read.clear(); for (const c of Object.values(caches)) c.blobs.clear(); }

// ---- drawing it ------------------------------------------------------------------------------------------------------------------
/** What all kept frames share now, as parts of the draft's picture: left, top, right, bottom. */
const areaOf = () => [...sets.values()].at(-1)?.area ?? [0, 0, 1, 1];
const smallerArea = () => { const [l, t, r, b] = areaOf(); return l > .002 || t > .002 || r < .998 || b < .998; };
/** The size of the pictures that are there, if they stay; otherwise what it would be now, which is known to a pixel or two. */
const sizeNow = () => s.size.aligned && !stepOf('align').todo ? s.size.aligned : s.size.now;
/** How many pixels wide the picture is with all of them. */
function widthOf(l) {
  const p = l.main, a = areaOf();
  if (p.cut === 'draft') return p.large ? there(p)?.width ?? s.size.now.w : s.size.now.w / (a[2] - a[0]);
  return p.cut === 'stack' ? s.size.stack.w : (s.size.aligned ?? s.size.now).w;
}
/** Where the picture goes, in CSS pixels: left, top, width, height. */
function place(l, zoomed = zoom) {
  const c = $('picture'), w = c.clientWidth, h = c.clientHeight, b = there(l.main);
  if (cropping()) {                                        // the picture and the frame on it, both whole
    const [ax, ay, aw, ah] = inner([0, 0, b.width, b.height], l), [fx, fy, fw, fh] = cropOf(aw, ah), x = Math.min(0, ax + fx), y = Math.min(0, ay + fy), W = Math.max(b.width, ax + fx + fw) - x, H = Math.max(b.height, ay + fy + fh) - y;
    const k = Math.min((w - 36) / W, (h - 36) / H); return [(w - W * k) / 2 - x * k, (h - H * k) / 2 - y * k, b.width * k, b.height * k];
  }
  if (!zoomed) { const k = Math.min(w / b.width, h / b.height); return [(w - b.width * k) / 2, (h - b.height * k) / 2, b.width * k, b.height * k]; }
  const W = Math.floor(widthOf(l)) * zoomed, H = W * b.height / b.width, put = (view, all, mid) => all <= view ? (view - all) / 2 : clamp(view / 2 - mid * all, view - all, 0);
  return [put(w, W, centre[0]), put(h, H, centre[1]), W, H];
}
/** The part of a drawn picture that will be in the video. */
function inner([x, y, w, h], l) {
  if (l.main.cut !== 'draft') return [x, y, w, h];
  const [a, b, c, d] = areaOf(); return [x + a * w, y + b * h, (c - a) * w, (d - b) * h];
}
function paint() {
  const c = $('picture'), g = c.getContext('2d'), r = devicePixelRatio, W = c.clientWidth, H = c.clientHeight, w = Math.round(W * r), h = Math.round(H * r);
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, W, H);
  const l = drawn, a = l && there(l.main), b = l?.old && there(l.old), cut = !!a && cropping();
  $('split').hidden = !b; $('crop').hidden = !cut; c.classList.toggle('zoom', !!zoom && !cut);
  if (l && !a && !playing) { coming = ''; drawn = null; show(); } // it was let go to make room
  if (!a) return lay();
  g.imageSmoothingQuality = 'high';
  const p = place(l), [x, y, iw, ih] = inner(p, l);
  if (cut) { const [fx, fy, fw, fh] = cropOf(iw, ih); g.fillStyle = '#000'; g.fillRect(x + fx, y + fy, fw, fh); frame(x + fx, y + fy, fw, fh); }
  g.drawImage(a, ...p);
  const over = l.over && there(l.over);
  if (over) { const [x0, y0, x1, y1] = over.area; g.drawImage(over, p[0] + x0 * p[2], p[1] + y0 * p[3], (x1 - x0) * p[2], (y1 - y0) * p[3]); }
  if (b) { g.save(); g.beginPath(); g.rect(0, 0, W * splitAt, H); g.clip(); g.clearRect(0, 0, W, H); g.drawImage(b, ...p); g.restore(); }
  if (tab !== 'done' && l.main.cut === 'draft' && smallerArea()) { // what is outside will not be in the video
    g.beginPath(); g.rect(0, 0, W, H); g.rect(x, y, iw, ih); g.fillStyle = '#000000a0'; g.fill('evenodd');
    if (!cut) { g.strokeStyle = '#f0c04a'; g.lineWidth = 1.5; g.strokeRect(x, y, iw, ih); }
  }
  lay();
}

// ---- what lies on it ---------------------------------------------------------------------------------------------------------------
/** Tells what one sees, and what it is good for. */
function see() {
  if (!s) return;
  const box = $('see'), d = present(), f = s.frames[at], p = drawn?.main, points = measuring && !cannot(); box.hidden = !p || cropping() || points && (!tool || tool === 'north'); $('wait').hidden = !!p;
  if (!p) return waiting('Making a small draft', d?.part);
  if (box.hidden) return;
  const night = s.videos?.new, own = p.kind === 'draft' || p.kind === 'live' && !p.large, old = mode(at) === 'old';
  // of a video there may be a few pictures laid on each other, a stack made in another way for the video that is there, or one made for trying
  const rough = night && (own ? s.frames[p.i].rough && !s.frames[p.i].in_video : roughs.has(p.key)), now = trialNow()?.frame === f.name;
  // the stack is there, but what one sees was made before
  const late = night && !own && isStacked(p.i) && (rough || coming && coming !== drawn.sign);
  let kind = own || waits ? 'draft' : 'full', a, b;
  if (points) [kind, a, b] = ['full', ...toolSays()];
  else if (tab === 'done') [a, b] = ['The finished video', behind() ? 'Your latest changes are not in it.' : 'Every frame, as it is in the file.'];
  else if (rejected(f) && !playing) [kind, a, b] = ['out', `Left out: ${lower(cause(f))}`, showing === 'faint' ? 'As it was recorded, with more contrast.' : 'As it was recorded.'];
  else if (!f.verdict.keep && !playing) [kind, a, b] = ['out', 'Left out by you', 'The video goes on without it.'];
  else if (showing === 'faint') [a, b] = ['Faint tiles and smudges', 'As it was recorded, with much more contrast.'];
  else if (showing === 'stack') [a, b] = ['As it was recorded', night ? 'A few pictures of this video.' : 'The stack, before anything is done to it.'];
  else if (p.kind === 'filed') [a, b] = coming ? ['As it is in the video', 'One moment…'] : ['The finished picture', night ? 'The video of this frame is not there.' : 'The stack of this frame is not there.'];
  else if (p.kind === 'recorded') [a, b] = ['As it was recorded', 'More could not be made of this frame.'];
  else if (old) [a, b] = ['As it is in the video', own ? 'Draft, small and quick.' : 'Every pixel, with the look of the video.'];
  else if (partly() && !playing) [a, b] = [shown === 'disc' ? 'Only the disc' : 'Only what is outside', 'To adjust it. The video has both.'];
  else if (withPixInsight(look) && p.kind !== 'tried') [a, b] = [look.color.pixinsight.alone ? 'The color is a stand-in' : 'Still without PixInsight', `PixInsight ${look.color.pixinsight.alone ? 'colors it' : 'does its part'} when the video is made.${playing ? '' : ' Try it on this frame in the panel.'}`];
  else if (own && d?.running && !waits && !unsaved) [a, b] = [`Draft, ${Math.round(d.part * 100)} % ready`, 'It plays already, a little rougher.'];
  else if (own) [a, b] = rough ? ['Rough draft, a few pictures of each', byItself() ? 'Shows motion and bad videos. Stop to see one stacked.' : 'Shows motion and bad videos.'] : waits ? ['Every pixel…', 'It comes in a moment.'] : ['Draft, small and quick', playing ? 'Shows motion, clouds, edges, color. Stop to see every pixel.' : 'Every pixel comes in a moment.'];
  else if (night && !isStacked(p.i)) [a, b] = [now ? 'Stacking this one video…' : rough ? 'Rough, a few pictures of this video' : 'With the stack of the video', now ? `About ${seconds(s.videos.seconds_each)}. ${rough ? 'This is the rough one.' : 'This one has the old way.'}` : rough ? 'All of it is stacked when the video is made.' : 'The new way comes when the video is made.'];
  else if (late) [a, b] = [rough ? 'Rough, a few pictures of this video' : 'With the stack from before', 'The new stack is ready. One moment…'];
  else if (drawn.over && !night) [a, b] = ['What you see, every pixel', 'The rest of the picture follows when you pause.'];
  else [a, b] = night && s.frames[p.i].rough ? ['Trial stack of this video, every pixel', 'Judge detail and grain here. Play shows the motion.'] : [p.kind === 'tried' ? 'This frame, colored by PixInsight' : 'This frame, every pixel', showing === 'processed' ? 'As it will be in the video. Play shows the motion.' : `${big(SHOWS[showing])}. The video gets all steps.`];
  box.dataset.kind = kind; if (box.dataset.sign === a + b) return;
  box.dataset.sign = a + b; box.replaceChildren(el('b', { textContent: a }), el('span', { textContent: b }));
}
function waiting(t, part, note) {
  const w = $('wait'); w.hidden = false;
  fillIn(w, String([part == null, !note]), () => [text(''), part != null && el('div', { className: 'meter' }, el('i')), note && text('', 'soft')]);
  if (w.firstChild.textContent !== t) w.firstChild.textContent = t;
  if (note) w.lastChild.textContent = note;
  if (part != null) w.querySelector('i').style.transform = `scaleX(${clamp(part, 0, 1)})`;
}
const nowAt = () => drawn && ready(drawn) ? place(drawn)[2] / widthOf(drawn) : 1;
function tools() {
  const box = $('tools'), cut = cropping(), done = tab === 'done', two = comparable(at) && !measuring, f = s.frames[at], can = !measuring && (!done || f.in_video), ruler = !measuring && !!s.overlay && (done || tab === 'look'), has = ruler && !isBlank(laid), hides = mem.glass === false, stack = !measuring && couldTry();
  fillIn(box, JSON.stringify([two, cut, done, !!zoom, can, measuring, ruler, has, hides, stack, s.editor]), () => cut ? [] : [
    two && el('div', { id: 'compare', className: 'seg', role: 'group', aria: { label: 'Compare with the video' } }, [['old', 'Old', 'As it is in the video (hold B)'], ['split', 'Split', 'Old on the left, new on the right, with a line to drag'], ['new', 'New', 'With your changes']]
      .map(([v, textContent, title]) => el('button', { textContent, title, data: { v, id: 'compare ' + v }, onclick: () => { compare = v; tools(); show(); draft(); } }))),
    zoom && el('div', { id: 'size', className: 'seg', role: 'group', aria: { label: 'Size' } }, el('button', { title: 'Smaller (−)', aria: { label: 'Smaller' }, data: { id: 'smaller' }, onclick: () => closer(.8) }, icon('minus')), el('button', { id: 'zoom-now', className: 'num', title: 'Every pixel', data: { id: 'pixels' }, onclick: () => zoomTo(1) }), el('button', { title: 'Larger (+)', aria: { label: 'Larger' }, data: { id: 'larger' }, onclick: () => closer(1.25) }, icon('plus'))),
    el('button', { title: zoom ? 'Z, or double-click the picture' : 'Every pixel, at the same place in all frames (Z, or double-click the picture)', data: { id: 'zoom' }, onclick: () => zoomTo(zoom ? 0 : 1) }, icon('zoom'), zoom ? 'Whole picture' : 'Closer'),
    !done && !measuring && el('select', { id: 'show-as', aria: { label: 'What the picture shows' }, data: { id: 'show' }, onchange: e => showAs(e.target.value) }, Object.entries(SHOWS).map(([value, t]) => el('option', { value, textContent: 'Show ' + t }))),
    stack && el('button', { title: `Shows this video as it will be in the timelapse. It takes ${about(s.videos.seconds_each)}`, data: { id: 'stack this' }, onclick: stackThis }, icon('plus'), 'Stack this video'),
    can && el('button', { title: `${s.editor ? `Opens this frame in ${s.editor}, or saves it` : 'Saves this frame'} as a file with its full depth. It needs no video`, data: { id: 'one' }, onclick: () => oneFrame() }, icon('out'), el('span', { className: 'cut', textContent: s.editor ? `Frame to ${s.editor}…` : 'Save this frame…' })),
    ruler && el('div', { className: 'both' }, el('button', { title: 'The Earth for scale, heights, distances and places (M)', data: { id: 'measure' }, onclick: () => measure(true) }, icon('ruler'), 'Measure'),
      has && el('button', { title: hides ? 'Show the measurements' : 'Hide the measurements', aria: { label: hides ? 'Show the measurements' : 'Hide the measurements' }, data: { id: 'glass' }, onclick: () => { keep('glass', hides); tools(); paint(); } }, icon(hides ? 'closed' : 'eye'))),
  ]);
  for (const b of all('#compare button')) b.setAttribute('aria-pressed', b.dataset.v === mode(at));
  if ($('show-as')) $('show-as').value = showing;
  if ($('zoom-now')) $('zoom-now').textContent = `${Math.round(zoom * 100)} %`;
}
function showAs(v) { showing = v; if (playing) play(false); refresh(); draft(); }

// ---- playing ---------------------------------------------------------------------------------------------------------------------
let playList = null, filling = 0;
function play(on) {
  const order = on && s ? reel() : [];
  playing = order.length > 1; playList = order; roll = false;
  $('play').classList.toggle('on', playing); $('play').setAttribute('aria-label', playing ? 'Stop' : 'Play');
  if (!playing) { refresh(); return; }
  from = null; toast(); clearTimeout(still); coming = ''; waits = false; if (tab === 'done') fill(); refresh();
  let due = performance.now(), n = Math.max(0, order.findIndex(i => i >= at));
  const next = now => {
    if (!playing || playList !== order || !s) return;
    const large = tab === 'done' && !!zoom, ahead = k => layer(order[(n + k) % order.length], large), gap = 1000 / (s.fps * rate);
    for (let k = 1; k <= (large ? 4 : 8); k++) { const l = ahead(k); if (l && !ready(l)) load(l).catch(() => {}); }
    const l = ahead(1);
    if (now >= due && ready(l)) { n = (n + 1) % order.length; at = order[n]; put(l); foot(); due = Math.max(due + gap, now - gap); }
    requestAnimationFrame(next);
  };
  requestAnimationFrame(next);
}
/** Fetches the pictures of the finished video from the present one on, so that playing does not wait for the disk. */
async function fill() {
  const mine = ++filling, order = reel(), k = Math.max(0, order.findIndex(i => i >= at)), todo = order.slice(k).concat(order.slice(0, k));
  await Promise.all(Array.from({ length: 4 }, async () => { while (todo.length && mine === filling && s && tab === 'done') { const p = filed(todo.shift(), false); try { if (p) await blob(p); } catch { return; } } }));
}
function go(i, extend) {
  if (playing) play(false);
  if (extend) from ??= at; else from = null;
  at = clamp(i, 0, s.frames.length - 1);
  if (from === at) from = null;
  if (!extend) toast();
  refresh();
}

// ---- zooming, moving, comparing ---------------------------------------------------------------------------------------------------
let aimed = null;
/** Shows the picture k times as large as it is, keeping the place under the pointer where it is. 0 is the whole picture. */
function zoomTo(k, e) {
  if (!s || cropping()) return;
  if (k && ready(drawn)) {
    const b = $('picture').getBoundingClientRect(), [x, y, w, h] = place(drawn), W0 = widthOf(drawn), now = w / W0, fit = place(drawn, 0)[2] / W0;
    k = clamp(k, Math.min(fit, 1), 8); if (k < now && k <= fit * 1.01) k = 0;
    const p = e ? [e.clientX - b.left, e.clientY - b.top] : [b.width / 2, b.height / 2], time = performance.now();
    // while one goes on zooming at a place, it is the same point of the picture, also where the edge did not let it stay under the pointer
    let at = [clamp((p[0] - x) / w, 0, 1), clamp((p[1] - y) / h, 0, 1)];
    if (aimed && time - aimed.time < 500 && Math.hypot(p[0] - aimed.p[0], p[1] - aimed.p[1]) < 3) at = aimed.at;
    aimed = { p, at, time };
    if (k) { const W = W0 * k, H = W * h / w; middle([at[0] + (b.width / 2 - p[0]) / W, at[1] + (b.height / 2 - p[1]) / H], W, H); }
  }
  zoom = k; costs.length = 0; tools(); if (!playing) { paint(); show(); hurry(); }
}
/** Sets what is in the middle of the view, as far as the picture goes. */
function middle(c, w, h) { const half = [$('picture').clientWidth / 2 / w, $('picture').clientHeight / 2 / h]; centre = c.map((c, i) => half[i] >= .5 ? .5 : clamp(c, half[i], 1 - half[i])); }
const closer = (k, e) => cropping() ? cropBy(k) : zoomTo(nowAt() * k, e);
function hold(on) { if (holding === on) return; holding = on; if (s && comparable(at)) { tools(); show(); draft(); } }

const pic = $('picture'), stage = $('stage'); let grab = null, pinch = 0, onLogo = false;
pic.onpointerdown = e => { if (zoom && ready(drawn) && !cropping() && !e.button) { const [, , w, h] = place(drawn); grab = [e.clientX + centre[0] * w, e.clientY + centre[1] * h, w, h]; pic.setPointerCapture(e.pointerId); } };
pic.onpointermove = e => {
  pic.last = e; if (!grab) return;
  const [x, y, w, h] = grab; middle([(x - e.clientX) / w, (y - e.clientY) / h], w, h); if (!playing) { paint(); hurry(); }
};
pic.onpointerup = pic.onpointercancel = () => (grab = null); pic.onpointerleave = () => (pic.last = null);
stage.ondblclick = e => { if (s && !cropping() && !e.target.closest('button, select, #crop')) zoomTo(zoom ? 0 : 1, e); };
// two fingers on a trackpad: a Mac tells the size, Windows sends a wheel with Ctrl
stage.addEventListener('gesturestart', e => { e.preventDefault(); if (!s) return; onLogo = cropping() && e.target === mark; pinch = onLogo ? marked().size : cropping() ? zoomOut() : nowAt(); });
stage.addEventListener('gesturechange', e => { e.preventDefault(); if (s && pinch) onLogo ? logoTo(pinch * e.scale) : cropping() ? cropBy(pinch * e.scale / zoomOut()) : zoomTo(pinch * e.scale, e); });
stage.addEventListener('gestureend', e => { e.preventDefault(); pinch = 0; });
stage.addEventListener('wheel', e => {
  if (!s) return;
  e.preventDefault(); const unit = e.deltaMode ? 16 : 1, k = Math.exp(-clamp(e.deltaY * unit, -30, 30) * .01);
  if (e.ctrlKey || e.metaKey) return pinch ? null : cropping() && e.target === mark ? logoTo(marked().size * k) : closer(k, e);
  if (cropping() || !zoom || !ready(drawn)) return;
  const [, , w, h] = place(drawn); middle([centre[0] + e.deltaX * unit / w, centre[1] + e.deltaY * unit / h], w, h); if (!playing) { paint(); hurry(); }
}, { passive: false });
const touches = new Map(); let apart = 0;                  // two fingers on the screen itself
stage.addEventListener('pointerdown', e => { if (e.pointerType === 'touch') { touches.set(e.pointerId, e); apart = 0; if (touches.size > 1) grab = null; } }, true);
stage.addEventListener('pointermove', e => {
  if (!touches.has(e.pointerId)) return;
  touches.set(e.pointerId, e); if (touches.size !== 2) return;
  const [a, b] = [...touches.values()], d = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
  if (apart) closer(d / apart, { clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2 });
  apart = d; e.stopPropagation();
}, true);
for (const n of ['pointerup', 'pointercancel']) addEventListener(n, e => { touches.delete(e.pointerId); apart = 0; }, true);
const line = $('split').querySelector('input');
const setSplit = x => { splitAt = clamp(x, .02, .98); line.value = splitAt * 100; $('split').style.setProperty('--x', splitAt * 100 + '%'); paint(); };
line.onpointerdown = e => { e.preventDefault(); line.focus({ preventScroll: true }); line.setPointerCapture(e.pointerId); const b = pic.getBoundingClientRect(); line.onpointermove = m => setSplit((m.clientX - b.left) / b.width); };
line.onpointerup = line.onpointercancel = () => (line.onpointermove = null); line.oninput = () => setSplit(line.value / 100);
