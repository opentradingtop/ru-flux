"""Alpine Linux y Mozilla de mentira, para probar Actualizar Firefox (tools/renueva_test.py): hace paquetes .apk e indices con la misma
forma que los de verdad, los firma con una clave propia y los sirve. Puede dar un indice firmado por otro, cortar una descarga a la
mitad o estropearla. Lo que le piden queda en `pedido`."""
import base64, hashlib, http.server, io, os, re, subprocess, tarfile, threading, zlib
def gz(d, nivel=1): c = zlib.compressobj(nivel, zlib.DEFLATED, 31); return c.compress(d) + c.flush()
def tar(v, fin=True):
    """v: (ruta, contenido, bytes) o (ruta, enlace, str) o (carpeta/, None). Como los de Alpine: notas PAX con la suma de cada archivo"""
    b = io.BytesIO(); t = tarfile.open(fileobj=b, mode='w', format=tarfile.PAX_FORMAT)
    for r, d in v:
        i = tarfile.TarInfo(r.rstrip('/')); i.mode = 0o755; i.mtime = 0
        if d is None: i.type = tarfile.DIRTYPE; t.addfile(i)
        elif isinstance(d, str): i.type = tarfile.SYMTYPE; i.linkname = d; t.addfile(i)
        else: i.size = len(d); i.pax_headers = {'APK-TOOLS.checksum.SHA1': hashlib.sha1(d).hexdigest()}; t.addfile(i, io.BytesIO(d))
    n = b.tell(); t.close(); return b.getvalue() if fin else b.getvalue()[:n]
class Clave:
    def __init__(s, carpeta, nombre):
        s.nombre = nombre; s.f = os.path.join(carpeta, nombre + '.pem')
        if not os.path.exists(s.f): subprocess.run(['openssl', 'genrsa', '-out', s.f, '4096'], check=True, capture_output=True)
        s.publica = subprocess.run(['openssl', 'rsa', '-in', s.f, '-pubout'], check=True, capture_output=True, text=True).stdout.split('-----')[2].strip()
    def firma(s, d): return gz(tar([('.SIGN.RSA.' + s.nombre, subprocess.run(['openssl', 'dgst', '-sha1', '-sign', s.f], input=d, check=True, capture_output=True).stdout)], fin=False))
class Alpine:
    def __init__(s, clave): s.clave = clave; s.fichas = {'community': [], 'main': []}; s.archivos = {}; s.pedido = []; s.corta = set(); s.rompe = set(); s.lento = set(); s.otra = None
    def pon(s, repo, nombre, version, v, necesita='', da=''):
        d = gz(tar(v)); f = gz(tar([('.PKGINFO', f'# prueba\npkgname = {nombre}\npkgver = {version}\narch = x86_64\ndatahash = {hashlib.sha256(d).hexdigest()}\n'.encode()), ('.post-install', b'#!/bin/sh\n')], fin=False)); b = s.clave.firma(f) + f + d
        s.archivos[f'/{repo}/x86_64/{nombre}-{version}.apk'] = b; s.ficha(repo, nombre, version, len(b), hashlib.sha1(f).digest(), necesita, da)
    def ficha(s, repo, nombre, version, tam=1000, suma=bytes(20), necesita='', da=''):
        s.fichas[repo].append(f'C:Q1{base64.b64encode(suma).decode()}\nP:{nombre}\nV:{version}\nA:x86_64\nS:{tam}\nI:9\nT:de prueba\nU:https://ejemplo.invalid/{nombre}\nL:MIT\n' + (f'D:{necesita}\n' if necesita else '') + (f'p:{da}\n' if da else ''))
    def idioma(s, version, xpi, aleman=None):
        k = 'linux-x86_64/xpi/'; v = {'es-ES': xpi, **({'de': aleman} if aleman else {})}; r = f'/moz/{version}esr/'
        for q, b in v.items(): s.archivos[r + k + q + '.xpi'] = b
        s.archivos[r + 'SHA256SUMS'] = (f'{"0" * 64}  {k}es-AR.xpi\n' + ''.join(f'{hashlib.sha256(b).hexdigest()}  {k}{q}.xpi\n' for q, b in v.items())).encode()
    def indices(s, clave=None):
        for r, v in s.fichas.items(): d = gz(tar([('DESCRIPTION', b'v3.x'), ('APKINDEX', '\n'.join(v).encode() + b'\n')]), 6); s.archivos[f'/{r}/x86_64/APKINDEX.tar.gz'] = (clave or s.clave).firma(d) + d
    def sitios(s, puerto): return f'prueba\nespejo=http://10.0.2.2:{puerto}\nmozilla=http://10.0.2.2:{puerto}/moz\nclave={s.clave.nombre}\n{s.clave.publica}\n'
    def sirve(s, puerto):
        class H(http.server.BaseHTTPRequestHandler):
            protocol_version = 'HTTP/1.1'
            def log_message(self, *a): pass
            def do_GET(self):
                rg = self.headers.get('Range', ''); s.pedido.append(self.path + (' ' + rg if rg else '')); d = s.archivos.get(self.path); self.close_connection = True; n = self.path.rsplit('/', 1)[-1]
                if s.otra and 'APKINDEX' in self.path: d = s.otra.pop(self.path, None) or d; s.otra = s.otra or None
                if d is None: self.send_response(404); self.send_header('Content-Length', '0'); self.end_headers(); return
                k = int(rg[6:].rstrip('-')) if rg else 0; t = d[k:]; self.send_response(206 if rg else 200); self.send_header('Content-Length', str(len(t))); self.send_header('Connection', 'close'); [self.send_header('Content-Range', f'bytes {k}-{len(d) - 1}/{len(d)}')] if rg else 0; self.end_headers()
                if n in s.rompe: s.rompe.discard(n); t = t[:-30] + bytes([t[-30] ^ 1]) + t[-29:]
                if n in s.corta: s.corta.discard(n); t = t[:len(t) // 2]
                try: self.wfile.write(t)
                except OSError: pass
        v = http.server.ThreadingHTTPServer(('127.0.0.1', puerto), H); threading.Thread(target=v.serve_forever, daemon=True).start(); return v
