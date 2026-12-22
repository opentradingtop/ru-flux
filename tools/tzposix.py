"""Minutos que suma una zona (cadena POSIX, como 'CET-1CEST,M3.5.0,M10.5.0/3') en un momento dado. Igual que tz_regla de user/lib/zhora.c."""
import re, datetime
def _h(s): m = re.fullmatch(r'([+-]?)(\d+)(?::(\d+))?', s); v = int(m[2]) * 60 + int(m[3] or 0); return -v if m[1] == '-' else v
def _cambio(y, r):
    f, _, h = r.partition('/'); m, w, d = map(int, f[1:].split('.')); x = datetime.date(y, m, 1); x += datetime.timedelta((d - x.isoweekday() % 7) % 7 + 7 * (w - 1))
    while x.month != m: x -= datetime.timedelta(7)
    return (x - datetime.date(1970, 1, 1)).days * 1440 + (_h(h) if h else 120)
def minutos(r, t):
    p = re.fullmatch(r'(<[^>]+>|[A-Za-z]+)([+-]?[\d:]+)(?:(<[^>]+>|[A-Za-z]+)([+-]?[\d:]+)?,([^,]+),([^,]+))?', r); b = -_h(p[2])
    if not p[3]: return b
    v = -_h(p[4]) if p[4] else b + 60; y = (datetime.date(1970, 1, 1) + datetime.timedelta((t + b) // 1440)).year; a, c = _cambio(y, p[5]) - b, _cambio(y, p[6]) - v
    return v if (a <= t < c if a < c else t >= a or t < c) else b
