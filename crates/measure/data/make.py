"""Makes earth.bin and font.ttf. Only needed when one of them is to change.

    python3 make.py ne_110m_land.geojson "Inter[opsz,wght].ttf"      (needs fontTools)

earth.bin: rings of land. Each has its kind (0 land, 1 ice, 2 desert, 3 forest), the number of points as u16, and the points as i16 pairs of
longitude and latitude in hundredths of a degree, all little endian.
"""

import json
import struct
import subprocess
import sys

# drawn by hand, well inside the coasts
DESERT = [
    [(-13, 17), (-14, 22), (-12, 27), (-7, 30), (0, 33), (9, 33), (11, 31), (20, 29.5), (30, 30), (33, 27), (36, 20), (34, 16.5), (22, 15.5), (10, 15.5), (-3, 16)],
    [(36, 29), (40, 32), (46, 29), (50, 24), (55, 21.5), (52, 17.5), (46, 16), (43.5, 18), (39.5, 23)],
    [(55, 31), (58, 38), (62, 43), (70, 44), (68, 39), (62, 33), (60, 29)],
    [(77, 38), (82, 41), (92, 42), (102, 43), (110, 43), (106, 39), (95, 38), (84, 37)],
    [(121, -21), (117.5, -26), (122, -30), (131, -30.5), (139, -29), (141, -24), (136, -20), (128, -19)],
    [(16, -26), (15, -22), (20, -20), (24, -23), (22, -27), (18.5, -28)],
    [(-116, 34), (-116, 40), (-110, 42), (-106, 36), (-103, 29), (-107, 30), (-112, 32)],
    [(-69.5, -20), (-69.8, -26), (-68, -33), (-68, -45), (-66.5, -44), (-66, -32), (-67, -22)],
]
FOREST = [
    [(-76, 3), (-75, -7), (-69, -13), (-60, -13), (-51, -9), (-48.5, -3), (-52, 2), (-60, 5), (-68, 6)],
    [(10.5, 4), (11, -1), (15, -4), (23, -5), (29, -2), (29, 3), (20, 5)],
    [(110.5, 0), (112, -2.5), (115.5, -3), (117, 1), (115, 4), (112, 2)],
]
TEXT = "U+20-7E,U+A0-FF,U+100-17F,U+2009,U+2013,U+2014,U+2018,U+2019,U+201C,U+201D,U+2026,U+202F,U+2032,U+2033,U+2212"


def main():
    land, font = sys.argv[1:]
    rings = []
    for f in json.load(open(land))["features"]:
        for r in f["geometry"]["coordinates"]:
            mean = [sum(p[k] for p in r) / len(r) for k in (0, 1)]
            greenland = -60 < mean[0] < -20 and mean[1] > 68 and len(r) > 60
            rings.append((1 if mean[1] < -62 or greenland else 0, r[:-1]))
    rings += [(2, r) for r in DESERT] + [(3, r) for r in FOREST]
    with open("earth.bin", "wb") as o:
        for kind, r in rings:
            o.write(struct.pack("<BH", kind, len(r)))
            for p in r:
                o.write(struct.pack("<hh", round(p[0] * 100), round(p[1] * 100)))
    subprocess.run(["fonttools", "varLib.instancer", font, "wght=600", "opsz=14", "-o", "one.ttf"], check=True)
    cut = ["--no-hinting", "--layout-features=kern", "--name-IDs=0,1,2,13,14", "--notdef-outline"]
    subprocess.run(["pyftsubset", "one.ttf", "--output-file=font.ttf", f"--unicodes={TEXT}", *cut], check=True)


main()
