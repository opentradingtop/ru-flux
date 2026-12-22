#!/usr/bin/env python3
"""Hugging Face de mentira para probar el buscador y la descarga de modelos de LUMEN en QEMU. Uso: fake_hf.py PUERTO MODELO.gguf [CARPETA]
Tiene un modelo que funciona (el de tools/pruebas/modelo/mini.py), otro que llega roto, uno de una clase que no se sabe ejecutar, uno
que no lo es de verdad aunque lo diga su ficha, y uno enorme. Como el de verdad, manda la descarga a otra direccion larguisima; y la
primera vez corta a la mitad, para ver si LUMEN sigue donde se quedo. Lo que le piden queda en CARPETA/hf.txt."""
import hashlib, http.server, json, os, re, sys, urllib.parse
PUERTO, D = int(sys.argv[1]), open(sys.argv[2], 'rb').read(); LOG = os.path.join(sys.argv[3], 'hf.txt') if len(sys.argv) > 3 else os.devnull; open(LOG, 'w').close()
SHA = hashlib.sha256(D).hexdigest(); cortes = {'n': 0}; LARGO = 'firma=' + 'x' * 1500
OTRO = D.replace(b'general.architecture' + (8).to_bytes(4, 'little') + (5).to_bytes(8, 'little') + b'llama', b'general.architecture' + (8).to_bytes(4, 'little') + (5).to_bytes(8, 'little') + b'gemma', 1)
def f(n, tam, sha=SHA): return {'rfilename': n, 'size': tam, 'lfs': {'sha256': sha, 'size': tam}}
M = {'prueba/Mini-GGUF': ('llama', 62_000_000, 2048, 900, [f('README.md', 900), f('Mini-Q4_K_M.gguf', len(D)), f('Mini-Q2_K.gguf', 9000), f('Mini-F16.gguf', 5 * len(D))]),
     'prueba/Roto-GGUF': ('llama', 62_000_000, 2048, 800, [f('Roto-Q4_K_M.gguf', len(D), 'ab' * 32)]),
     'prueba/Enganoso-GGUF': ('llama', 62_000_000, 2048, 700, [f('Enganoso-Q4_K_M.gguf', len(OTRO), hashlib.sha256(OTRO).hexdigest())]),
     'prueba/Nuevo-GGUF': ('gemma5', 4_000_000_000, 8192, 99000, [f('Nuevo-Q4_K_M.gguf', 2_600_000_000)]),
     'prueba/Enorme-70B-GGUF': ('llama', 70_000_000_000, 131072, 5000, [f('Enorme-Q4_K_M.gguf', 42_500_000_000), f('Enorme-Q8_0-00001-of-00002.gguf', 40_000_000_000)])}
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def manda(self, n, b, **c):
        self.send_response(n); [self.send_header(k.replace('_', '-'), v) for k, v in c.items()]; self.send_header('Content-Length', str(len(b))); self.send_header('Connection', 'close'); self.end_headers(); self.wfile.write(b); self.close_connection = True
    def do_GET(self):
        u = urllib.parse.urlsplit(self.path); q = urllib.parse.parse_qs(u.query); p = urllib.parse.unquote(u.path); rg = self.headers.get('Range', '')
        with open(LOG, 'a') as l: l.write(f'{p} {u.query[:120]} {rg}\n')
        js = lambda o: self.manda(200, json.dumps(o).encode(), Content_Type='application/json')
        if p == '/api/models':
            b = q.get('search', [''])[0].lower(); return js([{'_id': 'x', 'id': k, 'downloads': v[3], 'gated': False, 'tags': ['gguf', 'license:apache-2.0'], 'gguf': {'total': v[1], 'architecture': v[0], 'context_length': v[2]}} for k, v in sorted(M.items(), key=lambda t: -t[1][3]) if b in k.lower()])
        if p.startswith('/api/models/') and p[12:] in M: v = M[p[12:]]; return js({'id': p[12:], 'siblings': v[4], 'gguf': {'total': v[1], 'architecture': v[0], 'context_length': v[2]}})
        if m := re.fullmatch(r'/(prueba/[\w-]+)/resolve/main/(.+)', p): return self.manda(302, b'', Location=f'http://{self.headers["Host"]}/cdn/{m[2]}?{LARGO}')
        if p.startswith('/cdn/') and u.query == LARGO:
            d = OTRO if 'Enganoso' in p else D; k = int(rg[6:].rstrip('-')) if rg else 0; t = d[k:]; self.send_response(206 if rg else 200); self.send_header('Content-Length', str(len(t))); self.send_header('Content-Type', 'application/octet-stream')
            if rg: self.send_header('Content-Range', f'bytes {k}-{len(d) - 1}/{len(d)}')
            self.end_headers(); self.close_connection = True
            if 'Mini' in p and not cortes['n']: cortes['n'] = 1; t = t[:len(t) // 2]
            try: self.wfile.write(t)
            except OSError: pass
            return
        self.manda(404, b'{"error":"no esta"}')
http.server.ThreadingHTTPServer(('127.0.0.1', PUERTO), H).serve_forever()
