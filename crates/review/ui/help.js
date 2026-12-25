'use strict';
// Help: the keys, the pages in the browser, and what SunLapse is.
const openPage = attempt(page => shell('open_page', { page }));
for (const b of all('[data-page]')) b.onclick = () => openPage(b.dataset.page);
const KEYS = [['Space', 'play, or stop'], ['← →', 'one frame back or on; with Shift they select'], ['Page keys', 'ten frames back or on'], ['X', 'leave the frame out, or take it back'], ['N', 'the next problem; with Shift the one before'], ['S', 'the sharpest, a typical and the poorest frame'], ['1 to 5', 'the stations of the path'],
  ['H', 'what is what on the screen'], ['Z', 'every pixel, or the whole picture'], ['+ − 0', 'closer, away, whole'], ['B', 'hold it to see the look of the video'], ['M', 'measure, with the Earth for scale'], ['C', 'faint tiles and smudges'], ['Esc', 'clears the selection'], [`${CMD}+Z`, 'undo'], [`${CMD}+Return`, 'make the video'], [`${CMD}+,`, 'settings'], ['↑ ↓', 'in the list, from day to day; Return opens one']];
const help = () => {
  if (isOpen()) return; if (playing) play(false);
  const page = (t, p) => el('button', { textContent: t, onclick: () => openPage(p) });
  sheet('The way to your video', [wayThere(),
    el('ul', { className: 'rules' }, [['right', 'Forward', 'The bright button at the top right always leads to the next step.'], ['left', 'Back', 'Go back whenever you like, with the button at the left or with a click on any station. Nothing is lost.'],
      ['check', 'Safe', 'Nothing is made until you press “Make the video”. If you change something afterwards, only what it needs is made again.'], ['ask', 'Lost?', '“Show me”, or H, tells what is what on the screen.']].map(([i, name, t]) => el('li', {}, icon(i), el('b', { textContent: name }), el('span', { textContent: t })))),
    text('A night of planet videos begins with one more station, Stacks, where you choose how the videos are put together.', 'soft'),
    el('div', { className: 'pair' }, page('Your first timelapse', 'walkthrough'), page('Guide', 'guide'), page('Report a problem', 'issues'), el('button', { textContent: 'About SunLapse', onclick: () => { shut(); aboutBox(); } })),
    el('h3', { textContent: 'Keys' }), el('dl', { className: 'keys' }, KEYS.map(([k, t]) => el('div', {}, el('dt', { textContent: k }), el('dd', { textContent: t })))),
    text(`${MAC ? 'Pinch on the trackpad' : `Turn the wheel with ${CMD} held`} to look closer, and ${MAC ? 'move with two fingers or drag' : 'drag'} to look around. A double click shows every pixel, and again the whole picture. A double click on a slider brings back its middle.`, 'soft')], undefined, 'manual');
};
$('help').onclick = help;
const aboutBox = attempt(async () => {
  if (isOpen()) return; if (playing) play(false);
  $('about-version').textContent = `Version ${(await call('about')).name}`; $('about-newer').textContent = ''; $('about-update').hidden = !tauri; $('about').showModal(); $('about-close').focus({ preventScroll: true });
});
$('about-close').onclick = () => $('about').close();
/** What was chosen in the menu of the Mac. */
function fromMenu(what) { ({ about: aboutBox, update: askForUpdate, settings, help })[what]?.(); }
