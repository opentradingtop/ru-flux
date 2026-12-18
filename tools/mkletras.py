#!/usr/bin/env python3
"""Hace user/res/letra-*.ttf: las letras con las que ZunzunOS imprime y dibuja los PDF que no llevan las suyas.
Son recortes de Liberation (mismas medidas que Arial, Times New Roman y Courier New) y de DejaVu Sans (simbolos), con otro
nombre porque sus licencias lo piden al modificarlas (OFL 1.1 y Bitstream Vera; ver NOTICE). Sin instrucciones de ajuste a
la rejilla: el motor (user/lib/zletra.c) dibuja el contorno tal cual.
Tambien genera user/lib/zp_glifos.h (nombres de glifo de Adobe -> Unicode y codificaciones).
Uso: mkletras.py CARPETA_TTF   (Liberation*.ttf y DejaVuSans.ttf; necesita fonttools y reportlab)"""
import os, sys
from fontTools import subset, agl, ttLib
from fontTools.cffLib import cffStandardStrings
from fontTools.encodings.StandardEncoding import StandardEncoding
from fontTools.encodings.MacRoman import MacRoman
D = sys.argv[1]; R = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
def rng(*a):
    o = set()
    for x in a: o |= set(range(x[0], x[1] + 1)) if isinstance(x, tuple) else {x}
    return o
BASE = rng((0x20, 0x7E), (0xA0, 0x17F), 0x18F, 0x192, (0x1A0, 0x1A1), (0x1AF, 0x1B0), (0x1CD, 0x1DC), (0x1FA, 0x1FF), (0x218, 0x21B), 0x237, 0x259, (0x2C6, 0x2C7), 0x2C9, (0x2D8, 0x2DD), (0x300, 0x304), (0x306, 0x30C), 0x323, 0x327, 0x328,
           (0x37E, 0x3CE), (0x3D1, 0x3D2), 0x3D5, 0x3D6, (0x400, 0x45F), (0x490, 0x491), (0x1E80, 0x1E85), (0x1EA0, 0x1EF9), (0x2010, 0x2027), (0x202F, 0x2030), (0x2032, 0x2033), (0x2039, 0x203A), 0x203C, 0x203E, 0x2044, 0x2070, (0x2074, 0x208E), (0x20A0, 0x20BF),
           0x2105, 0x2113, 0x2116, 0x2120, 0x2122, 0x2126, 0x212E, (0x2150, 0x215E), (0x2190, 0x2195), 0x21A8, 0x2202, 0x2206, 0x220F, 0x2211, 0x2212, 0x2215, 0x2219, 0x221A, 0x221E, 0x221F, 0x2229, 0x222B, 0x2248, 0x2260, 0x2261, 0x2264, 0x2265, 0x2302,
           0x25A0, 0x25A1, 0x25AA, 0x25AB, 0x25B2, 0x25BA, 0x25BC, 0x25C4, 0x25CA, 0x25CB, 0x25CF, 0x25E6, 0x2640, 0x2642, 0x2660, 0x2663, 0x2665, 0x2666, 0x266A, 0xFB01, 0xFB02, 0xFFFD)
CAJAS = rng((0x2500, 0x257F), (0x2580, 0x2593))
SIMB = rng((0x2190, 0x21FF), (0x2200, 0x22FF), (0x2300, 0x2311), 0x2320, 0x2321, 0x2329, 0x232A, (0x239B, 0x23AE), (0x2460, 0x2473), (0x2500, 0x259F), (0x25A0, 0x25FF), (0x2600, 0x266F), (0x2701, 0x27BF), (0x27E6, 0x27EB), 0x2126, 0x2111, 0x211C, 0x2118, 0x2135, 0x3D1, 0x3D2, 0x3D5, 0x3D6, 0x3C2, (0x391, 0x3C9), (0x2460, 0x24FF), 0x20, 0x41, 0x42, 0x43)
F = [('LiberationSans-Regular', 'sans', BASE), ('LiberationSans-Bold', 'sans-n', BASE), ('LiberationSans-Italic', 'sans-c', BASE), ('LiberationSans-BoldItalic', 'sans-nc', BASE),
     ('LiberationSerif-Regular', 'serif', BASE), ('LiberationSerif-Bold', 'serif-n', BASE), ('LiberationSerif-Italic', 'serif-c', BASE), ('LiberationSerif-BoldItalic', 'serif-nc', BASE),
     ('LiberationMono-Regular', 'mono', BASE | CAJAS), ('LiberationMono-Bold', 'mono-n', BASE | CAJAS), ('LiberationMono-Italic', 'mono-c', BASE), ('LiberationMono-BoldItalic', 'mono-nc', BASE), ('DejaVuSans', 'simbolos', SIMB)]
tot = 0
for src, dst, us in F:
    o = subset.Options(); o.hinting = False; o.layout_features = []; o.name_IDs = [0, 1, 2, 4, 6, 13, 14]; o.notdef_outline = True; o.glyph_names = False; o.drop_tables += ['GSUB', 'GPOS', 'GDEF', 'DSIG', 'FFTM', 'gasp', 'kern', 'VDMX', 'hdmx', 'LTSH', 'PCLT', 'meta', 'BASE', 'JSTF', 'MATH']
    f = subset.load_font(os.path.join(D, src + '.ttf'), o); s = subset.Subsetter(o); s.populate(unicodes=us); s.subset(f); nom = 'Zunzun ' + dst
    for r in f['name'].names:
        if r.nameID in (1, 4): r.string = nom
        elif r.nameID == 6: r.string = nom.replace(' ', '-')
    p = os.path.join(R, 'user/res', f'letra-{dst}.ttf'); f.save(p); n = os.path.getsize(p); tot += n; print(f'{dst}: {len(f.getGlyphOrder())} glifos, {n} bytes')
print('total', tot)

# --- nombres de glifo y codificaciones ---
from reportlab.pdfbase import _fontdata as fd
names = {}
for n in agl.AGLFN.items() if False else []: pass
for n, u in agl.AGL2UV.items():
    if len(n) <= 24 and (u < 0x530 or 0x1E00 <= u < 0x1F00 or 0x2000 <= u < 0x2800 or u in (0xFB00, 0xFB01, 0xFB02, 0xFB03, 0xFB04)) and not n.startswith(('uni', 'afii')): names[n] = u
for n, u in agl.AGL2UV.items():
    if n.startswith('afii') and u < 0x530: names[n] = u
names.update({'nbspace': 0xA0, 'sfthyphen': 0xAD, 'ff': 0xFB00, 'ffi': 0xFB03, 'ffl': 0xFB04, 'Delta': 0x394, 'Omega': 0x3A9, 'mu': 0xB5})
ZD = fd.encodings['ZapfDingbatsEncoding']; SY = fd.encodings['SymbolEncoding']
zu = {0x21 + i: 0x2701 + i for i in range(0x7E - 0x20)}   # ZapfDingbats 0x21-0x7E va seguido en Unicode desde U+2701, con estas excepciones
zu.update({0x25: 0x260E, 0x2A: 0x261B, 0x2B: 0x261E, 0x48: 0x2605, 0x6C: 0x25CF, 0x6E: 0x25A0, 0x73: 0x25B2, 0x74: 0x25BC, 0x75: 0x25C6, 0x77: 0x25D7})
for i in range(0xA1, 0xFF): zu[i] = {0xA8: 0x2663, 0xA9: 0x2666, 0xAA: 0x2665, 0xAB: 0x2660, 0xD5: 0x2192, 0xD6: 0x2194, 0xD7: 0x2195}.get(i, 0x2460 + i - 0xAC if 0xAC <= i <= 0xB5 else 0x2776 + i - 0xB6 if 0xB6 <= i <= 0xD4 else 0x2761 + i - 0xA1 if i < 0xA8 else 0x2798 + i - 0xD8)
for c in range(256):
    n = ZD[c]
    if n and n not in ('space', '.notdef') and c in zu: names[n] = zu[c]
L = sorted(names.items()); uni = agl.UV2AGL
def cod(t): return [0 if not t[c] or t[c] == '.notdef' else t[c] for c in range(256)]
o = ['/* Generado por tools/mkletras.py: nombres de glifo (Adobe Glyph List y ZapfDingbats) y codificaciones de PDF. No editar. */', '#pragma once']
blob = ''.join(n + '\\0' for n, _ in L); o.append(f'#define ZG_N {len(L)}')
line = 'static const char ZG_NAMES[] ='; o.append(line); cur = ''
for n, _ in L:
    cur += n + '\\0'
    if len(cur) > 150: o.append(f'  "{cur}"'); cur = ''
o.append(f'  "{cur}";')
us = [u for _, u in L]; o.append('static const u16 ZG_UNI[ZG_N] = {' + ','.join(hex(u) for u in us) + '};')
st = ''; o.append('static const char ZG_STD[] =   /* las 391 cadenas fijas de CFF */')
for n in cffStandardStrings:
    st += n + '\\0'
    if len(st) > 150: o.append(f'  "{st}"'); st = ''
o.append(f'  "{st}";')
def uenc(nm, t): o.append(f'static const u16 {nm}[256] = {{' + ','.join('0' if not n or n not in names else hex(names[n]) for n in t) + '};')
def senc(nm, t):
    idx = {n: i for i, n in enumerate(cffStandardStrings)}; o.append(f'static const u16 {nm}[256] = {{' + ','.join(str(idx.get(n, 0)) if n else '0' for n in t) + '};')
senc('ZE_STD', [n if n != '.notdef' else 0 for n in StandardEncoding]); uenc('ZE_STDU', [n if n != '.notdef' else 0 for n in StandardEncoding]); uenc('ZE_SYM', cod(SY)); uenc('ZE_ZAPF', cod(ZD))
mac = [None] * 256
for c in range(32, 256):
    ch = bytes([c]).decode('mac_roman')
    mac[c] = ord(ch) if c != 127 else 0
o.append('static const u16 ZE_MAC[256] = {' + ','.join(hex(v) if v else '0' for v in mac) + '};')
win = [0] * 256
for c in range(32, 256):
    try: win[c] = ord(bytes([c]).decode('cp1252'))
    except UnicodeDecodeError: win[c] = 0x2022
win[127] = 0x2022; win[0xA0] = 0x20; win[0xAD] = 0x2D
o.append('static const u16 ZE_WIN[256] = {' + ','.join(hex(v) if v else '0' for v in win) + '};')
open(os.path.join(R, 'user/lib/zp_glifos.h'), 'w').write('\n'.join(o) + '\n'); print('zp_glifos.h:', len(L), 'nombres')
