#!/usr/bin/env python3
"""Compara el motor de LUMEN con llama.cpp: lo que puntúa cada ficha y cómo se parte el texto. Solo usa el procesador y 127.0.0.1.
  referencia.py LLAMA-SERVER CHARLA MODELO.gguf [PUERTO] [puntos|texto|todo] [LARGOS: 1,40,300]
Sin --no-repack copiaria los pesos, y uno grande llenaria la memoria. LLAMA-SERVER vale el que trae LM Studio (~/.lmstudio/extensions/backends/llama.cpp-*/llama-server). CHARLA: tools/pruebas/modelo/charla.rs."""
import json, math, os, random, subprocess, sys, tempfile, time, urllib.request
srv, charla, modelo = sys.argv[1:4]; puerto = int(sys.argv[4]) if len(sys.argv) > 4 else 8931; que = sys.argv[5] if len(sys.argv) > 5 else 'todo'
largos = [int(x) for x in (sys.argv[6] if len(sys.argv) > 6 else '1,7,40,300').split(',')]; U = f'http://127.0.0.1:{puerto}'
def pide(r, d=None, t=600): return json.load(urllib.request.urlopen(urllib.request.Request(U + r, json.dumps(d).encode() if d is not None else None, {'Content-Type': 'application/json'}), timeout=t))
log = tempfile.NamedTemporaryFile('w', suffix='.log', delete=False)
p = subprocess.Popen([srv, '-m', modelo, '--host', '127.0.0.1', '--port', str(puerto), '-ngl', '0', '--device', 'none', '-c', '2048', '-np', '1', '-t', '4', '--no-warmup', '--no-repack', '--offline', '-fa', 'off', '-ctk', 'f32', '-ctv', 'f32'], stdout=log, stderr=log)
mal = 0
try:
    for _ in range(600):
        if p.poll() is not None: sys.exit('llama-server no arranca: ' + open(log.name).read()[-1500:])
        try: pide('/health', t=2); break
        except OSError: time.sleep(0.3)
    if que in ('texto', 'todo'):
        r = random.Random(3); L = ["It's a test: DON'T panic! XMLHttpRequest's https://a.b/c?d=1&e=2//x", 'El ñandú de la ÁRBOLEDA cobró 12345,67 € el 1º de enero; ¿qué más?', '  tres   espacios\ty tabs\t\t fin ', 'fn main() { let x = a[i]->b; } // nota/', '日本語とEnglishの混在、中文ABC测试', 'e\u0301 a\u0300 ❤\ufe0f 👩\u200d💻🏳\ufe0f\u200d🌈 ½ Ⅳ ª º', "¿'hola'? 'tis l'eau rock'n'roll I'LL we've", 'ǅ ŉ ß ẞ İ ı Σίσυφος ПРИВЕТ мир', 'עברית العربية हिन्दी ไทย 한국어', '...///***\r', '0 00 000 0000 00000 1a2B3C']
        trozos = ['a', 'B', 'ñ', 'Á', ' ', '  ', "'", "'s", "'LL", '1', '23', '4567', '.', ',', '/', '-', '_', '日', 'の', '🙂', '\t', 'hola', 'HOLA', 'ReLU', 'é', '€', '"', '(', ')', 'º', 'x', '¿']
        L += [''.join(r.choice(trozos) for _ in range(r.randrange(1, 30))) for _ in range(1500)]
        f = tempfile.NamedTemporaryFile('w', suffix='.txt', delete=False, encoding='utf8', newline=''); f.write('\n'.join(L)); f.close()
        mias = subprocess.run([charla, modelo, 'lineas', f.name], capture_output=True, text=True, check=True).stdout.split('\n'); os.remove(f.name); m = 0
        for t, a in zip(L, mias):
            b = ','.join(map(str, pide('/tokenize', {'content': t, 'add_special': False, 'parse_special': False})['tokens']))
            if a != b:
                m += 1
                if m < 12: print(f'  distinto {t!r}\n    lumen {a}\n    llama {b}')
        print(f'{"ok" if not m else "FALLO"} texto: {len(L) - m} de {len(L)} renglones iguales'); mal += m
    if que in ('puntos', 'todo'):
        V = pide('/v1/models')['data'][0]['meta']['n_vocab']; r = random.Random(5); doc = [] if V < 300 else pide('/tokenize', {'content': open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../../docs/LUMEN.md'), encoding='utf8').read(), 'add_special': True})['tokens']   # con un vocabulario de verdad, un texto de verdad
        for n in largos:
            f = doc[:n] or [r.randrange(V) for _ in range(n)]; K = min(V, 200)
            x = pide('/completion', {'prompt': f, 'n_predict': 1, 'n_probs': K, 'temperature': 0, 'cache_prompt': False, 'samplers': ['temperature']})
            a = {t['id']: t['logprob'] for t in x['completion_probabilities'][0]['top_logprobs']}
            b = {int(l.split()[0]): float(l.split()[1]) for l in subprocess.run([charla, modelo, 'puntos', ','.join(map(str, f)), str(V)], capture_output=True, text=True, check=True).stdout.split('\n') if l}
            c = [i for i in a if i in b and a[i] > -30]; d = [abs(a[i] - b[i]) for i in c]; A = max(a, key=a.get); B = max(b, key=b.get)
            dif = sum(d) / len(d); rango = math.sqrt(sum((a[i] - sum(a[j] for j in c) / len(c)) ** 2 for i in c) / len(c)); bien = dif < 0.2 * rango   # lo que se va al redondear los pesos, que en los modelos al azar se nota mas
            print(f'{"ok" if bien else "FALLO"} {n} fichas: diferencia media {dif:.4f}, mayor {max(d):.4f} (reparto {rango:.3f}, {len(c)} fichas); la mejor {A} / {B}'); mal += not bien
finally:
    p.terminate(); p.wait()
sys.exit(bool(mal))
