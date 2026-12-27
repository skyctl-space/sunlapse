'use strict';
// The window in place of the usual one when SunLapse was opened from its disk image, on a Mac.
translatePage();
const $ = id => document.getElementById(id), ask = (what, a) => window.__TAURI__.core.invoke(what, a), go = $('go'), text = go.textContent;
ask('place_there').then(there => {
  if (!there) return;
  $('why').textContent = tr('place.there', { name: there }); go.textContent = tr('place.open');
});
go.onclick = async () => {
  go.disabled = true; $('bad').hidden = true; if (go.textContent === text) go.textContent = tr('place.copying');
  try { await ask('place_go'); } catch (e) {
    $('bad').textContent = tr('place.failed', { why: e }); $('bad').hidden = false; go.disabled = false; go.textContent = tr('place.again');
  }
};
$('quit').onclick = () => ask('place_quit');
