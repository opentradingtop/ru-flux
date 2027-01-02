"""Para mini.py: las claves `tokenizer.*` de un GGUF, sin tocarlas, y cuantas fichas tiene. Solo mira el principio del archivo."""
def vocabulario(f):
    import struct
    n = lambda c, k: struct.unpack('<' + c, f.read(k))[0]; largo = {0: 1, 1: 1, 2: 2, 3: 2, 4: 4, 5: 4, 6: 4, 7: 1, 10: 8, 11: 8, 12: 8}
    def salta(t):
        if t == 8: f.seek(n('Q', 8), 1)
        elif t == 9:
            e, k = n('I', 4), n('Q', 8)
            if e == 8: [salta(8) for _ in range(k)]
            else: f.seek(largo[e] * k, 1)
            return k
        else: f.seek(largo[t], 1)
    f.seek(16); claves, voc, cuantas = n('Q', 8), [], 0
    for _ in range(claves):
        a = f.tell(); k = f.read(n('Q', 8)); x = salta(n('I', 4)); b = f.tell()
        if k == b'tokenizer.ggml.tokens': cuantas = x
        if k.startswith(b'tokenizer.'): f.seek(a); voc.append(f.read(b - a))
    return voc, cuantas
