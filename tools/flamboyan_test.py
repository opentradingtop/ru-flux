#!/usr/bin/env python3
"""Flamboyan, el navegador de Ru Flux, en QEMU contra un servidor de mentira que sale de aqui mismo (sin Internet ni nombres: todo por numero).
Tres maquinas a la vez como mucho. Lo que mira: que carga, envia formularios y guarda cookies como es debido; que para a los rastreadores y no deja a
una web publica tocar la red de casa ni las paginas del navegador; modulos, popovers y pilas hondas del motor; descargas, marcadores e historial en
el disco; que lo privado no deja rastro, y que cambiar de pagina con prisas no tira ninguna.   tools/flamboyan_test.py CARPETA [parte...]"""
import http.server, json, os, re, socketserver, sys, threading, time, urllib.parse
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import banco as B, imgfs
from banco import bien, disco, INI, TERM
TURNO = threading.BoundedSemaphore(3)
def vm(*a, **k):
    with TURNO: return B.vm(*a, **k)
PU = 8941; AQUI = f'10.0.2.2:{PU}'; OTRO = '10.0.2.100'; FUERA = f'203.0.113.2:{PU}'; PED = []
def P(t, c, cab=''): return f'<!doctype html><html lang=es><meta charset=utf-8><title>{t}</title>{cab}<h1>{t}</h1>{c}'
JS = 'text/javascript'
MOD = {   # lo que exporta un modulo es la variable, no una copia, y dos que se importan uno al otro se ven
    'v1.js': 'import {par} from "./v2.js"; export let n=1; export function sube(){n++} export function impar(x){return x?par(x-1):false} let z=5; export {z as "raro",z as zeta}; export const {p,q:[r=9]}={p:3,q:[]}; export default class{}; setTimeout(()=>{z=6},1)',
    'v2.js': 'import {impar} from "./v1.js"; export function par(x){return x?impar(x-1):true}; export * from "./v3.js"',
    'v3.js': 'export let t="tres"; export default 7; export {n as nn} from "./v1.js"',
    'espera.js': 'export const a=await new Promise(r=>setTimeout(()=>r("esperado"),200));export const u=import.meta.url',
    'roto.js': 'throw new RangeError("a posta")',
    'vivo.js': 'import C,{n,sube,impar,zeta,p,r} from "./v1.js"; import * as N from "./v2.js"; import {nn} from "./v2.js"; import {a,u} from "./espera.js"; sube(); sube(); let e=""; try{n=5}catch(x){e=x.name}\n'
               'console.log("vivo",n,nn,impar(7),p,r,C.name,e,Object.keys(N).sort().join(),a,u.slice(-14)); setTimeout(()=>console.log("vivo luego",zeta),50); import("./roto.js").then(()=>console.log("MAL"),x=>console.log("roto",x.name))'}
MOTOR = '''<script type=module src="/mod/vivo.js"></script><script>
const pr=(n,f)=>{let v;try{v=f()}catch(e){v="LANZA "+e.name+": "+e.message}console.log("m",n,v)};
pr("url",()=>{const x=new URL("http://a.b/c?x=1#h");x.href="http://c.d/?y=2";const r=[x.searchParams.get("y"),x.searchParams.get("x")];x.searchParams.set("z","3");r.push(x.href);Object.defineProperty(x,"searchParams",{value:5});r.push(x.searchParams);return r.join()});
pr("doc",()=>{const d=new DOMParser().parseFromString("<!doctype html>\\n<html lang=en>\\n<head><title>hola</title></head>\\n<body><i>x</i></body></html>","text/html");const h=document.adoptNode(d.head);return [h.localName,d.body.innerHTML,d.head].join()});
pr("svg",()=>[document.createElementNS("http://www.w3.org/2000/svg","a") instanceof SVGAElement,document.createElementNS("http://www.w3.org/2000/svg","rect") instanceof SVGGeometryElement].join());
pr("popover",()=>{const x=document.createElement("div");x.popover="auto";document.body.append(x);const v=()=>getComputedStyle(x).display+x.matches(":popover-open"),r=[v()];x.showPopover();r.push(v());x.hidePopover();r.push(v());return r.join()});
(async()=>{await 0;const h=n=>n?1+h(n-1):0;let a=h(3000),b;try{const z=()=>z()+1;z()}catch(e){b=e.name}const g=async n=>n?1+await g(n-1):0;console.log("m hondo",a,b,await g(200))})();
</script>'''
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s, *a): pass
    def da(s, t, tipo='text/html; charset=utf-8', st=200, cab=()):
        b = t if isinstance(t, bytes) else t.encode(); s.send_response(st); s.send_header('Content-Type', tipo); s.send_header('Content-Length', str(len(b)))
        for k, v in cab: s.send_header(k, v)
        s.end_headers(); s.wfile.write(b)
    def do_POST(s): s.do_GET()
    def do_GET(s):
        u = urllib.parse.urlsplit(s.path); p = u.path; n = int(s.headers.get('Content-Length') or 0); b = s.rfile.read(n).decode('utf-8', 'replace') if n else ''; c = s.headers.get('Cookie') or ''; h = s.headers.get('Host', '')
        PED.append((s.command, h, s.path, c, b))
        try:
            if p == '/': return s.da(P('Portada', '<p><a href="/dos">Dos</a><script>console.log("portada",navigator.language,navigator.onLine)</script>'))
            if p == '/dos': return s.da(P('Dos', '<script>console.log("dos",document.referrer,history.length)</script>'))
            if p == '/form': return s.da(P('Formulario', f'<p id=r>{s.command} {b}</p><script>console.log("recibido",r.textContent)</script>' if n else '<form id=f method=post><input name=a value="ñ y &"><input name=b value=2></form><script>f.requestSubmit()</script>'))
            if p == '/cookies': return s.da(P('Cookies', '<script>document.cookie="j=7";console.log("cookies",document.cookie)</script>'), cab=[('Set-Cookie', x) for x in ('a=1; SameSite=Strict', 'b=2; Secure', 'c=3; HttpOnly', 'd=4; Domain=otro.test', 'e=5; Max-Age=0', '__Host-f=6')])
            if p == '/dentro': return s.da(P('Dentro', '<iframe id=x src="http://%s/tercero" width=300 height=90></iframe><img src="http://www.google-analytics.com/p.gif"><script>onmessage=e=>console.log("dentro",e.origin,e.data)</script>' % OTRO))
            if p == '/tercero': return s.da(P('Tercero', '<script>document.cookie="t=9";let v="";try{v=parent.document.title}catch(e){v=e.name}parent.postMessage([document.cookie||"nada",v].join(),"*")</script>'), cab=[('Set-Cookie', 'k=8')])
            if p == '/fichero.bin': return s.da(bytes(range(256)) * 1200, 'application/octet-stream', cab=[('Content-Disposition', 'attachment; filename="cosas buenas.bin"')])
            if p == '/noticia': return s.da(P('Una noticia', '<nav><a href=/>nada</a></nav><article>' + ''.join(f'<p>Párrafo {i} de la noticia, con texto de sobra para que se vea que es el cuerpo del artículo, con sus comas y sus puntos. Y otra frase más.' for i in range(8)) + '</article>'))
            if p == '/secreta': return s.da(P('Secreta', '<script>localStorage.s="secreto";document.cookie="s=secreto"</script>'), cab=[('Set-Cookie', 'q=secreto; Max-Age=9999')])
            if p == '/casa': return s.da(P('Casa', '''<script>const pide=async(n,u)=>{try{await fetch(u,{mode:"no-cors"});console.log("MAL",n)}catch(e){console.log("para",n)}};(async()=>{await pide("router","http://192.168.1.1/x");await pide("local","http://127.0.0.1/x");await pide("otra","http://10.0.0.7/x");await pide("propia","flamboyan:historial");await pide("archivo","file:///sys/ZUNZUN/AJUSTES.TXT");
try{location.href="flamboyan:olvida-todo"}catch(e){}setTimeout(()=>location.href="http://192.168.1.1/apaga",900)})()</script>'''))
            if p == '/motor': return s.da(P('Motor', MOTOR))
            if p.startswith('/mod/') and p[5:] in MOD: return s.da(MOD[p[5:]], JS)
            s.da(P('No', ''), st=404)
        except (BrokenPipeError, ConnectionResetError): pass
class S(socketserver.ThreadingMixIn, http.server.HTTPServer): daemon_threads = True; allow_reuse_address = True
VE = lambda u, *e: ['key:ctrl-l', 'sleep:0.4', f'type:{u}\n', *e]
def abre(u): return INI + TERM + [f'type:flamboyan {u}\n']
def dice(t): return re.findall(r'\[corola\] \[corola\] (.*)', t)
def paginas():
    img = disco(out, 'pag', {}); q = f'-nic none -netdev user,id=n,guestfwd=tcp:{OTRO}:80-cmd:"nc 127.0.0.1 {PU}" -device e1000,netdev=n'.replace('"', "'")
    t = vm(out, 'pag', img, abre(AQUI) + ['wait:portada', 'waitcount:cargada|1', 'sleep:0.5', 'shot:portada', 'key:tab'] + VE(AQUI + '/form', 'wait:recibido') + VE(AQUI + '/cookies', 'wait:cookies ') + VE(AQUI + '/dos', 'wait:] dos ') + VE(AQUI + '/dentro', 'wait:] dentro ', 'wait:rastreador parado', 'sleep:0.5') + ['key:alt-left', 'waitcount:] dos |2', 'sleep:0.5'] + VE(AQUI + '/motor', 'wait:m hondo', 'wait:vivo luego', 'wait:roto', 'sleep:0.5'), 4711, timeout='70', qemu=q); d = dice(t)
    bien(any(x.startswith('portada es') and x.endswith('true') for x in d), 'abre una pagina y corre su JavaScript')
    bien('recibido POST a=%C3%B1+y+%26&b=2' in d, 'envia un formulario'); bien(any(re.fullmatch(r'cookies a=1; j=7', x) for x in d), f'guarda solo las cookies que valen, y esconde la HttpOnly: {[x for x in d if x.startswith("cookies")]}')
    v = [p[3] for p in PED if p[1] == AQUI and p[2] == '/dos']; bien(set(v) - {''} == {'a=1; c=3; j=7'}, f'y las manda: {v}')   # las vacias, de las otras maquinas
    bien(f'dentro http://{OTRO} nada,SecurityError' in d, f'lo de otro sitio va en su propio proceso, sin cookies y sin ver la de fuera: {[x for x in d if x.startswith("dentro")]}'); bien('rastreador parado www.google-analytics.com' in t, 'para a un rastreador')
    for x in ('vivo 3 3 true 3 9 default TypeError nn,par,t esperado /mod/espera.js', 'vivo luego 6', 'roto RangeError', 'm url 2,,http://c.d/?y=2&z=3,5', 'm doc head,<i>x</i>,', 'm svg true,true', 'm popover nonefalse,blocktrue,nonefalse', 'm hondo 3000 RangeError 200'): bien(x in d, 'motor: ' + x)
    bien(not [x for x in d if 'MAL' in x], 'nada de lo que no debe')
def cosas():
    img = disco(out, 'cos', {}); t = vm(out, 'cos', img, abre(AQUI + '/dos') + ['waitcount:cargada|1', 'sleep:0.5', 'key:ctrl-d', 'sleep:0.6', 'key:esc'] + VE(AQUI + '/fichero.bin', 'wait:descargado', 'sleep:0.6') + VE(AQUI + '/noticia', 'waitcount:cargada|2', 'sleep:0.6') + ['key:f9', 'sleep:2.5', 'shot:lectura', 'key:ctrl-shift-p', 'sleep:2'] + [f'type:{AQUI}/secreta\n', 'sleep:6', 'shot:privada', 'key:ctrl-w', 'sleep:1', 'key:ctrl-h', 'sleep:2', 'shot:historial', 'key:alt-f4', 'wait:flamboyan: cerrado', 'sleep:1'], 4712, timeout='75')
    g = lambda f: imgfs.get(img, f) or b''; bien(g('DOCS/Descargas/cosas buenas.bin') == bytes(range(256)) * 1200, 'la descarga llega entera a Descargas')
    N = {}   # todo lo que ha quedado en su carpeta
    def baja(c):
        for n in imgfs.ls(img, c) or []:
            f = f'{c}/{n}'.replace('//', '/'); b = imgfs.get(img, f.rstrip('/'))
            if b is None: baja(f.rstrip('/'))
            else: N[f] = b
    baja('ZUNZUN/NAVEGA'); todo = b'\n'.join(N.values()); bien(b'/noticia' in todo and b'/dos' in todo, f'apunta el historial y los marcadores: {sorted(N)}')
    bien(b'secret' not in todo and 'secreta' not in t, 'lo privado no queda ni en el disco ni en el registro'); bien(any(p[2] == '/secreta' for p in PED), 'aunque se abrio'); bien('abre GET about:lectura' in t, 'vista de lectura')
def casa():
    img = disco(out, 'cas', {}); t = vm(out, 'cas', img, abre(FUERA + '/casa') + ['wait:para archivo', 'wait:error -1 http://192.168.1.1/apaga casa', 'sleep:1', 'shot:casa'], 4713, timeout='60', qemu='-nic none -netdev user,id=n,net=203.0.113.0/24 -device e1000,netdev=n'); d = dice(t)
    bien([x for x in d if x.startswith('para')] == ['para router', 'para local', 'para otra', 'para propia', 'para archivo'] and not [x for x in d if 'MAL' in x], f'una web de Internet no llega a la red de casa, ni a las paginas del navegador ni a los archivos: {d}')
def prisas():
    """cambiar de pagina antes de que llegue la anterior: los avisos de la vieja no son de la nueva, que estrena su numero de ventana"""
    img = disco(out, 'pri', {}); t = vm(out, 'pri', img, abre(AQUI + '/dos') + ['waitcount:cargada|1', 'sleep:0.5'] + [x for i in range(45) for x in ('key:alt-home', f'sleep:{0.08 + i % 15 * 0.05:.2f}')] + ['key:ctrl-l', 'type:flamboyan:marcadores\\n', 'wait:cargada flamboyan:marcadores', 'sleep:1', 'shot:prisas'], 4714, timeout='60')
    bien('se ha parado' not in t, 'con prisas no se para ninguna pagina'); bien(re.findall(r'cargada (flamboyan:\S+)', t)[-1:] == ['flamboyan:marcadores'], 'y queda la ultima que se pidio')
if __name__ == '__main__':
    out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); W = S(('127.0.0.1', PU), H); threading.Thread(target=W.serve_forever, daemon=True).start()
    T = {f.__name__: f for f in (paginas, cosas, casa, prisas)}; h = [threading.Thread(target=T[n]) for n in sys.argv[2:] or T]; [x.start() for x in h]; [x.join() for x in h]; B.fin('flamboyan')
