'use strict';
// New versions: a button in the header when there is one. Nothing is loaded or changed before it is pressed.
let newer = null, updating = false;
const DAY = 24 * 3600e3;
/** Looks for a new version. By itself it says nothing when that fails, for instance without a network. */
async function lookForUpdate(asked) {
  if (updating) return;
  try { newer = await shell('look_for_update', { tests: !!mem.tests }); keep('looked', Date.now()); } catch (e) { if (asked) throw e; return; }
  $('update').hidden = !newer; if (newer) $('update').textContent = tr('update.get', { name: newer.name });
}
/** Once a day, also when the window stays open. */
const itself = () => { if (tauri && mem.updates !== false && !(Date.now() - mem.looked < DAY)) lookForUpdate(); };
setInterval(itself, 3600e3);
addEventListener('DOMContentLoaded', () => setTimeout(() => { if (tauri && mem.updates !== false) lookForUpdate(); }, 4000));

function updateBox() {
  if (!newer || $('update-box').open) return;
  if (playing) play(false); isOpen()?.close();
  $('update-title').textContent = `SunLapse ${newer.name}`; $('update-notes').textContent = newer.notes; $('update-error').hidden = true; updateSay();
  $('update-box').showModal();
}
function updateSay(text) {
  const busy = isBusy(), b = $('update-now');
  b.disabled = busy || updating; b.textContent = tr(updating ? 'update.updating' : 'update.go');
  $('update-state').textContent = text ?? (tr(busy ? 'update.wait' : 'update.what'));
}
$('update').onclick = updateBox;
$('update-later').onclick = () => $('update-box').close();
$('update-box').addEventListener('cancel', e => { if (updating) e.preventDefault(); });
$('update-now').onclick = async () => {
  updating = true; $('update-later').disabled = true; $('update-error').hidden = true; updateSay(tr('update.loading'));
  const progress = new (tauri ? tauri.core.Channel : Object)(); progress.onmessage = p => updateSay(p < 1 ? tr('update.loadingPart', { x: Math.round(p * 100) }) : tr('update.placing'));
  try { await flush(); await shell('update', { progress }); }
  catch (e) { $('update-error').hidden = false; $('update-error').firstElementChild.textContent = tr('update.failed', { why: wordsOf(e) }) + ' '; }
  updating = false; $('update-later').disabled = false; updateSay();
};
$('about-update').onclick = async () => {
  const b = $('about-update'), say = t => { $('about-newer').textContent = t; }; b.disabled = true; say(tr('update.looking'));
  try { await lookForUpdate(true); if (newer) updateBox(); say(newer ? '' : tr('update.latest')); } catch (e) { say(tr('update.unknown', { why: wordsOf(e) })); }
  b.disabled = false;
};
/** The menu of the Mac: the answer is in the window about the program. */
async function askForUpdate() { await aboutBox(); if ($('about').open) $('about-update').click(); }
