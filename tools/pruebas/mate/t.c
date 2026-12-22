static int mal; static double peor;
static void ve(const char *q, double x, double a, double b) { double e = fabs(a - b) / (fabs(b) > 1e-300 ? fabs(b) > 1 || q[0] == '^' ? fabs(b) : 1 : 1); if (e > peor) peor = e; if (!(e < 1e-11)) { if (mal++ < 20) printf("FALLO %s(%.17g) = %.17g, tenia que dar %.17g\n", q, x, a, b); } }
int main(void) {
    for (double x = -700; x < 700; x += 0.37) ve("^exp", x, z_exp(x), exp(x));
    for (double x = -20; x < 20; x += 0.0173) { ve("^exp", x, z_exp(x), exp(x)); ve("sen", x, z_sin(x), sin(x)); ve("cos", x, z_cos(x), cos(x)); ve("atan", x, z_atan(x), atan(x)); ve("suelo", x, z_floor(x), floor(x)); }
    for (double x = 1e-9; x < 1e12; x *= 1.31) { ve("ln", x, z_ln(x), log(x)); ve("raiz", x, z_sqrt(x), sqrt(x)); for (double y = -4; y <= 4; y += 0.25) ve("^pot", x, z_pow(x, y), pow(x, y)); }
    for (double x = -1.5; x < 1.5; x += 0.013) ve("tan", x, z_tan(x), tan(x));
    ve("^pot", 2, z_pow(2, 0.5), 1.4142135623730951); ve("^pot", -2, z_pow(-2, 3), -8); ve("^pot", 0, z_pow(0, 0), 1);
    printf("mate: %s (el peor error, %.1e)\n", mal ? "FALLO" : "BIEN", peor); return mal != 0; }
