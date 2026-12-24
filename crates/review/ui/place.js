'use strict';
// The window in place of the usual one when SunLapse was opened from its disk image, on a Mac.
const $ = id => document.getElementById(id), ask = (what, a) => window.__TAURI__.core.invoke(what, a), go = $('go'), text = go.textContent;
ask('place_there').then(there => {
  if (!there) return;
  $('why').textContent = `This is the one on the disk image. ${there} is in Applications already: open that one, and eject the disk image.`; go.textContent = 'Open the one in Applications';
});
go.onclick = async () => {
  go.disabled = true; $('bad').hidden = true; if (go.textContent === text) go.textContent = 'Copying…';
  try { await ask('place_go'); } catch (e) {
    $('bad').textContent = `This did not work: ${e} Drag SunLapse onto Applications in the window of the disk image instead.`; $('bad').hidden = false; go.disabled = false; go.textContent = 'Try again';
  }
};
$('quit').onclick = () => ask('place_quit');
