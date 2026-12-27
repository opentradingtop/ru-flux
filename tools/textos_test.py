#!/usr/bin/env python3
"""Todo texto que se ensena tiene su ingles y su aleman en tools/traducciones.tsv. Mira el codigo, sin arrancar nada:
- en C: lo que va dentro de _(), tr() o tr_(); lo que se da tal cual a las funciones que pintan (que lo traducen solas), y las tablas de textos
  que se usan con _(TABLA[i]) o que se pintan;
- en Rust: lo que va dentro de t(c"...").
Uso: textos_test.py"""
import glob, os, re, subprocess, sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
def des(s):   # las barras de C (y los octetos \\xNN, que son UTF-8)
    s = re.sub(r'(?:\\x[0-9a-fA-F]{2})+', lambda m: bytes.fromhex(m[0].replace('\\x', '')).decode('utf-8', 'replace'), s)
    return re.sub(r'\\(.)', lambda m: {'n': '\n', 't': '\t'}.get(m[1], m[1]), s)
TSV = {l.split('\t')[0].replace('\\n', '\n') for l in open('tools/traducciones.tsv', encoding='utf-8') if l.strip()}
# iguales en los tres idiomas (nombres propios, siglas, formatos): no hace falta traducirlos
IGUAL = set(open('tools/textos_iguales.txt', encoding='utf-8').read().split('\n')) if os.path.exists('tools/textos_iguales.txt') else set()
CAD = r'"((?:[^"\\]|\\.)*)"'
PINTA = 'g_text g_textb g_text2 g_textw g_textw2 ui_button ui_btn zw_new zw_title ui_msg ui_confirm ui_prompt ui_menu zp_dialog z_pick z_pick_dir z_pick_save btn boton v_fail pon aviso bw p_open serr nx_fatal'.split()
def limpia(s): return re.sub(r'/\*.*?\*/|//[^\n]*', lambda m: ' ' * len(m[0]) if '"' not in m[0][:2] else m[0], s, flags=re.S)
def sin_coment(s):
    o = []; i = 0
    for m in re.finditer(r'"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'|/\*.*?\*/|//[^\n]*', s, re.S):
        o.append(s[i:m.start()]); o.append(m[0] if m[0][0] in '"\'' else re.sub(r'[^\n]', ' ', m[0])); i = m.end()
    return ''.join(o) + s[i:]
def args(s, i):
    """los trozos de primer nivel de una llamada que abre en i"""
    n = 0; a = i + 1; r = []
    for m in re.compile(r'"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'|[()\[\]{},]').finditer(s, i):
        c = m[0]
        if c in '([{': n += 1
        elif c in ')]}':
            n -= 1
            if not n: r.append(s[a:m.start()]); return r
        elif c == ',' and n == 1: r.append(s[a:m.start()]); a = m.end()
    return r
def cadenas(t):   # las cadenas de un argumento que es una cadena, un "a" "b" o un c ? "a" : "b" (no las de llamadas de dentro)
    v = []; t = re.sub(CAD, lambda m: v.append(m[1]) or '"%d"' % (len(v) - 1), t); prev = None
    while prev != t: prev = t; t = re.sub(r'\b\w+\([^()]*\)', '0', t)
    t = re.sub(r'(?:==|!=)\s*"\d+"', '', t); return [des(''.join(v[int(k)] for k in re.findall(r'"(\d+)"', g[0]))) for g in re.finditer(r'"\d+"(?:\s*"\d+")*', t)]
def vale(x): return x in TSV or x in IGUAL or not re.search(r'[^\W\d_]{2,}', re.sub(r'%[-0-9.*]*l*[a-zA-Z]', '', x)) or re.fullmatch(r'[/.\w-]*[/.][\w./-]*', x)
mal = []; n = 0
fs = subprocess.run(['git', 'ls-files', '-co', '--exclude-standard', 'user/apps', 'user/lib', 'user/corola', 'rust'], capture_output=True, text=True).stdout.split('\n')
for f in fs:
    if not os.path.isfile(f) or 'prueba' in f or 'i18n_tab' in f: continue
    if f.endswith(('.c', '.h')):
        s = sin_coment(open(f, encoding='utf-8', errors='replace').read()); tabs = set()
        def mira(x, i):
            global n; n += 1
            if not vale(x): mal.append((f, s.count('\n', 0, i) + 1, x))
        for m in re.finditer(r'\b(_|tr|tr_|trl|' + '|'.join(PINTA) + r')\(', s):
            if re.search(r'(?:static|const|void|int|char|define)\s*\*?\s*$', s[max(0, m.start() - 12):m.start()]): continue
            for a in args(s, m.end() - 1):
                for x in cadenas(a): mira(x, m.start())
                for t in re.findall(r'\b([A-Za-z_]\w*)\[', a): tabs.add(t)
                if m[1] == 'ui_menu' and re.fullmatch(r'\s*\w+\s*', a): tabs.add(a.strip())
        for m in re.finditer(r'"ERR\|((?:[^"\\%]|\\.)+)"', s): mira(des(m[1]), m.start())   # lo que un equipo le contesta a otro (lo traduce el que lo recibe)
        for t in tabs:
            for m in re.finditer(r'\bchar\s*\*\s*(?:const\s+)?' + re.escape(t) + r'\s*(?:\[[^\]]*\])+\s*=\s*\{', s):
                e = args(s, m.end() - 1)
                if re.search(r'\[\s*(?:3|L_N)\s*\]\s*=', m[0]) and all(len(re.findall(CAD, x)) == 3 for x in e): continue   # ya en los tres idiomas
                for a in e:
                    for x in re.findall(CAD, a): mira(des(x), m.start())
        for m in re.finditer(r'\b(\w+)\[\w+\+\+\]\s*=\s*"((?:[^"\\]|\\.)*)"', s):
            if m[1] in tabs: mira(des(m[2]), m.start())
    elif f.endswith('.rs'):
        s = sin_coment(open(f, encoding='utf-8').read())
        for m in re.finditer(r'\b(?:t|trad_t|tr)\(\s*c"((?:[^"\\]|\\.)*)"', s):
            n += 1; x = des(m[1])
            if not vale(x): mal.append((f, s.count('\n', 0, m.start()) + 1, x))
# las carpetas que crean los programas dentro de Documentos se ensenan en el idioma: z_carpeta tiene que conocerlas (LUMEN va dentro de ZUNZUN; MODELOS la crea tambien el usuario, con ese nombre)
tabla = set(re.findall(r'\{"(\w+)", "', re.search(r'const char \*z_carpeta\(.*?return nom; \}', open('user/lib/office.c', encoding='utf-8').read(), re.S)[0])) | {'EXPORTADOS', 'Adjuntos', 'LUMEN', 'MODELOS'}
for f in sorted(glob.glob('user/apps/**/*.c', recursive=True)):
    for l, x in enumerate(open(f, encoding='utf-8'), 1):
        if 'mkdir(' in x or 'z_docdir(' in x: mal += [(f, l, 'carpeta ' + q) for q in re.findall(r'"(?:%s)?/([A-Z][A-Za-z]{2,})"', x) if q not in tabla]
for f, l, x in mal: print(f'FALLO: {f}:{l}: sin traducir: {x[:140]!r}')
print(f'{n} textos mirados, {len(mal)} sin traducir'); sys.exit(1 if mal else 0)
