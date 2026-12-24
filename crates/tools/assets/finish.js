// Runs inside PixInsight. `job` is defined above by SunLapse: {icon, frames: [[from, to], ...], log}.
// Every line of the log is one event; the last one is "end" or "error ...". A picture that goes to a .tif file is written with 16 bits.
(function () {
   // The icon file is loaded by the application's own event loop, which does not go on while a script runs. So a script that comes too early
   // ends at once, and SunLapse sends it again. One that is sent while another is at work, or after it, does nothing.
   if (File.exists(job.log) || ProcessInstance.icons().length == 0) return;
   let log = new File;
   log.createForWriting(job.log);
   let say = function (s) { log.outTextLn(s); log.flush(); };
   try {
      let look = ProcessInstance.fromIcon(job.icon);
      if (look == null) throw new Error("the icon \"" + job.icon + "\" could not be read");
      say("begin");
      let deep = /\.tif$/i.test(job.frames[0][1]);
      let format = new FileFormat(deep ? ".tif" : "JPEG", false/*read*/, true/*write*/);
      for (let i = 0; i < job.frames.length; ++i) {
         let from = job.frames[i][0], to = job.frames[i][1];
         // the pictures are made while this runs, a few ahead
         for (let n = 0; !File.exists(from); ++n) {
            if (n > 2400) throw new Error("no picture came for two minutes");
            msleep(50);
            processEvents();
         }
         let w = ImageWindow.open(from);
         if (w.length != 1 || w[0].isNull) throw new Error("cannot open " + from);
         w = w[0];
         try {
            if (!look.executeOn(w.mainView, false/*swapFile*/)) throw new Error("the process icon \"" + job.icon + "\" failed on a frame");
            let f = new FileFormatInstance(format);
            if (f.isNull || !f.create(to, deep ? "" : "quality 100")) throw new Error("cannot write " + to);
            let d = new ImageDescription;
            d.bitsPerSample = deep ? 16 : 8;
            d.ieeefpSampleFormat = false;
            if (!f.setOptions(d) || !f.writeImage(w.mainView.image)) throw new Error("cannot write " + to);
            f.close();
         } finally {
            w.forceClose();
         }
         say("done " + (i + 1));
         processEvents();
      }
      say("end");
   } catch (e) {
      say("error " + String(e.message || e).replace(/\s+/g, " "));
   }
   log.close();
})();
