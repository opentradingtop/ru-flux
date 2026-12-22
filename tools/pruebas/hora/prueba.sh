#!/bin/bash
# user/lib/zhora.c en el Mac: las zonas contra las de Python, hora a hora, de 2026 a 2037; y un equipo de mentira con su reloj, su WiFi y sus servidores de hora
set -e; cd "$(dirname "$0")"; D="$(mktemp -d)"; cp z.h t.c "$D/"
python3 -I - "$D" <<'P'
import sys; m = open('../../../kernel/main.c', encoding='utf8').read(); i = m.index('static i64 civ('); f = m.index('static void mueve('); open(sys.argv[1] + '/mueve.c', 'w').write(m[i:m.index('\n}\n', f) + 3])
P
cp ../../../user/lib/zhora.c ../../../user/lib/zonas_tab.h "$D/"; cc -w -std=gnu11 -O1 -fsanitize=undefined,address -I"$D" -o "$D/t" "$D/t.c"; "$D/t"; "$D/t" zonas > "$D/z.txt"
python3 -I - "$D/z.txt" <<'P'
import sys, datetime; from zoneinfo import ZoneInfo
mal = n = 0
for l in open(sys.argv[1]):
    z, *v = l.split(); zi = ZoneInfo(z)
    for k, x in enumerate(v):
        n += 1; o = int(datetime.datetime.fromtimestamp((29453760 + k * 60) * 60, zi).utcoffset().total_seconds()) // 60
        if o != int(x): mal += 1; mal < 6 and print('MAL', z, datetime.datetime.fromtimestamp((29453760 + k * 60) * 60, zi), x, o)
print(f'FALLO: {mal} horas mal' if mal else f'zonas: {n} horas iguales a las de la base de datos tz: BIEN'); sys.exit(mal > 0)
P
rm -rf "$D"
