'use strict';
// What is what: the buttons of a station that matter, in the order in which one uses them, and the way to the video in four pictures.
const seenBy = q => [...document.querySelectorAll(q)].filter(e => e.getClientRects().length && getComputedStyle(e).visibility !== 'hidden');
const byId = id => { const e = named(id); return e ? [e] : []; };
const onAhead = () => { const f = onward(); return f && [() => seenBy('#then .ahead'), f.id === 'next' ? `The bright button always leads on. Here it takes you to ${STATION[f.to]}.` : f.id === 'run' ? s.video ? 'This brings your changes into the video. Only what they need is made again.' : 'This makes everything in one go. Nothing is made before you press it.' : 'This is what is being made now. You can stop it, and go on later.', f.to ?? 'done']; };
const wayBack = () => { const to = backward(); return to && [() => seenBy('#back .back'), 'This leads back. Nothing is lost by it.', to]; };
/** For each station what is pointed at: [where it is, what it does, whose color if not that of the station]. */
const TOUR = {
  stacks: () => [[() => seenBy('.ways'), 'The same moment, stacked in different ways. Click on the one that you like best.'], [() => seenBy('#panel .three'), 'Compare them on other videos of the night, too.'], onAhead()],
  frames: () => [[() => seenBy('#play, #time'), 'Play your day. Drag along the line to go to any moment.'], [() => seenBy('#problem, #leave'), 'Go to the next poor frame, and leave it out. Press the same button again to take it back.'],
    [() => seenBy('#panel .group').slice(0, 1), those(rejected).length ? 'These are out already, with the reason. A click shows one, and “Take back” brings it in again.' : 'Here you see what SunLapse found out about your day.'], onAhead()],
  look: () => [[() => seenBy('.looks'), 'Begin with the look that you like best.'], [() => seenBy('#panel .slide'), 'Then move the sliders. The picture follows at once.'], [() => seenBy('#panel .three'), 'Is it good on a sharp and on a poor frame? Then it is good for all.'],
    [() => seenBy('#tools > *'), 'Look closer, compare, or measure how large something is.', 'tools'], wayBack(), onAhead()],
  video: () => [[() => seenBy('#panel .pace'), 'How fast the day goes by. Press play to see it.'], [() => seenBy('#panel .copy'), 'Tick the copies that you want, for a phone or a post. The full video is always made.'], wayBack(), onAhead()],
  done: () => [[() => seenBy('#panel .file').slice(0, 1), 'Your video is a file. Show it, play it, or send it to somebody.'], [() => seenBy('#panel .links'), 'More that you can do with it, whenever you like.'],
    [() => seenBy('#path .st').slice(0, -1), 'To change something, go back to any of these. The video stays as it is until you update it.'], onAhead()],
};
const NS = 'http://www.w3.org/2000/svg', drawn2 = (tag, props) => { const e = document.createElementNS(NS, tag); for (const k in props) e.setAttribute(k, props[k]); return e; };
/** The box around some elements, as far as it can be seen. */
function around(list) {
  const p = $('panel').getBoundingClientRect(), l = list.map(e => { const b = e.getBoundingClientRect(), inside = $('panel').contains(e), t = inside ? Math.max(b.top, p.top + 6) : b.top, u = inside ? Math.min(b.bottom, p.bottom - 6) : b.bottom; return { x: b.left, y: t, r: b.right, b: u }; }).filter(b => b.b - b.y > 16 && b.r > b.x);
  if (!l.length) return null;
  const x = Math.min(...l.map(b => b.x)) - 5, y = Math.min(...l.map(b => b.y)) - 5; return { x, y, w: Math.max(...l.map(b => b.r)) + 5 - x, h: Math.max(...l.map(b => b.b)) + 5 - y };
}
/** Puts the notes beside what they speak of: under the line that guides, over the line of the day, and else left of the panel. */
function pointAt() {
  const box = $('tour'), W = innerWidth, H = innerHeight, st = $('stage').getBoundingClientRect(), foot = $('foot').getBoundingClientRect();
  const narrow = $('tools').getBoundingClientRect().left < 580;    // no room for a note beside the buttons on the picture
  const items = TOUR[tab]().filter(Boolean).map(([where, words, of]) => ({ words, of: of ?? tab, tools: of === 'tools', at: around(where()) })).filter(i => i.at && !(i.tools && narrow)); for (const i of items) if (i.tools) i.of = tab;
  const holes = items.map(({ at: a }) => { const r = 9; return `M${a.x + r} ${a.y}h${a.w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${a.h - 2 * r}a${r} ${r} 0 0 1 ${-r} ${r}h${2 * r - a.w}a${r} ${r} 0 0 1 ${-r} ${-r}v${2 * r - a.h}a${r} ${r} 0 0 1 ${r} ${-r}z`; });
  const svg = drawn2('svg', { width: W, height: H, 'aria-hidden': 'true' }), lines = drawn2('g', {}), mask = drawn2('mask', { id: 'open-to-see' }), here = seenBy('#path [aria-current]')[0]?.getBoundingClientRect();
  mask.append(drawn2('rect', { width: W, height: H, fill: '#fff' }), ...holes.map(d => drawn2('path', { d, fill: '#000' })), ...here ? [drawn2('rect', { x: here.x, y: here.y, width: here.width, height: here.height, rx: 6, fill: '#000' })] : []);
  svg.append(mask, drawn2('rect', { class: 'dim', width: W, height: H, mask: 'url(#open-to-see)' }));
  items.forEach((i, k) => lines.append(drawn2('path', { class: 'ring', d: holes[k], 'data-station': i.of })));
  const notes = items.map((i, k) => el('li', { className: 'say', data: { station: i.of } }, el('i', { className: 'nr', textContent: k + 1 }), el('span', { textContent: i.words })));
  const head = el('div', { className: 'what', data: { station: tab } }, el('h2', {}, el('i', { className: 'nr', textContent: stations().indexOf(tab) + 1 }), STATION[tab]), el('p', { textContent: 'What is what here, in the order you need it.' }), el('button', { className: 'got', textContent: 'Got it', autofocus: true }));
  svg.append(lines); box.replaceChildren(svg, head, el('ol', {}, notes)); head.style.left = `${st.left + 22}px`;
  // the column beside the panel holds what is in the panel and the way on; the others are right at their place
  const wide = notes[0]?.offsetWidth ?? 0, aside = $('tools').getBoundingClientRect(), beside = aside.left - wide - 34, room = beside > 2 * 10 + wide, column = [], put = (i, x, y) => { i.x = clamp(x, 10, W - wide - 10); i.y = y; };
  items.forEach((i, k) => {
    i.e = notes[k]; i.h = notes[k].offsetHeight; const a = i.at, middle = a.x + a.w / 2;
    if (a.y >= foot.top - 6) {
      put(i, a.w > W / 2 ? W * .16 : middle - wide / 2, a.y - 20 - i.h);
      if (items.some(({ at: b }) => b.x > st.right - 6 && b.y < i.y + i.h && b.y + b.h > i.y && b.x < i.x + wide)) { // not over what is shown in the panel
        i.x = st.right - wide - 34; for (const o of items.slice(0, k)) if (o.at.y >= foot.top - 6) o.x = clamp(o.x, 10, Math.max(10, i.x - wide - 12));
      }
    }
    else if (a.y + a.h <= st.top + 6 && middle < W * .55) { put(i, a.w > 300 ? Math.min(middle - wide / 2, st.right - 2 * wide - 48) : a.x, a.y + a.h + 20); if (i.x < head.offsetLeft + head.offsetWidth + 20) i.under = true; }
    else if (room && a.x + a.w > aside.left && a.y + a.h <= st.top + 6 && items.some(t => t.tools)) put(i, beside, st.top + 12);
    else if (i.tools) put(i, beside, st.top + 24 + (items.at(-1).h ?? notes.at(-1).offsetHeight));
    else { i.wish = a.y + a.h <= st.top + 6 ? st.top + 14 : a.y + Math.min(a.h / 2, 60) - i.h / 2; column.push(i); }
  });
  column.sort((a, b) => a.wish - b.wish); let y = items.some(t => t.tools) ? aside.bottom + 12 : st.top + 12; const low = st.bottom - 12;
  for (const i of column) { put(i, st.right - wide - 34, Math.max(y, i.wish)); y = i.y + i.h + 10; }
  let end = low; for (const i of [...column].reverse()) { if (i.y + i.h > end) i.y = end - i.h; end = i.y - 10; }
  // the heading is under the label on the picture, if that is there, and in a low window over the note at the line of the day
  const above = Math.max(st.top, $('see').getBoundingClientRect().bottom, ...items.filter(i => i.under).map(i => i.y + i.h)) + 24, under = items.filter(i => i.at.y >= foot.top - 6 && i.x < head.offsetLeft + head.offsetWidth + 10).map(i => i.y);
  head.style.top = `${Math.max(st.top + 10, Math.min(above, ...under.map(y => y - head.offsetHeight - 8)))}px`;
  for (const i of items) {
    i.e.style.left = `${i.x}px`; i.e.style.top = `${i.y}px`; const a = i.at, cx = i.x + wide / 2, cy = i.y + i.h / 2, up = a.y + a.h < i.y, down = a.y > i.y + i.h, side = (column.includes(i) || i.tools) && !up;
    const [x1, y1] = side ? [i.x + wide, cy] : up ? [clamp(a.x + a.w / 2, i.x + 24, i.x + wide - 24), i.y] : [clamp(a.x + a.w / 2, i.x + 24, i.x + wide - 24), i.y + i.h];
    const [x2, y2] = side ? [a.x, clamp(cy, a.y + 8, a.y + a.h - 8)] : [clamp(x1, a.x + 14, a.x + a.w - 14), up ? a.y + a.h : a.y];
    lines.append(drawn2('path', { class: 'lead', 'data-station': i.of, d: side ? `M${x1} ${y1}C${(x1 + x2) / 2} ${y1} ${(x1 + x2) / 2} ${y2} ${x2} ${y2}` : `M${x1} ${y1}C${x1} ${(y1 + y2) / 2} ${x2} ${(y1 + y2) / 2} ${x2} ${y2}` }), drawn2('circle', { class: 'end', 'data-station': i.of, cx: x2, cy: y2, r: 4 }));
  }
}
let goesOn = false;
function tour() {
  if (!s || isOpen() || measuring || !TOUR[tab] || !kept().length) return;
  goesOn = playing || roll; if (playing) play(false); roll = false; $('panel').scrollTop = 0; toast();
  keep('met', { ...mem.met, [tab]: true }); $('tour').showModal(); pointAt(); $('tour').querySelector('.got').focus({ preventScroll: true });
}
$('tour').onclick = () => $('tour').close();
$('tour').addEventListener('close', () => { $('tour').replaceChildren(); if (goesOn && s && !calm.matches) { if (tab === 'done' || present()?.ready.size) play(true); else { roll = true; draft(); } } });
addEventListener('resize', () => { if ($('tour').open) pointAt(); });
/** Shows it by itself the first time that somebody comes to a station, once there is something to see. */
let meeting = 0;
function meet() {
  clearTimeout(meeting); if (!s || !guided() || mem.met?.[tab]) return;
  const here = tab; meeting = setTimeout(() => { if (tab === here && guided() && !mem.met?.[tab] && !isBusy() && !carry && !pressed && !document.hidden) tour(); }, playing ? 2600 : 900);
}

// ---- the way to the video -------------------------------------------------------------------------------------------------------------
const WAY = [['frames', 'Watch your day as a small draft. Leave out what disturbs you.', '<path class="b" d="M8 14h28v36H8zM46 14h28v36H46zM84 14h28v36H84z"/><circle class="w" cx="22" cy="32" r="8"/><circle class="w" cx="98" cy="32" r="8"/><path class="x" d="m51 22 18 20M69 22 51 42"/>'],
  ['look', 'Click on the look you like, then move the sliders.', '<circle class="b" cx="38" cy="32" r="21"/><path class="w" d="M38 11a21 21 0 0 1 0 42z"/><path class="t" d="M72 20h40M72 32h40M72 44h40"/><circle class="b" cx="98" cy="20" r="5"/><circle class="b" cx="83" cy="32" r="5"/><circle class="b" cx="92" cy="44" r="5"/>'],
  ['video', 'Choose the speed, and copies for a phone or a post.', '<rect class="b" x="8" y="13" width="58" height="38" rx="4"/><rect class="w" x="76" y="9" width="24" height="46" rx="5"/><circle class="w" cx="37" cy="32" r="10"/><circle class="b" cx="88" cy="32" r="7"/>'],
  ['done', 'Press “Make the video”, and have a coffee. Then show it to somebody.', '<circle class="b" cx="60" cy="32" r="20"/><path class="t" d="M60 3v4M60 57v4M31 32h-4M93 32h-4M39.500 11.500l2.800 2.800M77.700 49.700l2.800 2.800M80.500 11.500l-2.800 2.800M42.300 49.700l-2.800 2.800"/><path class="w" d="M54 22v20l17-10z"/>']];
const wayThere = () => el('ol', { className: 'way' }, WAY.map(([id, words, art], i) => { const v = drawn2('svg', { viewBox: '0 0 120 64', 'aria-hidden': 'true' }); v.innerHTML = art; return el('li', { data: { station: id } }, v, el('h3', {}, el('i', { className: 'nr', textContent: i + 1 }), STATION[id]), text(words)); }));
