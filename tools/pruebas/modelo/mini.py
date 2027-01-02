#!/usr/bin/env python3
"""Hace modelos GGUF diminutos para probar LUMEN sin descargar nada. Uso: mini.py SALIDA dice|azar [CAPAS [CLASE [VOCABULARIO.gguf]]]
  dice: contesta siempre lo mismo (primero piensa y despues saluda), porque cada ficha lleva a la siguiente
  azar: pesos al azar, siempre los mismos: lo que diga tiene que ser igual en el Mac y en Ru Flux
CLASE: llama si no se dice; con otra que no se sepa ejecutar se prueba el aviso. De expertos: gpt-oss, qwen3moe y mixtral.
VOCABULARIO: otro modelo (basta con el principio del archivo) del que se copian las fichas, para probarlas de verdad."""
import random, struct, sys
sal, modo = sys.argv[1:3]; capas = int(sys.argv[3]) if len(sys.argv) > 3 else 28; clase = sys.argv[4] if len(sys.argv) > 4 else 'llama'; r = random.Random(7)
NX, USA = (8, 3) if clase in ('gpt-oss', 'qwen3moe', 'mixtral') else (0, 0); GPT = clase == 'gpt-oss'; clase = 'llama' if clase == 'mixtral' else clase
N, FF, CAB, KV = 512, 1024, 8, 2
# las letras de GPT-2: cada byte, una letra que se ve
bs = list(range(33, 127)) + list(range(161, 173)) + list(range(174, 256)); cs = bs[:]; k = 0
for b in range(256):
    if b not in bs: bs.append(b); cs.append(256 + k); k += 1
L = {b: chr(c) for b, c in zip(bs, cs)}; codi = lambda t: ''.join(L[b] for b in t.encode())
fichas = [L[b] for b in range(256)]; clases = [1] * 256
for e in ('<|endoftext|>', '<|start|>', '<|end|>', '<|message|>', '<|channel|>', '<|return|>', '<|call|>') if GPT else ('<|endoftext|>', '<|im_start|>', '<|im_end|>', '<think>', '</think>'): fichas.append(e); clases.append(3 if e[1] == '|' else 4)
FIN = fichas.index('<|return|>' if GPT else '<|im_end|>')
frase = ['<think>', '\n\n\n', 'Me', ' saludan', ';', ' saludo', '.', '</think>', '\n\n', 'Hola', ',', ' soy', ' un', ' modelo', ' diminuto', ' y', ' funciono', ' sin', ' internet', ' en', ' este', ' equipo', '!']
if GPT: assert modo == 'azar', 'GPT-OSS repite marcas: aqui cada ficha solo puede llevar a una'
ids = []
for p in frase:
    q = p if p in ('<think>', '</think>') else codi(p)
    if q not in fichas: fichas.append(q); clases.append(1)
    ids.append(fichas.index(q))
V = len(fichas); sigue = {ord('\n'): ids[0]}
for a, b in zip(ids, ids[1:] + [FIN]): sigue[a] = b
f16 = lambda x: struct.pack('<e', x)
def matriz_f16(filas, ancho, f): return b''.join(f16(f(i, j)) for i in range(filas) for j in range(ancho))
def q4k(filas, ancho, nula=False):   # bloques de 256: paso, minimo, escalas y los numeros de 4 bits
    n = filas * ancho // 256; d = 0.0 if nula else 3e-4
    return b''.join(f16(d) + f16(7.5 * d) + r.randbytes(12) + r.randbytes(128) for _ in range(n))
def q8(filas, ancho): return b''.join(f16(6e-4) + r.randbytes(32) for _ in range(filas * ancho // 32))
def mx4(filas, ancho): return b''.join(bytes([r.randrange(118, 123)]) + r.randbytes(16) for _ in range(filas * ancho // 32))
def f32(v): return struct.pack(f'<{len(v)}f', *v)
def gauss(n, s): return f32([r.gauss(0, s) for _ in range(n)])
dice = modo == 'dice'; T = []
ajeno = None if len(sys.argv) < 6 else open(sys.argv[5], 'rb')
if ajeno:   # las claves del vocabulario, tal cual
    exec(open(__file__.replace('mini.py', 'claves.py')).read()); VOC, V = vocabulario(ajeno)
    T += [('token_embd.weight', (N, V), 8, q8(V, N)), ('output.weight', (N, V), 8, q8(V, N))]
else: T.append(('token_embd.weight', (N, V), 1, matriz_f16(V, N, (lambda i, j: float(i == j)) if dice else lambda i, j: r.gauss(0, 1))))
T.append(('output_norm.weight', (N,), 0, f32([1.0] * N)))
de = {b: a for a, b in sigue.items()}
if not ajeno: T.append(('output.weight', (N, V), 1, matriz_f16(V, N, (lambda i, j: 2.0 if de.get(i) == j else 0.0) if dice else lambda i, j: r.gauss(0, 0.05) if 33 <= i < 127 or i > 260 else 0.0)))   # al azar, solo letras que se ven y sin acabar nunca
for i in range(capas):
    p = f'blk.{i}.'; T.append((p + 'attn_norm.weight', (N,), 0, f32([1.0] * N))); T.append((p + ('post_attention_norm' if GPT else 'ffn_norm') + '.weight', (N,), 0, f32([1.0] * N))); kv = N * KV // CAB
    if GPT:
        for n, w, h in (('attn_q', N, N), ('attn_k', N, kv), ('attn_v', N, kv), ('attn_output', N, N)): T += [(p + n + '.weight', (w, h), 8, q8(h, w)), (p + n + '.bias', (h,), 0, gauss(h, 0.05))]
        T.append((p + 'attn_sinks.weight', (CAB,), 0, gauss(CAB, 2.0))); T.append((p + 'ffn_gate_inp.bias', (NX,), 0, gauss(NX, 0.3)))
        for n, w, h in (('gate', N, FF), ('up', N, FF), ('down', FF, N)): T += [(p + f'ffn_{n}_exps.weight', (w, h, NX), 39, mx4(h * NX, w)), (p + f'ffn_{n}_exps.bias', (h, NX), 0, gauss(h * NX, 0.05))]
    else:
        for n, w, h, z in (('attn_q', N, N, 0), ('attn_k', N, kv, 0), ('attn_v', N, kv, 0), ('attn_output', N, N, dice)): T.append((p + n + '.weight', (w, h), 12, q4k(h, w, z)))
        for n, w, h, z in (('ffn_gate', N, FF, 0), ('ffn_up', N, FF, 0), ('ffn_down', FF, N, dice)): T.append((p + n + ('_exps.weight' if NX else '.weight'), (w, h, NX) if NX else (w, h), 12, q4k(h * max(NX, 1), w, z)))
        if clase == 'qwen3moe': T += [(p + 'attn_q_norm.weight', (N // CAB,), 0, f32([1.1] * (N // CAB))), (p + 'attn_k_norm.weight', (N // CAB,), 0, f32([0.9] * (N // CAB)))]
    if NX: T.append((p + 'ffn_gate_inp.weight', (N, NX), 0, gauss(N * NX, 0.1)))
s = lambda t: struct.pack('<Q', len(t.encode())) + t.encode()
def clave(k, t, v): return s(k) + struct.pack('<I', t) + v
u32 = lambda n: struct.pack('<I', n); fl = lambda x: struct.pack('<f', x); A = clase + '.'
K = [clave('general.architecture', 8, s(clase)), clave('general.name', 8, s('Mini')), clave(A + 'block_count', 4, u32(capas)), clave(A + 'context_length', 4, u32(2048)), clave(A + 'embedding_length', 4, u32(N)), clave(A + 'feed_forward_length', 4, u32(FF)),
     clave(A + 'attention.head_count', 4, u32(CAB)), clave(A + 'attention.head_count_kv', 4, u32(KV)), clave(A + 'attention.layer_norm_rms_epsilon', 6, fl(1e-5)), clave(A + 'rope.freq_base', 6, fl(150000.0 if GPT else 10000.0)), clave('general.file_type', 4, u32(15)),
     clave('tokenizer.ggml.model', 8, s('gpt2')), clave('tokenizer.ggml.pre', 8, s('gpt-4o' if GPT else 'qwen2')), clave('tokenizer.ggml.tokens', 9, u32(8) + struct.pack('<Q', V) + b''.join(map(s, fichas))), clave('tokenizer.ggml.token_type', 9, u32(5) + struct.pack('<Q', V) + b''.join(map(u32, clases))),
     clave('tokenizer.ggml.merges', 9, u32(8) + struct.pack('<Q', 1) + s('x y')), clave('tokenizer.ggml.eos_token_id', 4, u32(FIN)), clave('tokenizer.ggml.add_bos_token', 7, b'\0'), clave('tokenizer.chat_template', 8, s('{% for m in messages %}<|start|>{{ m.role }}<|channel|>{% endfor %}' if GPT else '{% for m in messages %}<|im_start|>{{ m.role }}{% endfor %}'))]
if NX: K += [clave(A + 'expert_count', 4, u32(NX)), clave(A + 'expert_used_count', 4, u32(USA)), clave(A + 'expert_feed_forward_length', 4, u32(FF)), clave(A + 'attention.key_length', 4, u32(N // CAB)), clave(A + 'attention.value_length', 4, u32(N // CAB))]
if GPT: K += [clave(A + 'attention.sliding_window', 4, u32(16)), clave(A + 'rope.scaling.type', 8, s('yarn')), clave(A + 'rope.scaling.factor', 6, fl(32.0)), clave(A + 'rope.scaling.original_context_length', 4, u32(4096)), clave(A + 'rope.scaling.yarn_beta_fast', 6, fl(32.0)), clave(A + 'rope.scaling.yarn_beta_slow', 6, fl(1.0))]
if ajeno: K = [k for k in K if b'tokenizer.' not in k[:30]] + VOC
cab = b'GGUF' + u32(3) + struct.pack('<QQ', len(T), len(K)) + b''.join(K); sitio = 0; datos = []
for n, dims, t, b in T: cab += s(n) + u32(len(dims)) + b''.join(struct.pack('<Q', d) for d in dims) + u32(t) + struct.pack('<Q', sitio); b += bytes(-len(b) % 32); datos.append(b); sitio += len(b)
open(sal, 'wb').write(cab + bytes(-len(cab) % 32) + b''.join(datos))
