'use strict';
// The settings: where the pictures and videos are, the other programs, new versions, and how the window helps. Nobody has to come here first.
let before = '';
async function choose(key, value) {
  $('set-error').hidden = true;
  try { conf = await call('set', { key, value }); } catch (e) { $('set-error').hidden = false; $('set-error').textContent = wordsOf(e); }
  settingRows();
}
function settingRows() {
  const { stacks, sessions, ffmpeg, pixinsight, editor } = conf;
  const ask = (key, what, title) => el('button', { textContent: tr('settings.choose'), aria: { label: title }, data: { id: 'set ' + key }, onclick: async () => { const p = await pickPath(what, title); if (p) await choose(key, p); } });
  const clear = (key, t) => el('button', { textContent: t, data: { id: 'clear ' + key }, onclick: () => choose(key, null) });
  const get = () => el('button', { textContent: tr('settings.howToGet'), data: { id: 'get' }, onclick: () => openPage('install') });
  const path = (p, more) => el('p', { className: 'path' }, p, more && el('span', { className: 'soft num', textContent: ' ' + more }));
  // good: true or false, or null where nothing has to be there
  const row = (good, title, use, lines, ...buttons) => el('div', { className: 'set' }, good == null ? el('span') : icon(good ? 'check' : 'warn', good ? 'soft' : 'amber'), el('div', {}, el('h3', {}, title, el('span', { className: 'soft', textContent: use })), lines), el('div', { className: 'do' }, buttons));
  const say = (t, color = 'soft') => text(t, color), there = stacks.found.filter(f => f.there), out = p => el('button', { className: 'link', textContent: tr('settings.remove'), aria: { label: tr('settings.notThere', { path: p }) }, data: { id: 'out ' + p }, onclick: () => choose('archives', p) });
  const program = (key, v, title, use, bad) => row(v.state === 'ok', title, use, [v.path && path(v.path), bad], ask(key, 'program', tr('settings.chooseThe', { what: title })), v.chosen && clear(key, tr('settings.findAgain')), v.state !== 'ok' && get());
  refill($('set-rows'),
    row(there.length ? true : stacks.chosen ? false : null, tr('settings.source'), '', [there.map(f => el('div', { className: 'found' }, path(f.path, f.days ? tr('settings.days', { n: f.days, last: day(f.last) }) : tr('settings.noDays')), f.added && out(f.path))),
      stacks.found.filter(f => f.added && !f.there).map(f => el('div', { className: 'found' }, path(f.path, tr('settings.away')), out(f.path))),
      stacks.chosen ? !there.length && say(tr('settings.source.away', { path: stacks.chosen }), 'amber')
        : there.length ? say(tr('settings.source.all'))
          : say(tr('settings.source.none'))],
      ask('source', 'folder', tr('settings.source.choose')), el('button', { textContent: tr('settings.add'), title: tr('settings.addHint'), data: { id: 'add' }, onclick: async () => { const p = await pickPath('folder', tr('settings.addWhich')); if (p) await choose('archives', p); } }), stacks.chosen && clear('source', tr('settings.allDrives'))),
    row(sessions.state === 'ok' || sessions.state === 'unset', tr('settings.sessions'), '', [sessions.path ? path(sessions.path, sessions.free != null ? tr('settings.free', { bytes: bytes(sessions.free) }) : '') : conf.usual && path(conf.usual.path, conf.usual.free != null ? tr('settings.free', { bytes: bytes(conf.usual.free) }) : ''),
      { ok: say(tr('settings.sessions.ok')), unset: say(tr('settings.sessions.unset')),
        offline: say(tr('settings.sessions.offline'), 'amber'), internal: say(tr('settings.sessions.internal'), 'amber') }[sessions.state]],
      ask('sessions', 'folder', tr('settings.sessions.choose')), sessions.state === 'internal' && el('button', { textContent: tr('settings.useAnyway'), data: { id: 'internal' }, onclick: () => choose('allow_internal_disk', true) })),
    row(editor.state === 'ok' ? true : editor.chosen ? false : null, tr('settings.editor'), '', [(editor.chosen || editor.found.length > 1) && programs(editor), editor.path && path(editor.path),
      editor.state !== 'ok' && say(editor.chosen ? tr('settings.editor.away', { path: editor.chosen }) : tr('settings.editor.none'), editor.chosen ? 'amber' : 'soft'),
      say(tr('settings.editor.what'))], ask('editor', 'program', tr('settings.editor.choose'))),
    row(pixinsight.state === 'ok' ? true : pixinsight.chosen ? false : null, 'PixInsight', tr('settings.pixinsight.use'), [pixinsight.path && path(pixinsight.path),
      pixinsight.state !== 'ok' && say(pixinsight.chosen ? tr('settings.pixinsight.away', { path: pixinsight.chosen }) : tr('settings.pixinsight.none'), pixinsight.chosen ? 'amber' : 'soft'),
      say(tr('settings.pixinsight.what'))], ask('pixinsight', 'program', tr('settings.chooseThe', { what: 'PixInsight' })), pixinsight.chosen && clear('pixinsight', tr('settings.findAgain'))),
    ffmpeg.own ? row(true, 'ffmpeg', tr('settings.ffmpeg.use'), say(tr('settings.ffmpeg.own'))) : program('ffmpeg', ffmpeg, 'ffmpeg', tr('settings.ffmpeg.use'), ffmpeg.state !== 'ok' && say(tr('settings.ffmpeg.none'), 'amber')),
    row(null, tr('settings.updates'), '', [updates(), say(tr('settings.updates.how'))]),
    row(null, tr('settings.guide'), '', el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: mem.guide !== false, data: { id: 'set guide' }, onchange: e => { keep('guide', e.target.checked ? null : false); path(); guide(); } }), tr('settings.guide.show'))),
    row(null, tr('settings.language'), '', [languages(), say(tr('settings.language.manual'))]));
  $('set-file').textContent = tr('settings.kept', { path: conf.file }); $('set-file').title = conf.file;
}
/** The programs to open pictures with: those that were found, and the one that was chosen. The first one found is taken when nobody chooses. */
function programs({ chosen, name, path, found }) {
  const now = path ?? chosen, list = found.length ? found.map((f, i) => [i ? f.path : '', f.name]) : [['', tr('settings.editor.noneYet')]], usual = !chosen || now === found[0]?.path;
  if (!usual && !found.some(f => f.path === now)) list.push([now, name ?? nameOf(now).replace(/\.(app|exe)$/i, '')]);
  return el('select', { aria: { label: tr('settings.editor') }, data: { id: 'editor' }, onchange: e => choose('editor', e.target.value || null) }, list.map(([value, textContent]) => el('option', { value, textContent, selected: value === (usual ? '' : now) })));
}
function updates() {
  const tests = el('input', { type: 'checkbox', checked: !!mem.tests, disabled: mem.updates === false, data: { id: 'set tests' }, onchange: () => { keep('tests', tests.checked || null); lookForUpdate(); } });
  const box = el('input', { type: 'checkbox', checked: mem.updates !== false, data: { id: 'set updates' }, onchange: () => { keep('updates', box.checked ? null : false); tests.disabled = !box.checked; if (box.checked) itself(); else $('update').hidden = true; } });
  return el('div', { className: 'ticks' }, el('label', { className: 'tick' }, box, tr('settings.updates.look')), el('label', { className: 'tick', title: tr('settings.updates.testsHint') }, tests, tr('settings.updates.tests')));
}
/** The languages, each by its own name. Another one needs the window to begin again, which is quick and loses nothing. */
const setLanguage = attempt(async l => {
  await flush(); await call('remember', { changes: { ...toKeep, language: l || null } }); storeLanguage(l || null); location.reload();
});
const languages = () => { const e = el('select', { aria: { label: tr('settings.language') }, data: { id: 'language' }, onchange: () => setLanguage(e.value) }, el('option', { value: '', textContent: tr('settings.language.auto') }), Object.entries(LANGS).map(([value, textContent]) => el('option', { value, textContent, lang: value }))); e.value = chosenLang ?? ''; return e; };
{ const e = $('lang'); e.append(...Object.entries(LANGS).map(([value, textContent]) => el('option', { value, textContent, lang: value }))); e.value = LANG; e.setAttribute('aria-label', tr('settings.language')); e.title = tr('settings.language'); e.onchange = () => setLanguage(e.value); }
const settings = attempt(async () => {
  if (isOpen()) return;
  if (playing) play(false);
  conf = await call('settings'); before = JSON.stringify(conf); $('set-error').hidden = true;
  settingRows(); $('settings').showModal(); $('set-done').focus({ preventScroll: true });
});
$('settings').addEventListener('close', attempt(async () => {
  const old = JSON.parse(before);
  if (s && old.sessions.path !== conf.sessions.path) return toDays();
  if (s) { await reload(); refresh(); } else if (!opening && !same(old, conf)) await loadDays(); // of an open day also what was gone before
}));
$('set-done').onclick = () => $('settings').close();
$('gear').onclick = settings; $('gear').title = tr('settings.hint', { cmd: CMD });
