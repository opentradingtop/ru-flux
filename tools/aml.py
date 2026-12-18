#!/usr/bin/env python3
"""Lector sencillo de AML (el codigo de las tablas ACPI): saca metodos, regiones y campos, y escribe el cuerpo de los metodos
en un pseudo-ASL legible. No es completo: lo justo para leer el DSDT de un ThinkPad.
Uso: aml.py DIAGACPI.BIN   (el que guarda Ru Flux en la memoria): escribe al lado DIAGACPI.BIN.asl con todas las tablas.
Las llamadas a metodos de fuera de las tablas (como _OSI) pueden salir con los argumentos mal repartidos."""
import struct, sys

def tablas(b):
    i = 0
    while i + 36 <= len(b):
        n = struct.unpack('<I', b[i + 4:i + 8])[0]
        yield b[i:i + 4].decode('latin1'), b[i + 36:i + n], b[i + 16:i + 24].decode('latin1').strip('\0 ')
        i += n

class R:
    def __init__(s, d, metodos): s.d, s.p, s.m = d, 0, metodos
    def u8(s): v = s.d[s.p]; s.p += 1; return v
    def pkg(s):
        b = s.u8(); n = b >> 6
        if n == 0: return b & 63
        l = b & 15
        for i in range(n): l |= s.u8() << (4 + 8 * i)
        return l
    def nombre(s):
        o = ''
        while s.d[s.p] in (0x5C, 0x5E): o += chr(s.u8())
        c = s.d[s.p]
        if c == 0: s.p += 1; return o
        if c == 0x2E: s.p += 1; n = 2
        elif c == 0x2F: s.p += 1; n = s.u8()
        else: n = 1
        segs = []
        for _ in range(n): segs.append(s.d[s.p:s.p + 4].decode('latin1').rstrip('_') or '_'); s.p += 4
        return o + '.'.join(segs)

def es_nombre(c): return c in (0x5C, 0x5E, 0x2E, 0x2F) or 0x41 <= c <= 0x5A or c == 0x5F

OP1 = {0x70: ('Store', 2), 0x72: ('Add', 3), 0x74: ('Subtract', 3), 0x75: ('Increment', 1), 0x76: ('Decrement', 1), 0x77: ('Multiply', 3),
       0x78: ('Divide', 4), 0x79: ('ShiftLeft', 3), 0x7A: ('ShiftRight', 3), 0x7B: ('And', 3), 0x7C: ('NAnd', 3), 0x7D: ('Or', 3),
       0x7E: ('NOr', 3), 0x7F: ('XOr', 3), 0x80: ('Not', 2), 0x81: ('FindSetLeftBit', 2), 0x82: ('FindSetRightBit', 2), 0x83: ('DerefOf', 1),
       0x84: ('Concatenate', 3), 0x85: ('Mod', 3), 0x86: ('Notify', 2), 0x87: ('SizeOf', 1), 0x88: ('Index', 3), 0x89: ('Match', 6),
       0x8E: ('ObjectType', 1), 0x90: ('LAnd', 2), 0x91: ('LOr', 2), 0x92: ('LNot', 1), 0x93: ('LEqual', 2), 0x94: ('LGreater', 2),
       0x95: ('LLess', 2), 0x96: ('ToBuffer', 2), 0x97: ('ToDecimalString', 2), 0x98: ('ToHexString', 2), 0x99: ('ToInteger', 2),
       0x9C: ('ToString', 3), 0x9D: ('CopyObject', 2), 0x9E: ('Mid', 4), 0x71: ('RefOf', 1), 0x8A: ('CreateDWordField', 3),
       0x8B: ('CreateWordField', 3), 0x8C: ('CreateByteField', 3), 0x8D: ('CreateBitField', 3), 0x8F: ('CreateQWordField', 3),
       0x73: ('Concatenate', 3), 0xA3: ('Noop', 0), 0xA5: ('Break', 0), 0xCC: ('BreakPoint', 0), 0x9F: ('Continue', 0)}
OP2 = {0x12: ('CondRefOf', 2), 0x13: ('CreateField', 4), 0x20: ('Load', 2), 0x21: ('Stall', 1), 0x22: ('Sleep', 1), 0x23: ('Acquire', 2),
       0x24: ('Signal', 1), 0x25: ('Wait', 2), 0x26: ('Reset', 1), 0x27: ('Release', 1), 0x28: ('FromBCD', 2), 0x29: ('ToBCD', 2),
       0x30: ('Revision', 0), 0x31: ('Debug', 0), 0x32: ('Fatal', 3), 0x33: ('Timer', 0), 0x1F: ('LoadTable', 6)}

class Aml:
    def __init__(s, d, metodos, sal, alcance=''):
        s.r, s.sal, s.al = R(d, metodos), sal, alcance
    def arg(s):
        r = s.r; c = r.d[r.p]
        if c == 0x00: r.p += 1; return 'Zero'
        if c == 0x01: r.p += 1; return 'One'
        if c == 0xFF: r.p += 1; return 'Ones'
        if c == 0x0A: r.p += 1; return hex(r.u8())
        if c == 0x0B: r.p += 3; return hex(struct.unpack('<H', r.d[r.p - 2:r.p])[0])
        if c == 0x0C: r.p += 5; return hex(struct.unpack('<I', r.d[r.p - 4:r.p])[0])
        if c == 0x0E: r.p += 9; return hex(struct.unpack('<Q', r.d[r.p - 8:r.p])[0])
        if c == 0x0D:
            e = r.d.index(0, r.p + 1); v = r.d[r.p + 1:e].decode('latin1'); r.p = e + 1; return repr(v)
        if 0x60 <= c <= 0x67: r.p += 1; return 'Local%d' % (c - 0x60)
        if 0x68 <= c <= 0x6E: r.p += 1; return 'Arg%d' % (c - 0x68)
        if c == 0x11:  # Buffer
            r.p += 1; st = r.p; l = r.pkg(); fin = st + l; n = s.arg(); dat = r.d[r.p:fin]; r.p = fin
            return 'Buffer(%s){%s}' % (n, dat[:16].hex())
        if c in (0x12, 0x13):  # Package
            r.p += 1; st = r.p; l = r.pkg(); fin = st + l
            if c == 0x12: r.u8()
            else: s.arg()
            el = []
            while r.p < fin: el.append(s.arg())
            r.p = fin; return 'Package(){' + ', '.join(el) + '}'
        if c == 0x5B and r.d[r.p + 1] in OP2:
            r.p += 2; nm, k = OP2[r.d[r.p - 1]]; a = [s.arg() for _ in range(k)]
            if nm in ('Acquire',): pass
            return '%s(%s)' % (nm, ', '.join(a))
        if c == 0x5B and r.d[r.p + 1] == 0x31: r.p += 2; return 'Debug'
        if c in OP1:
            r.p += 1; nm, k = OP1[c]
            if nm == 'Match':
                a = [s.arg(), str(r.u8()), s.arg(), str(r.u8()), s.arg(), s.arg()]
            else:
                a = [s.arg() for _ in range(k)]
            return '%s(%s)' % (nm, ', '.join(a))
        if es_nombre(c):
            n = r.nombre(); hoja = n.split('.')[-1].lstrip('\\^')
            k = s.r.m.get(hoja, 0) if not n.startswith('\\_') or hoja in s.r.m else 0
            if k: return '%s(%s)' % (n, ', '.join(s.arg() for _ in range(k)))
            return n
        raise ValueError('codigo %02x en %x' % (c, r.p))
    def bloque(s, fin, sangria):
        r = s.r
        while r.p < fin:
            ini = r.p
            try:
                s.orden(fin, sangria)
            except (ValueError, IndexError) as e:
                s.sal.append(sangria + '?? %s' % e); r.p = fin; return
            if r.p == ini: r.p += 1
    def orden(s, fin, sg):
        r = s.r; c = r.d[r.p]; o = s.sal.append
        if c == 0xA0 or c == 0xA2:  # If / While
            r.p += 1; st = r.p; l = r.pkg(); f = st + l; cond = s.arg()
            o(sg + ('If' if c == 0xA0 else 'While') + ' (%s) {' % cond); s.bloque(f, sg + '  '); o(sg + '}')
        elif c == 0xA1:
            r.p += 1; st = r.p; l = r.pkg(); f = st + l; o(sg + 'Else {'); s.bloque(f, sg + '  '); o(sg + '}')
        elif c == 0xA4:
            r.p += 1; o(sg + 'Return (%s)' % s.arg())
        elif c == 0x08:
            r.p += 1; n = r.nombre(); o(sg + 'Name (%s, %s)' % (n, s.arg()))
        elif c == 0x14:
            r.p += 1; st = r.p; l = r.pkg(); f = st + l; n = r.nombre(); fl = r.u8()
            o(sg + 'Method (%s, %d) {' % (n, fl & 7)); s.bloque(f, sg + '  '); o(sg + '}')
        elif c == 0x10 or (c == 0x5B and r.d[r.p + 1] in (0x82, 0x83, 0x84, 0x85)):
            ext = c == 0x5B; r.p += 2 if ext else 1; st = r.p; l = r.pkg(); f = st + l; n = r.nombre()
            if ext and r.d[r.p - 0] is not None and r.d[st - 1] == 0x83: r.p += 6
            if ext and r.d[st - 1] == 0x84: r.p += 3
            o(sg + {0x10: 'Scope', 0x82: 'Device', 0x83: 'Processor', 0x84: 'PowerResource', 0x85: 'ThermalZone'}[r.d[st - 1] if ext else 0x10] + ' (%s) {' % n)
            s.bloque(f, sg + '  '); o(sg + '}')
        elif c == 0x5B and r.d[r.p + 1] == 0x80:
            r.p += 2; n = r.nombre(); sp = r.u8(); a = s.arg(); l = s.arg()
            o(sg + 'OperationRegion (%s, %s, %s, %s)' % (n, {0: 'SystemMemory', 1: 'SystemIO', 2: 'PCI_Config', 3: 'EmbeddedControl', 4: 'SMBus', 7: 'IPMI', 0xA: 'PCC'}.get(sp, sp), a, l))
        elif c == 0x5B and r.d[r.p + 1] in (0x81, 0x86, 0x87):
            k = r.d[r.p + 1]; r.p += 2; st = r.p; l = r.pkg(); f = st + l; n = r.nombre()
            if k == 0x86: n += ', ' + r.nombre()
            if k == 0x87: n += ', ' + r.nombre() + ', ' + s.arg()
            r.u8(); bit = 0; campos = []
            while r.p < f:
                x = r.d[r.p]
                if x == 0: r.p += 1; bit += r.pkg()
                elif x == 1: r.p += 3
                elif x == 3: r.p += 4
                elif x == 2: break
                else:
                    nm = r.d[r.p:r.p + 4].decode('latin1'); r.p += 4; w = r.pkg(); campos.append('%s@%x.%d/%d' % (nm, bit // 8, bit % 8, w)); bit += w
            r.p = f; o(sg + '%s (%s) {%s}' % ({0x81: 'Field', 0x86: 'IndexField', 0x87: 'BankField'}[k], n, ' '.join(campos)))
        elif c == 0x5B and r.d[r.p + 1] == 0x01:
            r.p += 2; n = r.nombre(); r.u8(); o(sg + 'Mutex (%s)' % n)
        elif c == 0x5B and r.d[r.p + 1] == 0x02:
            r.p += 2; o(sg + 'Event (%s)' % r.nombre())
        elif c == 0x15:
            r.p += 1; n = r.nombre(); r.u8(); r.u8(); o(sg + 'External (%s)' % n)
        elif c == 0x06:
            r.p += 1; a = r.nombre(); b = r.nombre(); o(sg + 'Alias (%s, %s)' % (a, b))
        else:
            o(sg + s.arg())

def metodos(datos):
    """Primera pasada: los metodos y cuantos argumentos llevan (para poder leer las llamadas)."""
    m = {}
    for d in datos:
        for i in range(len(d) - 8):
            if d[i] != 0x14: continue
            try:
                r = R(d, {}); r.p = i + 1; st = r.p; l = r.pkg()
                if st + l > len(d) or l < 5: continue
                if not es_nombre(d[r.p]): continue
                n = r.nombre(); fl = r.u8()
                if all(ch.isalnum() or ch in '_.\\^' for ch in n) and n: m.setdefault(n.split('.')[-1].lstrip('\\^'), fl & 7)
            except Exception: pass
    return m

if __name__ == '__main__':
    b = open(sys.argv[1], 'rb').read()
    ts = [t for t in tablas(b) if t[0] in ('DSDT', 'SSDT')]
    M = metodos([t[1] for t in ts])
    todo = []
    for sig, d, tid in ts:
        sal = ['// ===== %s %s' % (sig, tid)]; a = Aml(d, M, sal); a.bloque(len(d), ''); todo += sal
    open(sys.argv[1] + '.asl', 'w').write('\n'.join(todo) + '\n')
    print('metodos:', len(M), ' lineas:', len(todo), ' ->', sys.argv[1] + '.asl')
