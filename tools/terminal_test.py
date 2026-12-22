#!/usr/bin/env python3
"""El Terminal en QEMU: las ordenes de un guion dejan lo que escriben en archivos, y aqui se comprueba uno a uno. Medio minuto.  tools/terminal_test.py CARPETA   (PUERTO=4304, MODO=uefi)
Aparte, las teclas: logo al abrir, Tabulador, Ctrl+C, historial, y lo que se teclea mientras trabaja una orden."""
import concurrent.futures, hashlib, io, os, re, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4304'))
z = io.BytesIO(); Z = zipfile.ZipFile(z, 'w', zipfile.ZIP_DEFLATED); Z.writestr('dentro/uno.txt', 'uno\n' * 500); Z.writestr('dos.txt', 'dos\n'); Z.writestr('../fuera.txt', 'no\n'); Z.close()
FRUTAS = 'pera\nManzana\nuva\npera\nnaranja\nÁrbol\n10 diez\n9 nueve\n'; BIN = bytes(range(256)) * 40
A = {'T/frutas.txt': FRUTAS.encode(), 'T/otras.txt': FRUTAS.replace('uva\n', 'kiwi\n').encode(), 'T/datos.bin': BIN, 'T/c.zip': z.getvalue(), 'T/arbol/a/b/hondo.txt': b'hondo\n', 'T/arbol/x.txt': b'x\n', 'T/col.txt': 'ana 3 rojo\nluis 1 azul\neva 2 verde\n'.encode(), 'T/con espacio.txt': b'espacio\n'}
G = [   # (archivo, orden, lo que tiene que salir: texto, expresion regular o funcion)
    ('ls', 'ls', lambda s: s.split('\n')[:-1] == sorted(['arbol/', 'c.zip', 'col.txt', 'con espacio.txt', 'datos.bin', 'frutas.txt', 'otras.txt', 'p.txt', 'S/'], key=str.lower)),
    ('ls-l', 'ls -l frutas.txt', r'^ +\d+ B  \d\d/\d\d/20\d\d \d\d:\d\d +frutas.txt\n$'), ('ls-S', 'ls -S *.txt | head -n 1', 'p.txt\n'), ('glob', 'echo *.bin "*.bin" fru?as.txt', 'datos.bin *.bin frutas.txt\n'),
    ('sort', 'sort frutas.txt', '10 diez\n9 nueve\nÁrbol\nManzana\nnaranja\npera\npera\nuva\n'), ('sort-n', 'sort -n -k 2 col.txt', 'luis 1 azul\neva 2 verde\nana 3 rojo\n'), ('tuberia', 'sort frutas.txt | uniq -c | grep -v " 1 "', '      2 pera\n'), ('sort-u', 'sort -u -r frutas.txt | head -n 2', 'uva\npera\n'),
    ('grep', 'grep -n era frutas.txt', '1:pera\n4:pera\n'), ('grep-i', 'grep -i arbol frutas.txt', 'Árbol\n'), ('grep-re', 'grep "^[0-9]" frutas.txt ; grep "^.*z$" frutas.txt', '10 diez\n'), ('grep-c', 'grep -c pera frutas.txt', '2\n'), ('grep-r', 'grep -r -l hondo arbol', '/sys/T/arbol/a/b/hondo.txt\n'),
    ('wc', 'cat frutas.txt | wc -l', '8 \n'), ('tail', 'tail -2 frutas.txt', '10 diez\n9 nueve\n'), ('tac', 'head -n 3 frutas.txt | tac', 'uva\nManzana\npera\n'), ('cut', 'cut -f 3 col.txt', 'rojo\nazul\nverde\n'), ('cut-d', 'echo a:b:c | cut -d : -f 2', 'b\n'), ('tr', 'echo hola | tr a-z A-Z', 'HOLA\n'),
    ('diff', 'diff frutas.txt otras.txt', '    3 - uva\n    3 + kiwi\n'), ('hex', 'hex -n 16 datos.bin', r'^00000000  00 01 02 .* 07  08 .* 0f  \.{16}\n'), ('sha', 'sha256 datos.bin', hashlib.sha256(BIN).hexdigest() + '  datos.bin\n'), ('sha-t', 'cat frutas.txt | sha256', hashlib.sha256(FRUTAS.encode()).hexdigest() + '  -\n'),
    ('arbol', 'arbol arbol', '/sys/T/arbol\n├── a\n│   └── b\n│       └── hondo.txt\n└── x.txt\n2 carpetas, 2 archivos\n'), ('buscar', 'buscar /sys/T HONDO', '/sys/T/arbol/a/b/hondo.txt\n'), ('find', 'find arbol -name *.txt | wc -l', '2 \n'), ('du', 'du -s arbol', r'^ +8 B  en 2 archivos\n'), ('tipo', 'tipo datos.bin c.zip frutas.txt', r'(?s)datos, 10240 bytes.*ZIP.*texto, '),
    ('cp-r', 'cp -r arbol copia && arbol copia | tail -n 1', '2 carpetas, 2 archivos\n'), ('rm-r', 'rm -r copia && ls copia', ''), ('no-r', 'rm arbol || echo no', 'no\n'), ('raiz', 'rm -r /sys || echo no', 'no\n'), ('raiz2', 'rm -r ../ZUNZUN || echo no', 'no\n'), ('siguen', 'ls arbol ; ls -a .. | grep ZUNZUN', 'a/\nx.txt\nZUNZUN/\n'), ('mkdir-p', 'mkdir -p n1/n2/n3 && echo hecho > n1/n2/n3/f && cat n1/n2/n3/f', 'hecho\n'), ('mv', 'mv n1/n2/n3/f n1/g && ls n1', 'g\nn2/\n'), ('limpia', 'rm -r n1 ; ls n1 || echo no', 'no\n'),
    ('y', 'ls nada && echo si || echo no', 'no\n'), ('mas', 'echo uno > S/m ; echo dos >> S/m ; cat S/m', 'uno\ndos\n'), ('entra', 'wc -w < col.txt', '9 \n'), ('comillas', 'echo "a | b" \'c > d\' e\\ f', 'a | b c > d e f\n'), ('espacio', 'cat "con espacio.txt"', 'espacio\n'), ('var', 'echo $PWD $USER', '/sys/T admin\n'), ('tilde', 'echo ~/x', '/sys/DOCS/x\n'),
    ('calc', 'calcula 2*(3+4)^2 - 10/4', '95.5\n'), ('calc2', 'calcula raiz 144 + 0,5', '12.5\n'), ('calc3', 'calcula 1/0 || echo no', 'no\n'), ('seq', 'seq 3 -1 | tr "\\n" ","', '3,2,1,0,-1,'), ('fecha', 'fecha +%Y-%m-%d', r'^20\d\d-\d\d-\d\d\n$'), ('cal', 'cal 2 2028', r'(?s)febrero 2028.*lu ma mi ju vi sá do.*28 29'), ('cual', 'cual ll ls lumen', r'(?s)alias de "ls -l".*orden del Terminal.*/rd/bin/lumen'),
    ('alias', "alias saluda='echo hola a' ; saluda todos", 'hola a todos\n'), ('unzip-l', 'unzip -l c.zip | tail -n 1', '3 en total, 1 KB\n'), ('unzip', 'unzip c.zip S/z ; cat S/z/dos.txt ; wc -l S/z/dentro/uno.txt', r'(?s)500 S/z/dentro/uno.txt'), ('version', 'version', r'^Ru Flux \d'), ('quien', 'whoami', 'admin\n'), ('sistema', 'sistema', r'(?s)^admin@.*Sistema: Ru Flux.*Memoria: \d+ MB de '), ('df', 'df | grep sys', r'^/sys'), ('ayuda', 'ayuda grep', r'(?s)^grep \[-i\].*las líneas que tienen'), ('dice', 'zunzun hola', r'< hola >')]
def guion():
    s = 'cd /sys/T\nmkdir S\n' + ''.join(f'( {o} )\n' if 0 else f'{redir(o, n)}\n' for n, o, _ in G) + 'cd /sys\necho fin > /sys/T/S/fin\n'
    img = disco(out, 'guion', {**A, 'T/p.txt': s.encode() + b'# relleno ' + b'.' * 12000 + b'\n'}, 'terminal_logo=0\nzona=Europe/Madrid\n')
    t = vm(out, 'guion', img, INI + TERM + ['type:ejecuta /sys/T/p.txt\n', 'sleep:9', 'shot:guion', 'type:apagar\n', 'exit:30'], P)
    D = imgfs.Fat(img)
    for n, o, q in G:
        try: s = D.get(f'T/S/o-{n}').decode()
        except Exception as e: bien(False, f'{o}: no ha dejado nada ({e})'); continue
        bien(q(s) if callable(q) else re.search(q, s) is not None if q[:1] == '^' or '(?s)' in q or n == 'dice' else s == q, f'{o}' + ('' if (q(s) if callable(q) else s == q or re.search(q if n not in ('grep-re',) else re.escape(q), s)) else f'   -> {s[:300]!r}'))
def redir(o, n):   # cada orden de la linea deja su parte en el mismo archivo
    p = re.split(r'( ; | && | \|\| )', o); return ''.join(x if i % 2 or '>' in x and '"' not in x and "'" not in x else x + f' >> S/o-{n}' for i, x in enumerate(p))
def teclas():
    img = disco(out, 'teclas', A, 'zona=Europe/Madrid\n')
    t = vm(out, 'teclas', img, INI + TERM + ['shot:1-logo', 'type:limpiar\n', 'type:cd /sys/T\n', 'type:cat fru', 'key:tab', 'sleep:.4', 'type:> k1\n', 'type:cat con', 'key:tab', 'sleep:.4', 'type:> k2\n', 'type:c', 'key:tab', 'sleep:.5', 'shot:2-tab', 'key:ctrl-c', 'type:echo mal > k3', 'key:ctrl-c', 'type:espera 60\n', 'sleep:1', 'type:echo cola > k4\n', 'key:ctrl-c', 'sleep:1',
        'type:repite 1 fecha\n', 'sleep:2.5', 'shot:3-repite', 'key:ctrl-c', 'type:lss\n', 'sleep:.5', 'shot:4-parecida', 'key:ctrl-l', 'type:ls -l\n', 'type:df\n', 'type:cal\n', 'sleep:.6', 'shot:5-colores', 'type:limpiar\n', 'type:ayuda\n', 'sleep:.5', 'shot:6-ayuda', 'type:limpiar\n', 'type:zunzun hola, soy el zunzun\n', 'sleep:.4', 'type:cd /sys/T\n', 'type:seq 200 | mas\n', 'sleep:.5', 'key:spc', 'sleep:.3', 'shot:7-mas', 'key:q', 'type:echo fin > k5\n', 'sleep:.5', 'type:apagar\n', 'exit:30'], P + 1)
    def d(n):
        b = imgfs.get(img, 'T/' + n); return b.decode() if b is not None else None
    bien(d('k1') == FRUTAS, 'Tabulador: acaba el nombre'); bien(d('k2') == 'espacio\n', f'Tabulador: un nombre con espacio va entre comillas ({d("k2")!r})'); bien(d('k3') is None, 'Ctrl+C deja la orden a medias'); bien(d('k4') == 'cola\n', 'Ctrl+C para la que esta en marcha y lo tecleado mientras no se pierde'); bien(d('k5') == 'fin\n', 'el Terminal sigue bien al final')
if __name__ == '__main__':
    with concurrent.futures.ThreadPoolExecutor(2) as ej: [f.result() for f in [ej.submit(guion), ej.submit(teclas)]]
    fin('terminal')
