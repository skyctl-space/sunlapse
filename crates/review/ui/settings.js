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
  const ask = (key, what, title) => el('button', { textContent: 'Choose…', aria: { label: title }, data: { id: 'set ' + key }, onclick: async () => { const p = await pickPath(what, title); if (p) await choose(key, p); } });
  const clear = (key, t) => el('button', { textContent: t, data: { id: 'clear ' + key }, onclick: () => choose(key, null) });
  const get = () => el('button', { textContent: 'How to get it', data: { id: 'get' }, onclick: () => openPage('install') });
  const path = (p, more) => el('p', { className: 'path' }, p, more && el('span', { className: 'soft num', textContent: ' ' + more }));
  // good: true or false, or null where nothing has to be there
  const row = (good, title, use, lines, ...buttons) => el('div', { className: 'set' }, good == null ? el('span') : icon(good ? 'check' : 'warn', good ? 'soft' : 'amber'), el('div', {}, el('h3', {}, title, el('span', { className: 'soft', textContent: use })), lines), el('div', { className: 'do' }, buttons));
  const say = (t, color = 'soft') => text(t, color), there = stacks.found.filter(f => f.there), out = p => el('button', { className: 'link', textContent: 'Remove', aria: { label: `Do not look in ${p}` }, data: { id: 'out ' + p }, onclick: () => choose('archives', p) });
  const program = (key, v, title, use, bad) => row(v.state === 'ok', title, use, [v.path && path(v.path), bad], ask(key, 'program', `Choose ${title}`), v.chosen && clear(key, 'Find it again'), v.state !== 'ok' && get());
  refill($('set-rows'),
    row(there.length ? true : stacks.chosen ? false : null, 'Pictures of SkyCtl', '', [there.map(f => el('div', { className: 'found' }, path(f.path, f.days ? `${count(f.days, 'day')}, the last ${day(f.last)}` : 'no days'), f.added && out(f.path))),
      stacks.found.filter(f => f.added && !f.there).map(f => el('div', { className: 'found' }, path(f.path, 'not there now'), out(f.path))),
      stacks.chosen ? !there.length && say(`${stacks.chosen} is not there now. Connect its drive, or choose another folder.`, 'amber')
        : there.length ? say('Every connected drive with a folder “skyctl” or “rustflare” is looked at. A day on two of them is taken from the one with more stacks.')
          : say('No connected drive has them. Connect the one SkyCtl records on, or choose the folder with “stacks” in it. Pictures of other programs need no setting: open their folder from the list of days.')],
      ask('source', 'folder', 'Choose SkyCtl’s data folder'), el('button', { textContent: 'Add a folder…', title: 'For days that you copied from SkyCtl’s drive to another place. Days that you made from them find their pictures there', data: { id: 'add' }, onclick: async () => { const p = await pickPath('folder', 'Add a copy of SkyCtl’s data folder'); if (p) await choose('archives', p); } }), stacks.chosen && clear('source', 'Look at all drives')),
    row(sessions.state === 'ok' || sessions.state === 'unset', 'Videos and working files', '', [sessions.path ? path(sessions.path, sessions.free != null ? `${bytes(sessions.free)} free` : '') : conf.usual && path(conf.usual.path, conf.usual.free != null ? `${bytes(conf.usual.free)} free` : ''),
      { ok: say('One folder for each day. A day of 400 pictures takes about 10 GB, most of which can be freed afterwards.'), unset: say('This one is made with the first day. A day of 400 pictures takes about 10 GB, so an external drive is better.'),
        offline: say('Its drive is not connected.', 'amber'), internal: say('This is on the computer’s own disk, which a few days would fill (10 GB each). Choose an external drive, or allow it.', 'amber') }[sessions.state]],
      ask('sessions', 'folder', 'Choose where the videos and working files go'), sessions.state === 'internal' && el('button', { textContent: 'Use it anyway', data: { id: 'internal' }, onclick: () => choose('allow_internal_disk', true) })),
    row(editor.state === 'ok' ? true : editor.chosen ? false : null, 'Open pictures with', '', [(editor.chosen || editor.found.length > 1) && programs(editor), editor.path && path(editor.path),
      editor.state !== 'ok' && say(editor.chosen ? `${editor.chosen} is not there now. Choose another one. Until then, frames are saved as files.` : 'None was found, and none is needed: a frame can also be saved as a file.', editor.chosen ? 'amber' : 'soft'),
      say('For going on with a single frame. PixInsight and Siril are found by themselves, and you can choose any other program.')], ask('editor', 'program', 'Choose the program to open pictures with')),
    row(pixinsight.state === 'ok' ? true : pixinsight.chosen ? false : null, 'PixInsight', ', only for coloring with a process icon', [pixinsight.path && path(pixinsight.path),
      pixinsight.state !== 'ok' && say(pixinsight.chosen ? `${pixinsight.chosen} is not there now.` : 'Not found, and not needed: SunLapse makes the color by itself.', pixinsight.chosen ? 'amber' : 'soft'),
      say('A process icon of yours can color every frame. You choose it in Look.')], ask('pixinsight', 'program', 'Choose PixInsight'), pixinsight.chosen && clear('pixinsight', 'Find it again')),
    ffmpeg.own ? row(true, 'ffmpeg', ', makes the video file', say('Comes with SunLapse.')) : program('ffmpeg', ffmpeg, 'ffmpeg', ', makes the video file', ffmpeg.state !== 'ok' && say('It was not found, and no video can be made without it.', 'amber')),
    row(null, 'New versions', '', [updates(), say('GitHub is asked when SunLapse starts, and once a day. Nothing is installed before you say so.')]),
    row(null, 'Help in the window', '', el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: mem.guide !== false, data: { id: 'set guide' }, onchange: e => { keep('guide', e.target.checked ? null : false); path(); guide(); } }), 'Show the way: what to do now, and the buttons back and on')));
  $('set-file').textContent = `Kept in ${conf.file}`; $('set-file').title = conf.file;
}
/** The programs to open pictures with: those that were found, and the one that was chosen. The first one found is taken when nobody chooses. */
function programs({ chosen, name, path, found }) {
  const now = path ?? chosen, list = found.length ? found.map((f, i) => [i ? f.path : '', f.name]) : [['', 'None']], usual = !chosen || now === found[0]?.path;
  if (!usual && !found.some(f => f.path === now)) list.push([now, name ?? nameOf(now).replace(/\.(app|exe)$/i, '')]);
  return el('select', { aria: { label: 'Open pictures with' }, data: { id: 'editor' }, onchange: e => choose('editor', e.target.value || null) }, list.map(([value, textContent]) => el('option', { value, textContent, selected: value === (usual ? '' : now) })));
}
function updates() {
  const tests = el('input', { type: 'checkbox', checked: !!mem.tests, disabled: mem.updates === false, data: { id: 'set tests' }, onchange: () => { keep('tests', tests.checked || null); lookForUpdate(); } });
  const box = el('input', { type: 'checkbox', checked: mem.updates !== false, data: { id: 'set updates' }, onchange: () => { keep('updates', box.checked ? null : false); tests.disabled = !box.checked; if (box.checked) itself(); else $('update').hidden = true; } });
  return el('div', { className: 'ticks' }, el('label', { className: 'tick' }, box, 'Look for new versions'), el('label', { className: 'tick', title: 'They have what comes next, earlier and less tried' }, tests, 'Also test versions'));
}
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
$('gear').onclick = settings; $('gear').title = `Settings (${CMD}+,)`;
