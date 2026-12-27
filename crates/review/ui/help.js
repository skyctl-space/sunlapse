'use strict';
// Help: the keys, the pages in the browser, and what SunLapse is.
const openPage = attempt(page => shell('open_page', { page }));
{ const link = (page, textContent) => { const b = el('button', { className: 'link', textContent }); b.dataset.page = page; return b; }; $('about-from').append(...trParts('about.from', { imppg: link('imppg', 'ImPPG'), skyctl: link('skyctl', 'SkyCtl') })); }
for (const b of all('[data-page]')) b.onclick = () => openPage(b.dataset.page);
const KEYS = [[tr('key.space'), 'space'], ['← →', 'arrows'], [tr('key.page'), 'page'], ['X', 'x'], ['N', 'n'], ['S', 's'], [tr('days.span', { from: '1', to: '5' }), 'stations'], ['H', 'h'], ['Z', 'z'], ['+ − 0', 'zoom'], ['B', 'b'], ['M', 'm'], ['C', 'c'], [tr('key.esc'), 'esc'],
  [`${CMD}+Z`, 'undo'], [`${CMD}+${tr('key.return')}`, 'make'], [`${CMD}+,`, 'settings'], ['↑ ↓', 'list']].map(([k, what]) => [k, tr('help.key.' + what)]);
const help = () => {
  if (isOpen()) return; if (playing) play(false);
  const page = (t, p) => el('button', { textContent: t, onclick: () => openPage(p) });
  sheet(tr('help.title'), [wayThere(),
    el('ul', { className: 'rules' }, ['right', 'left', 'check', 'ask'].map(i => el('li', {}, icon(i), el('b', { textContent: tr('help.rule.' + i) }), el('span', { textContent: tr('help.rule.' + i + '.is') })))),
    text(tr('help.stacks'), 'soft'),
    el('div', { className: 'pair' }, page(tr('help.walkthrough'), 'walkthrough'), page(tr('help.guide'), 'guide'), page(tr('help.report'), 'issues'), el('button', { textContent: tr('help.about'), onclick: () => { shut(); aboutBox(); } })),
    el('h3', { textContent: tr('help.keys') }), el('dl', { className: 'keys' }, KEYS.map(([k, t]) => el('div', {}, el('dt', { textContent: k }), el('dd', { textContent: t })))),
    text(tr(MAC ? 'help.mouse.mac' : 'help.mouse', { cmd: CMD }), 'soft')], undefined, 'manual');
};
$('help').onclick = help;
const aboutBox = attempt(async () => {
  if (isOpen()) return; if (playing) play(false);
  $('about-version').textContent = tr('about.version', { name: (await call('about')).name }); $('about-newer').textContent = ''; $('about-update').hidden = !tauri; $('about').showModal(); $('about-close').focus({ preventScroll: true });
});
$('about-close').onclick = () => $('about').close();
/** What was chosen in the menu of the Mac. */
function fromMenu(what) { ({ about: aboutBox, update: askForUpdate, settings, help })[what]?.(); }
