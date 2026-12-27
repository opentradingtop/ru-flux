#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Dibuja user/res/letra-signos.ttf: los signos que usan las apps web y que no estan en las otras letras (flechas de recargar,
ventanas, banderas, teclas del Mac, Braille...). Dibujo propio, hecho aqui a base de trazos. Uso: haz_signos.py SALIDA.ttf"""
import struct, sys
from math import cos, sin, pi, hypot, atan2, radians
EM = 1000; G = {}   # caracter -> (avance, contornos)
def gira(p):   # todos los contornos en el mismo sentido: asi pueden montarse unos sobre otros
    a = sum(p[i - 1][0] * p[i][1] - p[i][0] * p[i - 1][1] for i in range(len(p))); return p if a < 0 else p[::-1]
def arco(cx, cy, r, a, b, n=0, ry=None):
    n = n or max(3, int(abs(b - a) / 12)); return [(cx + r * cos(radians(a + (b - a) * i / n)), cy + (ry or r) * sin(radians(a + (b - a) * i / n))) for i in range(n + 1)]
def disco(cx, cy, r): return [gira(arco(cx, cy, r, 0, 360, 20 if r > 60 else 10)[:-1])]
def poli(*p): return [gira(list(p))]
def caja(x, y, w, h): return poli((x, y), (x + w, y), (x + w, y + h), (x, y + h))
def raya(p, g=70, cierra=False):   # un trazo de grosor g por esos puntos, con las esquinas redondas
    r = []; q = p + [p[0]] if cierra else p
    for (a, b), (c, d) in zip(q, q[1:]):
        l = hypot(c - a, d - b)
        if l < 1: continue
        x, y = (b - d) / l * g / 2, (c - a) / l * g / 2; r += poli((a + x, b + y), (c + x, d + y), (c - x, d - y), (a - x, b - y))
    if len(q) > 2:
        for a, b in (q if cierra else q[1:-1]): r += disco(a, b, g / 2)
    return r
def punta(x, y, ang, t=170):   # cabeza de flecha maciza con la punta en x,y
    a = radians(ang); f = lambda u, v: (x + u * cos(a) - v * sin(a), y + u * sin(a) + v * cos(a)); return poli(f(0, 0), f(-t, t * .62), f(-t, -t * .62))
def abierta(x, y, ang, t=170, g=70):
    a = radians(ang); f = lambda u, v: (x + u * cos(a) - v * sin(a), y + u * sin(a) + v * cos(a)); return raya([f(-t, t * .8), (x, y), f(-t, -t * .8)], g)
def marco(x, y, w, h, g=65): return raya([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], g, True)
def aro(cx, cy, r, g=65): return raya(arco(cx, cy, r, 0, 360, 24)[:-1], g, True)
def pon(c, *v, w=EM): G[ord(c) if isinstance(c, str) else c] = (w, [p for q in v for p in q])
def espejo(c, d):
    w, v = G[ord(c)]; G[ord(d)] = (w, [gira([(w - x, y) for x, y in p]) for p in v])
def voltea(c, d, m=360):
    w, v = G[ord(c)]; G[ord(d)] = (w, [gira([(x, 2 * m - y) for x, y in p]) for p in v])
C = 360   # la altura del centro
pon('⟳', raya(arco(500, C, 330, 55, -245, 26), 80), punta(500 + 330 * cos(radians(38)) + 40, C + 330 * sin(radians(55)) - 95, -48, 230)); espejo('⟳', '⟲')
pon('⭮', *[G[ord('⟳')][1]]); pon('⭯', *[G[ord('⟲')][1]])
pon('⧉', marco(130, 30, 480, 480), raya([(370, 640), (370, 690), (870, 690), (870, 190), (740, 190)], 65), raya([(370, 510), (370, 690)], 65))
pon('＋', raya([(500, 60), (500, 660)], 80), raya([(200, C), (800, C)], 80))
pon('⬤', disco(500, C, 440))
pon('⚑', raya([(230, -60), (230, 780)], 80), poli((230, 760), (820, 560), (230, 330)), w=900); pon('⚐', raya([(230, -60), (230, 780)], 80), raya([(230, 750), (790, 555), (230, 350)], 60), w=900)
pon('⤳', raya([(90, C)] + [(90 + i * 20, C + 70 * sin(i * pi / 6)) for i in range(1, 31)] + [(760, C)], 65), punta(920, C, 0, 210))
pon('⛶', *[raya(p, 80) for p in ([(140, 520), (140, 720), (340, 720)], [(660, 720), (860, 720), (860, 520)], [(860, 200), (860, 0), (660, 0)], [(340, 0), (140, 0), (140, 200)])])
pon('⁀', raya(arco(400, 480, 330, 20, 160, 12, 260), 60), w=800); pon('‿', raya(arco(400, 60, 330, 200, 340, 12, 260), 60), w=800)
_c = [raya([(370, 230), (630, 230), (630, 490), (370, 490)], 65, True)] + [raya(arco(500 + sx * 235, C + sy * 235, 105, 0, 360, 16)[:-1], 65, True) for sx in (-1, 1) for sy in (-1, 1)]; pon('⌘', *_c)
chico = lambda x: [(a * .6, b * .6 + 330) for a, b in x]
pon('⁰', raya([(200 + 105 * cos(i * pi / 10), 560 + 160 * sin(i * pi / 10)) for i in range(20)], 50, True), w=400)
pon('⁻', raya([(60, 560), (340, 560)], 55), w=400); pon('⁺', raya([(60, 560), (340, 560)], 55), raya([(200, 420), (200, 700)], 55), w=400); pon('⁼', raya([(60, 510), (340, 510)], 50), raya([(60, 620), (340, 620)], 50), w=400)
pon('⁽', raya(arco(330, 560, 190, 125, 235, 8, 240), 50), w=300); pon('⁾', raya(arco(-30, 560, 190, -55, 55, 8, 240), 50), w=300)
pon('、', raya([(130, 130), (310, -40)], 100)); pon('。', aro(220, 60, 100, 55)); pon('〜', raya([(120 + i * 38, C + 80 * sin(i * pi / 10)) for i in range(21)], 70))
hexa = lambda r: [(500 + r * cos(radians(60 * i + 30)), C + r * sin(radians(60 * i + 30))) for i in range(6)]
pon('⌬', raya(hexa(400), 65, True), aro(500, C, 210, 55)); pon('⏣', raya(hexa(400), 65, True), aro(500, C, 210, 55))
pon('⟶', raya([(80, C), (1300, C)], 70), abierta(1420, C, 0, 220), raya([(1300, C), (1420, C)], 70), w=1500); espejo('⟶', '⟵'); pon('⟷', raya([(80, C), (1420, C)], 70), abierta(1430, C, 0, 220), abierta(70, C, 180, 220), w=1500)
pon('⟹', raya([(80, C + 95), (1300, C + 95)], 65), raya([(80, C - 95), (1300, C - 95)], 65), abierta(1430, C, 0, 280), w=1500); espejo('⟹', '⟸')
pon('⤒', raya([(180, 740), (820, 740)], 75), raya([(500, -20), (500, 640)], 75), abierta(500, 655, 90, 240)); voltea('⤒', '⤓')
pon('⌫', raya([(60, C), (330, 640), (940, 640), (940, 80), (330, 80)], 70, True), raya([(480, 490), (760, 230)], 70), raya([(480, 230), (760, 490)], 70)); espejo('⌫', '⌦'); pon('⌧', marco(110, 80, 780, 560), raya([(340, 520), (660, 200)], 70), raya([(340, 200), (660, 520)], 70))
pon('⌕', aro(560, 440, 260, 75), raya([(375, 255), (150, 30)], 95))
def rueda(d, r1, r2, g): return raya([(500 + r * cos(a), C + r * sin(a)) for i in range(d) for r, a in ((r1, (i - .28) * 2 * pi / d), (r2, (i - .18) * 2 * pi / d), (r2, (i + .18) * 2 * pi / d), (r1, (i + .28) * 2 * pi / d))], g, True)
pon('⛭', rueda(8, 300, 400, 60), aro(500, C, 130, 60)); pon('⛮', rueda(8, 300, 400, 60), aro(500, C, 130, 60), raya([(500, C + 130), (500, C + 290)], 50), raya([(500, C - 130), (500, C - 290)], 50))
pon('ⓘ', aro(500, C, 390, 65), disco(500, 545, 55), raya([(500, 420), (500, 160)], 85)); pon('⏻', raya(arco(500, 330, 330, 125, 415, 24), 85), raya([(500, 400), (500, 760)], 85)); pon('⏼', raya([(500, 0), (500, 720)], 90))
pon('⌥', raya([(80, 660), (330, 660), (650, 60), (920, 60)], 80), raya([(600, 660), (920, 660)], 80)); pon('⎋', raya(arco(500, 330, 330, 170, 460, 24), 75), raya([(500, 330), (190, 640)], 75), abierta(170, 660, 135, 230, 75)); pon('⎇', raya([(80, 660), (330, 660), (650, 60), (920, 60)], 80), raya([(540, 660), (920, 660)], 80))
pon('⛁', *[raya(arco(500, y, 360, a, b, 14, 130), 60) for y, a, b in ((480, 0, 360), (300, 180, 360), (120, 180, 360))], raya([(140, 480), (140, 120)], 60), raya([(860, 480), (860, 120)], 60)); pon('⛃', *[G[ord('⛁')][1]])
pon('⑂', raya([(500, 0), (500, 330), (240, 700)], 80), raya([(500, 330), (760, 700)], 80)); voltea('⑂', '⑃')
pon('⤢', raya([(200, 60), (800, 660)], 75), abierta(830, 690, 45, 260, 75), abierta(170, 30, 225, 260, 75)); espejo('⤢', '⤡')
pon('🖧', *[marco(x, y, 260, 200, 55) for x, y in ((370, 500), (80, 20), (660, 20))], raya([(500, 500), (500, 360)], 55), raya([(210, 220), (210, 360), (790, 360), (790, 220)], 55))
pon('⏵', poli((250, 700), (250, 20), (820, C))); espejo('⏵', '⏴'); pon('⏶', poli((160, 90), (840, 90), (500, 660))); voltea('⏶', '⏷')
pon('⎘', marco(170, 0, 480, 600, 60), raya([(350, 720), (840, 720), (840, 140)], 60)); pon('⎙', marco(120, 180, 760, 300, 60), marco(290, 480, 420, 240, 60), marco(290, -20, 420, 200, 60)); pon('⎌', raya(arco(520, 320, 300, 150, -120, 20), 75), abierta(210, 420, 230, 230, 75))
pon('␣', raya([(130, 160), (130, -20), (870, -20), (870, 160)], 75)); pon('⌗', raya([(350, 0), (350, 720)], 60), raya([(650, 0), (650, 720)], 60), raya([(140, 210), (860, 210)], 60), raya([(140, 510), (860, 510)], 60)); pon('⌖', aro(500, C, 260, 60), *[raya([(500 + a * cos(r), C + a * sin(r)) for a in (130, 420)], 60) for r in (0, pi / 2, pi, 3 * pi / 2)]); pon('⍟', aro(500, C, 390, 60), poli(*[(500 + (290, 120)[i % 2] * cos(pi / 2 + i * pi / 5), C + (290, 120)[i % 2] * sin(pi / 2 + i * pi / 5)) for i in range(10)]))
pon('⁝', *[disco(170, y, 50) for y in (80, 360, 640)], w=340); pon('⁞', *[disco(170, y, 45) for y in (30, 250, 470, 690)], w=340); pon('⦿', aro(500, C, 390, 65), disco(500, C, 210)); pon('⎯', raya([(0, C), (1000, C)], 60))
pon('⚲', aro(500, 500, 240, 70), raya([(500, 260), (500, -60)], 70)); pon('⚿', marco(90, 20, 820, 680, 55), aro(330, C, 120, 60), raya([(450, C), (780, C), (780, 240)], 60), raya([(660, C), (660, 260)], 60)); pon('⛨', raya([(500, 760), (840, 640), (800, 250), (500, -60), (200, 250), (160, 640)], 65, True), raya([(500, 580), (500, 180)], 80), raya([(320, 410), (680, 410)], 80))
pon('⛯', aro(500, C, 380, 60), disco(500, C, 90), *[raya([(500 + a * cos(r), C + a * sin(r)) for a in (150, 380)], 60) for r in (i * pi / 3 for i in range(6))]); pon('⎈', aro(500, C, 260, 60), disco(500, C, 70), *[raya([(500 + a * cos(r), C + a * sin(r)) for a in (60, 420)], 60) for r in (i * pi / 4 for i in range(8))])
pon('‴', *[raya([(x + 70, 740), (x, 500)], 65) for x in (90, 260, 430)], w=600); pon('⏚', raya([(500, 740), (500, 400)], 70), raya([(140, 400), (860, 400)], 70), raya([(270, 240), (730, 240)], 70), raya([(400, 80), (600, 80)], 70)); pon('⏛', raya([(80, 420), (920, 420)], 70), raya([(500, 420), (500, 60)], 70))
pon('⎍', raya([(60, 60), (260, 60), (260, 660), (740, 660), (740, 60), (940, 60)], 70)); pon('⎎', raya([(60, 60), (240, 60), (400, 660), (760, 660)], 70), raya([(240, 60), (600, 60), (760, 660), (940, 660)], 70)); pon('⎓', raya([(80, 480), (920, 480)], 75), *[raya([(x, 240), (x + 200, 240)], 75) for x in (80, 400, 720)])
grande = lambda x, a: raya([(x, 640), (x + a * 280, C), (x, 80)], 70)
pon('⫸', *[grande(x, 1) for x in (130, 330, 530)]); espejo('⫸', '⫷'); pon('⮕', poli((60, 480), (560, 480), (560, 680), (940, C), (560, 40), (560, 240), (60, 240))); pon('⮌', raya([(300, 160), (650, 160)] + arco(650, C, 200, -90, 90, 10) + [(200, 560)], 80), punta(90, 560, 180, 230)); pon('⮐', raya([(860, 700), (860, 260), (300, 260)], 80), punta(110, 260, 180, 240))
pon('⮂', raya([(300, 520), (900, 520)], 75), punta(90, 520, 180, 240), raya([(300, 200), (900, 200)], 75), punta(90, 200, 180, 240)); espejo('⮂', '⮃'); pon('⟰', *[raya([(x, 0), (x, 560)], 60) for x in (330, 500, 670)], abierta(500, 740, 90, 330, 65)); voltea('⟰', '⟱')
tri = [(500 + 330 * cos(radians(90 + 120 * i)), C - 40 + 330 * sin(radians(90 + 120 * i))) for i in range(3)]
_r = [z for i in range(3) for z in raya([(tri[i][0] * .72 + tri[(i + 1) % 3][0] * .28, tri[i][1] * .72 + tri[(i + 1) % 3][1] * .28), (tri[i][0] * .2 + tri[(i + 1) % 3][0] * .8, tri[i][1] * .2 + tri[(i + 1) % 3][1] * .8)], 80) + punta(tri[(i + 1) % 3][0], tri[(i + 1) % 3][1], (atan2(tri[(i + 1) % 3][1] - tri[i][1], tri[(i + 1) % 3][0] - tri[i][0]) * 180 / pi), 210)]; pon('♲', _r); pon('♺', _r)
pon('⚘', aro(500, 560, 150, 60), raya([(500, 410), (500, -40)], 60), raya([(500, 120), (700, 260)], 60), raya([(500, 60), (300, 200)], 60)); pon('⚊', raya([(100, C), (900, C)], 110)); pon('⚋', raya([(100, C), (430, C)], 110), raya([(570, C), (900, C)], 110)); pon('⏦', raya([(120 + i * 38, C + 120 * sin(i * pi / 10)) for i in range(21)], 70)); pon('⏧', raya([(80, C), (300, C)], 70), raya([(700, C), (920, C)], 70), aro(500, C, 200, 65))
pon('⌓', raya([(130, 200), (870, 200)], 65), raya(arco(500, 200, 370, 0, 180, 18), 65)); pon('℃', aro(150, 640, 85, 50), raya(arco(620, C, 290, 50, 310, 20, 350), 80)); pon('℉', aro(150, 640, 85, 50), raya([(420, 0), (420, 710), (820, 710)], 80), raya([(420, C), (760, C)], 80))
# cuadrados, rombos y circulos a medias, y otras formas
_q = lambda: marco(150, 10, 700, 700, 60); _d = lambda r: [(500 + r, C), (500, C + r), (500 - r, C), (500, C - r)]
pon('⬒', _q(), caja(150, C, 700, 350)); pon('⬓', _q(), caja(150, 10, 700, 350)); pon('⬔', _q(), poli((850, 710), (850, 10), (150, 10))); pon('⬕', _q(), poli((150, 710), (850, 710), (150, 10)))
for _i, _s in enumerate('⬖⬘⬗⬙'): pon(_s, raya(_d(400), 60, True), poli(*[(500 + 400 * cos(radians(_a)), C + 400 * sin(radians(_a))) for _a in ((90, 180, 270), (0, 90, 180), (270, 0, 90), (180, 270, 0))[_i]]))
pon('⬚', *[raya([(150 + 700 * t / 7 if k % 2 == 0 else 150 + 350 * (k - 1), 10 + 350 * k if k % 2 == 0 else 10 + 700 * t / 7), (150 + 700 * (t + 1) / 7 if k % 2 == 0 else 150 + 350 * (k - 1), 10 + 350 * k if k % 2 == 0 else 10 + 700 * (t + 1) / 7)], 60) for k in range(4) for t in (0, 2, 4, 6)])
_n = lambda n, r, g: [(500 + r * cos(radians(90 + g + 360 * i / n)), C + r * sin(radians(90 + g + 360 * i / n))) for i in range(n)]
pon('⬟', poli(*_n(5, 430, 0))); pon('⬠', raya(_n(5, 400, 0), 60, True)); pon('⬢', poli(*_n(6, 430, 0))); pon('⬡', raya(_n(6, 400, 0), 60, True)); pon('⬣', poli(*_n(6, 430, 30)))
pon('⬥', poli(*_d(330))); pon('⬦', raya(_d(300), 60, True)); pon('⬧', poli((500, C + 380), (760, C), (500, C - 380), (240, C))); pon('⬨', raya([(500, C + 350), (740, C), (500, C - 350), (260, C)], 60, True)); pon('⬩', poli(*_d(200)))
pon('⬬', [gira(arco(500, C, 430, 0, 360, 24, 230)[:-1])]); pon('⬭', raya(arco(500, C, 400, 0, 360, 24, 200)[:-1], 60, True)); pon('⬮', [gira(arco(500, C, 230, 0, 360, 24, 430)[:-1])]); pon('⬯', raya(arco(500, C, 200, 0, 360, 24, 400)[:-1], 60, True)); pon('⭘', aro(500, C, 370, 90))
_e = [(500 + r * cos(radians(90 + 36 * i)), C + r * sin(radians(90 + 36 * i))) for i in range(10) for r in ((330, 135)[i % 2],)]; pon('⭑', [gira(_e)]); pon('⭒', raya(_e, 50, True))
for _s, _a in zip('⬀⬁⬂⬃', (45, 135, -45, -135)): pon(_s, raya([(500 - 330 * cos(radians(_a)), C - 330 * sin(radians(_a))), (500 + 200 * cos(radians(_a)), C + 200 * sin(radians(_a)))], 130), punta(500 + 420 * cos(radians(_a)), C + 420 * sin(radians(_a)), _a, 300))
for _s, _a in zip('⬈⬉⬊⬋', (45, 135, -45, -135)): pon(_s, raya([(500 - 330 * cos(radians(_a)), C - 330 * sin(radians(_a))), (500 + 200 * cos(radians(_a)), C + 200 * sin(radians(_a)))], 170), punta(500 + 420 * cos(radians(_a)), C + 420 * sin(radians(_a)), _a, 330))
pon('⬌', raya([(250, C), (750, C)], 170), punta(960, C, 0, 330), punta(40, C, 180, 330)); pon('⬍', raya([(500, C - 250), (500, C + 250)], 170), punta(500, C + 440, 90, 330), punta(500, C - 440, -90, 330)); pon('⬄', raya([(250, C), (750, C)], 110), punta(960, C, 0, 300), punta(40, C, 180, 300))
for _i, _s in enumerate('⚀⚁⚂⚃⚄⚅'): pon(_s, _q(), *[disco(500 + 200 * x, C + 200 * y, 70) for x, y in ([(0, 0)], [(-1, 1), (1, -1)], [(-1, 1), (0, 0), (1, -1)], [(-1, 1), (1, 1), (-1, -1), (1, -1)], [(-1, 1), (1, 1), (0, 0), (-1, -1), (1, -1)], [(-1, 1), (1, 1), (-1, 0), (1, 0), (-1, -1), (1, -1)])[_i]])   # dados
for i, t in enumerate(('I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X')):   # numeros romanos
    x, v = 90, []
    for k in t:
        if k == 'I': v += raya([(x + 40, 20), (x + 40, 690)], 85); x += 200
        elif k == 'V': v += raya([(x, 690), (x + 220, 20), (x + 440, 690)], 85); x += 540
        else: v += raya([(x, 690), (x + 420, 20)], 85) + raya([(x + 420, 690), (x, 20)], 85); x += 520
    pon(0x2160 + i, v, w=x - 30)
for b in range(256):   # Braille: puntos 1 a 8
    pon(0x2800 + b, *[disco(220 + 260 * x, 690 - 220 * y, 72) for k, (x, y) in enumerate(((0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3))) if b >> k & 1], w=700)
# --- el archivo TrueType
def gl(v):
    if not v: return b''
    v = [[(round(x), round(y)) for x, y in p] for p in v]; xs = [x for p in v for x, _ in p]; ys = [y for p in v for _, y in p]
    r = struct.pack('>hhhhh', len(v), min(xs), min(ys), max(xs), max(ys)); f = -1
    for p in v: f += len(p); r += struct.pack('>H', f)
    fl, X, Y, px, py = b'', b'', b'', 0, 0
    for p in v:
        for x, y in p:
            dx, dy, px, py, m = x - px, y - py, x, y, 1
            if dx == 0: m |= 16
            elif -256 < dx < 256: m |= 2 | (16 if dx > 0 else 0); X += bytes([abs(dx)])
            else: X += struct.pack('>h', dx)
            if dy == 0: m |= 32
            elif -256 < dy < 256: m |= 4 | (32 if dy > 0 else 0); Y += bytes([abs(dy)])
            else: Y += struct.pack('>h', dy)
            fl += bytes([m])
    r += b'\0\0' + fl + X + Y; return r + b'\0' * (-len(r) % 4)
cs = sorted(G); gs = [(500, gl(marco(80, 0, 340, 700, 40)))] + [(G[c][0], gl(G[c][1])) for c in cs]; loca, glyf = [0], b''
for _, g in gs: glyf += g; loca.append(len(glyf))
tr = []   # tramos seguidos para el cmap de formato 12
for i, c in enumerate(cs):
    if tr and tr[-1][1] == c - 1: tr[-1][1] = c
    else: tr.append([c, c, i + 1])
sub = struct.pack('>HHIII', 12, 0, 16 + 12 * len(tr), 0, len(tr)) + b''.join(struct.pack('>III', *t) for t in tr)
def nombres(*v):   # la tabla de nombres: familia, estilo, completo y PostScript (los pide Firefox, que la usa cuando a sus letras les falta un signo)
    r, t = b'', b''
    for i, x in v: x = x.encode('utf-16-be'); r += struct.pack('>HHHHHH', 3, 1, 0x409, i, len(x), len(t)); t += x
    return struct.pack('>HHH', 0, len(v), 6 + 12 * len(v)) + r + t
T = {
    b'cmap': struct.pack('>HHHHI', 0, 1, 3, 10, 12) + sub, b'glyf': glyf, b'loca': b''.join(struct.pack('>I', x) for x in loca),
    b'head': struct.pack('>IIIIHHQQhhhhHHhhh', 0x10000, 0x10000, 0, 0x5F0F3CF5, 3, EM, 0, 0, 0, -100, 1500, 850, 0, 8, 2, 1, 0),
    b'hhea': struct.pack('>IhhhHhhhhhhhhhhhH', 0x10000, 800, -200, 0, 1500, 0, 0, 1500, 1, 0, 0, 0, 0, 0, 0, 0, len(gs)), b'hmtx': b''.join(struct.pack('>Hh', w, 0) for w, _ in gs),
    b'maxp': struct.pack('>IHHHHHHHHHHHHHH', 0x10000, len(gs), 2000, 200, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0), b'name': nombres((1, 'Ru Flux Signos'), (2, 'Regular'), (4, 'Ru Flux Signos'), (6, 'RuFluxSignos')),
    b'OS/2': struct.pack('>HhHHHhhhhhhhhhhh10sIIII4sHHHhhhHHII', 3, 1000, 400, 5, 0, 650, 600, 0, 75, 650, 600, 0, 350, 50, 300, 0, bytes(10), 0, 0, 0, 0, b'RFLX', 64, min(cs[0], 0xffff), 0xffff, 800, -200, 0, 850, 100, 0, 0) + struct.pack('>hhHHH', 500, 700, 0, 32, 1), b'post': struct.pack('>IIhhIIIII', 0x30000, 0, -100, 50, 0, 0, 0, 0, 0)}
o = 12 + 16 * len(T); d = struct.pack('>IHHHH', 0x10000, len(T), 128, 3, len(T) * 16 - 128); z = b''
for k in sorted(T): b = T[k]; q = b + b'\0' * (-len(b) % 4); d += struct.pack('>4sIII', k, sum(struct.unpack(f'>{len(q) // 4}I', q)) & 0xffffffff, o + len(z), len(b)); z += q
open(sys.argv[1], 'wb').write(d + z); print(f'{len(cs)} signos, {len(d + z)} octetos')
