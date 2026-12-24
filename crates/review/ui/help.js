'use strict';
// Help: a short tour of the window, the pages in the browser, and what SunLapse is.
const openPage = page => shell('open_page', { page });
all('[data-page]').forEach(b => (b.onclick = attempt(() => { shut(); return openPage(b.dataset.page); })));

const TOUR = [
  ['#day', 'Choose a day', 'Every day that SkyCtl recorded on a connected drive is in this list, and below it you open a folder with stacks of another program, or with videos. A new day is measured first, then it opens on a sharp frame.'],
  ['#viewer', 'Look closely', () => `${MAC ? 'Pinch on the trackpad' : 'Turn the wheel with Ctrl held'} to zoom, and ${MAC ? 'move with two fingers or drag' : 'drag'} to look around. A double click shows every pixel, and again the whole picture.`],
  ['aside', 'Adjust the picture', 'What you change here is seen at once, on this frame alone. The sharp frames at the top are good ones to adjust on. Color has its own tab.', 'sharpening'],
  ['#time', 'Leave out bad frames', 'Clouds and shaken frames are left out already, in red. Look at the yellow ones with N, and leave out or take back any frame with X. No picture is ever deleted by that.', 'frames'],
  ['#run,#going', 'Make the video', 'All frames are aligned, sharpened, colored and joined to a video in full size. Change something later, and only what is needed is made again.'],
  ['#tab-export', 'Export a copy, if you want one', 'For showing the video somewhere: choose its size, which part of the picture is in it, and a logo. Its pictures can be exported too, with their full depth for PixInsight and other programs.', 'export'],
];
let step4 = -1, tabBefore = 'frames';
function tour(i) {
  const box = $('tour');
  if (i < 0 || i >= TOUR.length || !s) { if (step4 >= 0) { step4 = -1; box.hidden = $('spot').hidden = true; keep('toured', true); setTab(tabBefore); } return; }
  if (step4 < 0) tabBefore = tab;
  shut(); step4 = i; if (playing) play(false);
  const [, title, text, wants] = TOUR[i]; if (wants && wants !== tab) setTab(wants);
  box.querySelector('h2').textContent = title; box.querySelector('p').textContent = typeof text === 'function' ? text() : text; box.querySelector('.soft.num').textContent = `${i + 1} of ${TOUR.length}`;
  const [skip, back, next] = box.querySelectorAll('button'); back.hidden = !i; next.textContent = i === TOUR.length - 1 ? 'Done' : 'Next'; skip.hidden = i === TOUR.length - 1;
  box.hidden = $('spot').hidden = false; tourPlace(); next.focus({ preventScroll: true });
}
function tourPlace() {
  if (step4 < 0) return;
  const box = $('tour'), a = [...document.querySelectorAll(TOUR[step4][0])].find(e => e.offsetParent || e.getClientRects().length)?.getBoundingClientRect(); if (!a) return;
  Object.assign($('spot').style, { left: a.left - 3 + 'px', top: a.top - 3 + 'px', width: a.width + 6 + 'px', height: a.height + 6 + 'px' });
  const w = box.offsetWidth, h = box.offsetHeight, W = innerWidth, H = innerHeight, gap = 14;
  let x = a.left + a.width / 2 - w / 2, y = a.bottom + gap;                // below, above, at its left, or on it
  if (y + h > H - 8) y = a.top - gap - h;
  if (y < 8) { y = clamp(a.top + 60, 8, H - h - 8); x = a.left - gap - w; }
  if (x < 8 && a.width > w + 40) { x = a.left + a.width / 2 - w / 2; y = a.bottom - h - 70; }
  Object.assign(box.style, { left: clamp(x, 8, W - w - 8) + 'px', top: clamp(y, 8, H - h - 8) + 'px' });
}
addEventListener('resize', tourPlace);
{ const [skip, back, next] = $('tour').querySelectorAll('button'); skip.onclick = () => tour(-1); back.onclick = () => tour(step4 - 1); next.onclick = () => tour(step4 + 1); }
$('show-around').onclick = () => { shut(); tour(0); };

const aboutBox = attempt(async () => {
  shut(); if ($('about').open || $('settings').open) return; if (playing) play(false);
  $('about-version').textContent = `Version ${(await call('about')).name}`; $('about-newer').textContent = ''; $('about-update').hidden = !tauri; $('about').showModal();
});
$('open-about').onclick = aboutBox; $('about-close').onclick = () => $('about').close();
$('about').addEventListener('click', e => { if (e.target === $('about')) $('about').close(); });
/** What was chosen in the menu of the Mac. */
function fromMenu(what) { ({ about: aboutBox, update: askForUpdate, settings, tour: () => { if (s) tour(0); else openPage('walkthrough'); } })[what]?.(); }
