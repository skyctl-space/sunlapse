'use strict';
// New versions: a button in the header when there is one. Nothing is loaded or changed before it is pressed.
let newer = null, updating = false;
const DAY = 24 * 3600e3;
/** Looks for a new version. By itself it says nothing when that fails, for instance without a network. */
async function lookForUpdate(asked) {
  if (updating) return;
  try { newer = await shell('look_for_update', { tests: !!mem.tests }); keep('looked', Date.now()); } catch (e) { if (asked) throw e; return; }
  $('update').hidden = !newer; if (newer) $('update').textContent = `Get ${newer.name}`;
}
/** Once a day, also when the window stays open. */
const itself = () => { if (tauri && mem.updates !== false && !(Date.now() - mem.looked < DAY)) lookForUpdate(); };
setInterval(itself, 3600e3);
addEventListener('DOMContentLoaded', () => setTimeout(() => { if (tauri && mem.updates !== false) lookForUpdate(); }, 4000));

function updateBox() {
  if (!newer || $('update-box').open) return;
  shut(); if (playing) play(false); if ($('about').open) $('about').close();
  $('update-title').textContent = `SunLapse ${newer.name}`; $('update-notes').textContent = newer.notes; $('update-error').hidden = true; updateSay();
  $('update-box').showModal();
}
function updateSay(text) {
  const busy = work.running, go = $('update-now');
  go.disabled = busy || updating; go.textContent = updating ? 'Updating…' : 'Update and restart';
  $('update-state').textContent = text ?? (busy ? 'Wait until the present work is done. Then you can update.' : 'SunLapse closes for a moment and opens again where you are.');
}
$('update').onclick = updateBox;
$('update-later').onclick = () => $('update-box').close();
$('update-box').addEventListener('cancel', e => { if (updating) e.preventDefault(); });
$('update-now').onclick = async () => {
  updating = true; $('update-later').disabled = true; $('update-error').hidden = true; updateSay('Loading the new version…');
  const progress = new (tauri ? tauri.core.Channel : Object)(); progress.onmessage = p => updateSay(p < 1 ? `Loading the new version, ${Math.round(p * 100)} %` : 'Putting it in place…');
  try { await flush(); await shell('update', { progress }); }
  catch (e) { $('update-error').hidden = false; $('update-error').firstElementChild.textContent = `This did not work: ${e.message || e}. SunLapse is as it was. `; }
  updating = false; $('update-later').disabled = false; updateSay();
};
$('about-update').onclick = async () => {
  const b = $('about-update'), say = t => { $('about-newer').textContent = t; }; b.disabled = true; say('Looking…');
  try { await lookForUpdate(true); if (newer) updateBox(); say(newer ? '' : 'This is the latest version.'); } catch (e) { say(`It could not be found out: ${e.message || e}.`); }
  b.disabled = false;
};
/** The menu of the Mac: the answer is in the window about the program. */
async function askForUpdate() { await aboutBox(); if ($('about').open) $('about-update').click(); }
