from comun import *

# Promedia las tiradas de cada familia por separado: todas las 'tradicionales' juntas
# (tradicionales, tradicionales_2, ...) y los 'laberintos' aparte. Cada tirada aporta UN dato
# (la tirada es la unidad de réplica, no el escenario).
#   python promedios.py            todas las familias
#   python promedios.py laberintos solo esa familia (o grupos concretos)
T95 = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262}


def estadisticas(valores):
    """Media, desviación estándar e intervalo de confianza del 95 % (t de Student)."""
    s = pd.Series(valores, dtype=float)
    n = len(s)
    if n < 2:
        return float(s.mean()), None, None
    sd = float(s.std(ddof=1))
    return float(s.mean()), sd, T95.get(n - 1, 1.96) * sd / n ** 0.5


def pct(valores):
    """Texto '+8.1% ±3.2' (o sin ± si hay una sola tirada); '~' si el intervalo incluye cero."""
    m, sd, hw = estadisticas([(v - 1) * 100 for v in valores])
    if hw is None:
        return f"{m:+.1f}%"
    return f"{m:+.1f}% ±{hw:.1f}" + (" ~" if abs(m) <= hw else "")


if PEDIDOS:
    grupos = [g for g in grupos_disponibles() if g in PEDIDOS or partir_grupo(g)[0] in PEDIDOS]
else:
    grupos = grupos_disponibles()

familias = {}
for g in grupos:
    familias.setdefault(partir_grupo(g)[0], []).append(g)

for fam, gs in familias.items():
    corridas = {}
    for g in gs:
        suma, par = analizar_grupo(g)
        if suma:
            corridas[g] = (suma, par)
    if not corridas:
        continue
    n_t = len(corridas)
    orden = [e for e in TODAS if any(e in s for s, _ in corridas.values())]
    print("\n" + "=" * 100)
    print(f"FAMILIA: {fam} | tiradas usadas ({n_t}): {', '.join(corridas)}")
    print("=" * 100)
    if n_t == 1:
        print("Una sola tirada: no hay variación entre tiradas, solo estimaciones puntuales.")

    print("\nTIEMPO PROMEDIO POR ESCENARIO (media de las tiradas)")
    print(f"{'estructura':<20} {'tiradas':>8} {'media (us)':>12} {'desv. est.':>12} {'IC 95 % ±':>12} {'memoria (B)':>14}")
    for e in orden:
        ts = [s[e]["sum"]["execution_time"] / s[e]["n"] for s, _ in corridas.values() if e in s]
        bs = [s[e]["sum"]["close_bytes"] / s[e]["n"] for s, _ in corridas.values() if e in s]
        m, sd, hw = estadisticas(ts)
        sd_t = f"{sd:,.0f}" if sd is not None else "—"
        hw_t = f"{hw:,.0f}" if hw is not None else "—"
        print(f"{e:<20} {len(ts):>8} {m:>12,.0f} {sd_t:>12} {hw_t:>12} {estadisticas(bs)[0]:>14,.0f}")

    def matriz(titulo, col):
        print(f"\n{titulo}")
        print(f"{'':<20}" + "".join(f"{r:>24}" for r in orden))
        for e in orden:
            celdas = []
            for r in orden:
                if e == r:
                    celdas.append("—")
                    continue
                vals = [razon(p, e, r, col) for _, p in corridas.values() if hay_par(p, e, r)]
                celdas.append(pct(vals) if vals else "n/d")
            print(f"{e:<20}" + "".join(f"{c:>24}" for c in celdas))

    print("\nCómo leer: cada celda es fila / columna − 1, calculada tirada por tirada y promediada;")
    print("'±' es el intervalo de confianza del 95 % entre tiradas y '~' indica que NO se distingue de cero.")
    matriz("TIEMPO, diferencia relativa (negativo = la fila es mejor)", "execution_time")
    matriz("MEMORIA (close_bytes), diferencia relativa (negativo = la fila es mejor)", "close_bytes")