from comun import *

# Compara todas las estructuras entre sí, UNA VEZ POR GRUPO DE TIRADAS
# (tradicionales, tradicionales_2, ..., laberintos), y al final resume por tirada
# para detectar tiradas atípicas.
#   python bench.py                 todos los grupos
#   python bench.py tradicionales_2 solo ese grupo
#   python bench.py -r              solo el resumen final
SOLO_RESUMEN = "-r" in sys.argv
UMBRAL_TIEMPO = 0.05  # '*' si el tiempo de una tirada se aleja más de 5 % de la mediana de las tiradas
UMBRAL_REL = 3.0      # '*' si la diferencia relativa se aleja más de 3 puntos de la mediana


def mostrar(grupo, suma, par):
    orden = [e for e in TODAS if e in suma]
    print("\n" + "=" * 100 + f"\nGRUPO: {grupo}\n" + "=" * 100)
    print("Promedios por escenario (sobre todos los escenarios de cada estructura)")
    print(f"{'estructura':<20} {'escenarios':>12} {'close_bytes':>14} {'tiempo (us)':>14}")
    for e in orden:
        s = suma[e]
        print(f"{e:<20} {s['n']:>12,} {s['sum']['close_bytes'] / s['n']:>14,.0f} {s['sum']['execution_time'] / s['n']:>14,.1f}")

    def matriz(titulo, formato):
        print(f"\n{titulo}")
        print(f"{'':<20}" + "".join(f"{r:>20}" for r in orden))
        for e in orden:
            celdas = []
            for r in orden:
                if e == r:
                    celdas.append("—")
                elif hay_par(par, e, r):
                    celdas.append(formato(e, r))
                else:
                    celdas.append("n/d")
            print(f"{e:<20}" + "".join(f"{c:>20}" for c in celdas))

    print("\nCómo leer: cada celda compara la FILA con la COLUMNA (fila / columna); solo cuentan los escenarios comunes.")
    matriz("TIEMPO, diferencia relativa (fila / columna − 1; negativo = la fila es mejor)",
           lambda e, r: f"{(razon(par, e, r, 'execution_time') - 1) * 100:+.1f}%")
    matriz("TIEMPO, diferencia en microsegundos por escenario (fila − columna)",
           lambda e, r: f"{dif_us(par, e, r):+,.0f} us")
    matriz("MEMORIA (close_bytes), diferencia relativa (fila / columna − 1)",
           lambda e, r: f"{(razon(par, e, r, 'close_bytes') - 1) * 100:+.1f}%")


def mediana(vals):
    return float(pd.Series(vals).median()) if len(vals) >= 3 else None


def mostrar_resumen(resumen):
    estructuras = [e for e in TODAS if any(e in s for s, _ in resumen.values())]
    familias = {}
    for g in resumen:
        familias.setdefault(partir_grupo(g)[0], []).append(g)

    print("\n" + "=" * 100 + "\nRESUMEN POR TIRADA\n" + "=" * 100)
    print(f"'*' = la tirada se aleja de la mediana de su familia (más de {UMBRAL_TIEMPO * 100:.0f} % en tiempo absoluto, "
          f"más de {UMBRAL_REL:.0f} puntos en diferencia relativa). Con menos de 3 tiradas no se marca.")

    print("\nTIEMPO PROMEDIO POR ESCENARIO (us)")
    print(f"{'grupo':<20}" + "".join(f"{e:>20}" for e in estructuras))
    for fam, gs in familias.items():
        med = {e: mediana([resumen[g][0][e]["sum"]["execution_time"] / resumen[g][0][e]["n"]
                           for g in gs if e in resumen[g][0]]) for e in estructuras}
        for g in gs:
            fila = []
            for e in estructuras:
                s = resumen[g][0].get(e)
                if not s:
                    fila.append("n/d")
                    continue
                t = s["sum"]["execution_time"] / s["n"]
                marca = "*" if med[e] and abs(t / med[e] - 1) > UMBRAL_TIEMPO else ""
                fila.append(f"{t:,.0f}{marca}")
            print(f"{g:<20}" + "".join(f"{c:>20}" for c in fila))
        print()

    print(f"TIEMPO FRENTE A {BASE} (%; negativo = más rápido), calculado sobre los escenarios comunes")
    otras = [e for e in estructuras if e != BASE]
    print(f"{'grupo':<20}" + "".join(f"{e:>20}" for e in otras))
    for fam, gs in familias.items():
        med = {}
        for e in otras:
            vals = [(razon(resumen[g][1], e, BASE, "execution_time") - 1) * 100 for g in gs if hay_par(resumen[g][1], e, BASE)]
            med[e] = mediana(vals)
        for g in gs:
            fila = []
            for e in otras:
                if not hay_par(resumen[g][1], e, BASE):
                    fila.append("n/d")
                    continue
                v = (razon(resumen[g][1], e, BASE, "execution_time") - 1) * 100
                marca = "*" if med[e] is not None and abs(v - med[e]) > UMBRAL_REL else ""
                fila.append(f"{v:+.1f}%{marca}")
            print(f"{g:<20}" + "".join(f"{c:>20}" for c in fila))
        print()


grupos = PEDIDOS if PEDIDOS else grupos_disponibles()
if not grupos:
    sys.exit(f"No hay carpetas de resultados en {RAIZ / BASE}.")

resumen = {}
for g in grupos:
    suma, par = analizar_grupo(g)
    if not suma:
        print(f"\n[{g}] sin datos comparables")
        continue
    resumen[g] = (suma, par)
    if not SOLO_RESUMEN:
        mostrar(g, suma, par)

if resumen:
    mostrar_resumen(resumen)