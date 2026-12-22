// Runs inside PixInsight. `job` is defined above by sunlapse: {icon, frames: [[from, to], ...], log}.
// Every line of the log is one event; the last one is "end" or "error ...".
(function () {
   let log = new File;
   log.createForWriting(job.log);
   let say = function (s) { log.outTextLn(s); log.flush(); };
   try {
      // the icon file is loaded by the application's own event loop, perhaps a moment after this script starts
      for (let n = 0; n < 200 && ProcessInstance.icons().length == 0; ++n) { processEvents(); msleep(100); }
      let icons = ProcessInstance.icons();
      if (icons.length == 0) throw new Error("the look has no process icons");
      let id = job.icon;
      if (!id) {
         if (icons.indexOf("sunlapse") >= 0) id = "sunlapse";
         else {
            let boxes = ProcessInstance.iconsByProcessId("ProcessContainer");
            if (boxes.length == 1) id = boxes[0];
            else if (icons.length == 1) id = icons[0];
            else throw new Error("the look has several icons (" + icons.join(", ") + "); name the one to use \"sunlapse\"");
         }
      }
      if (icons.indexOf(id) < 0) throw new Error("the look has no icon \"" + id + "\", only " + icons.join(", "));
      let look = ProcessInstance.fromIcon(id);
      if (look == null) throw new Error("the icon \"" + id + "\" could not be read");
      say("icon " + id);
      let format = new FileFormat("JPEG", false/*read*/, true/*write*/);
      for (let i = 0; i < job.frames.length; ++i) {
         let from = job.frames[i][0], to = job.frames[i][1];
         let w = ImageWindow.open(from);
         if (w.length != 1 || w[0].isNull) throw new Error("cannot open " + from);
         w = w[0];
         try {
            if (!look.executeOn(w.mainView, false/*swapFile*/)) throw new Error("the process failed on " + from);
            let f = new FileFormatInstance(format);
            if (f.isNull || !f.create(to, "quality 100") ) throw new Error("cannot write " + to);
            let d = new ImageDescription;
            d.bitsPerSample = 8;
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
