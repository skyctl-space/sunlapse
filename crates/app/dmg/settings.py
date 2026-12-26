# How the window of the Mac's disk image looks, for dmgbuild (see scripts/make-dmg.sh). It writes the layout itself, so no Finder is needed.
# background.png and background@2x.png are background.svg in 660 x 400 points.
from os.path import join

app = defines["app"]  # noqa: F821, given with -D
here = defines["here"]  # noqa: F821
files = [(app, "SunLapse.app")]
symlinks = {"Applications": "/Applications"}
background = join(here, "background.png")
icon = join(here, "..", "icons", "icon.icns")
format = "UDZO"
compression_level = 9
filesystem = "HFS+"
window_rect = ((220, 180), (660, 428))  # with the title bar
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
arrange_by = None
icon_size = 128
text_size = 13
icon_locations = {"SunLapse.app": (180, 236), "Applications": (480, 236)}
