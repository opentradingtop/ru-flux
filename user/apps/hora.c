/* Pone en hora el equipo por Internet y sale. No tiene ventana: lo abre el escritorio, si se ha pedido en Configuracion > Fecha y hora, y ella misma
   con "Poner en hora ahora". Lo que ha pasado queda en /rd/tmp/HORA.TXT: error, quien ha dado la hora, los segundos que iba mal y cuando */
#include "z.h"
int main(const char *a) { (void)a; char s[64] = "", b[160]; long iba = 0; int e = z_hora_red(s, 64, &iba);
    snprintf(b, 160, "%d|%s|%ld|%ld\n", e, s, iba, z_utc_seg()); z_writefile("/rd/tmp/HORA.TXT", b, strlen(b));
    if (e) snprintf(b, 160, "[prueba] hora de Internet: error %d", e); else { u32 t[6]; z_time(t); snprintf(b, 160, "[prueba] hora de Internet: %s, iba %ld s mal, ahora %u-%02u-%02u %02u:%02u:%02u, base %d", s, iba, t[5], t[4], t[3], t[2], t[1], t[0], z_reloj_base(0)); }
    z_log(b); return e != 0; }
