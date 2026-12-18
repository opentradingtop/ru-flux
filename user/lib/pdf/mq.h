/* Decodificador aritmetico MQ, comun a JBIG2 y JPEG 2000 */
#pragma once
typedef struct { const u8 *p, *e; u32 c, a; int ct; } mq_t;   /* decodificador aritmetico (tambien lo usa JPEG 2000) */
static const struct { u16 q; u8 m, l, s; } QE[47] = {{0x5601,1,1,1},{0x3401,2,6,0},{0x1801,3,9,0},{0x0AC1,4,12,0},{0x0521,5,29,0},{0x0221,38,33,0},{0x5601,7,6,1},{0x5401,8,14,0},{0x4801,9,14,0},{0x3801,10,14,0},{0x3001,11,17,0},{0x2401,12,18,0},{0x1C01,13,20,0},{0x1601,29,21,0},{0x5601,15,14,1},{0x5401,16,14,0},{0x5101,17,15,0},{0x4801,18,16,0},{0x3801,19,17,0},{0x3401,20,18,0},{0x3001,21,19,0},{0x2801,22,19,0},{0x2401,23,20,0},{0x2201,24,21,0},{0x1C01,25,22,0},{0x1801,26,23,0},{0x1601,27,24,0},{0x1401,28,25,0},{0x1201,29,26,0},{0x1101,30,27,0},{0x0AC1,31,28,0},{0x09C1,32,29,0},{0x08A1,33,30,0},{0x0521,34,31,0},{0x0441,35,32,0},{0x02A1,36,33,0},{0x0221,37,34,0},{0x0141,38,35,0},{0x0111,39,36,0},{0x0085,40,37,0},{0x0049,41,38,0},{0x0025,42,39,0},{0x0015,43,40,0},{0x0009,44,41,0},{0x0005,45,42,0},{0x0001,45,43,0},{0x5601,46,46,0}};
static void mq_in(mq_t *m) { int b = m->p < m->e ? *m->p : 0xFF; if (b == 0xFF) { int b1 = m->p + 1 < m->e ? m->p[1] : 0xFF; if (b1 > 0x8F) { m->c += 0xFF00; m->ct = 8; } else { m->p++; m->c += (u32)b1 << 9; m->ct = 7; } } else { m->p++; m->c += (u32)(m->p < m->e ? *m->p : 0xFF) << 8; m->ct = 8; } }
static void mq_init(mq_t *m, const u8 *p, const u8 *e) { static const u8 Z[1]; if (!p || p >= e) p = e = Z; m->p = p; m->e = e; m->c = (u32)(p < e ? *p : 0xFF) << 16; mq_in(m); m->c <<= 7; m->ct -= 7; m->a = 0x8000; }
static int mq_bit(mq_t *m, u8 *cx) {   /* cx: estado << 1 | valor mas probable */
    int i = *cx >> 1, v = *cx & 1; u32 q = QE[i].q; m->a -= q;
    if ((m->c >> 16) < q) { if (m->a < q) { *cx = QE[i].m << 1 | v; } else { int s = v ^ QE[i].s; *cx = QE[i].l << 1 | s; v ^= 1; } m->a = q; } else { m->c -= q << 16; if (m->a & 0x8000) return v; if (m->a < q) { int s = v ^ QE[i].s; *cx = QE[i].l << 1 | s; v ^= 1; } else *cx = QE[i].m << 1 | v; }
    do { if (!m->ct) mq_in(m); m->a <<= 1; m->c <<= 1; m->ct--; } while (!(m->a & 0x8000)); return v;
}
