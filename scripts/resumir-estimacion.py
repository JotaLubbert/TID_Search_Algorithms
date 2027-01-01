"""Suma las estimaciones de --estimar de todas las combinaciones de una carpeta de resultados.

Cada combinación estimada deja test_result/<carpeta>/<open>+<closed>/estimacion*.tsv, con una fila
por mapa y, para cada modo, los segundos estimados y su varianza. Este script los suma por modo y
colección, y muestra el tiempo total de CPU de la corrida completa (una copia del programa por
combinación) y, con --trabajos, cuánto tardaría con esa cantidad de trabajos en paralelo.

Si un mapa de una combinación aparece en más de una estimación (por ejemplo, una completa y otra con
--coleccion), se usa la más reciente. Avisa de las combinaciones a las que les faltan mapas que sí
tienen otras (una estimación que se cortó), porque su total sale corto.
El margen supone que los errores de todas las combinaciones van en la misma dirección en cada mapa
(todas se estiman con los mismos escenarios), así que es conservador.

Uso: python scripts/resumir-estimacion.py <carpeta> [--trabajos N]
     (<carpeta> es la de --salida, dentro de test_result/)
Solo usa la librería estándar.
"""
import argparse
import csv
import glob
import math
import os
from collections import defaultdict

MODOS = ["solo-busqueda", "resta", "traza", "ambos"]


def duracion(segundos):
    s = round(segundos)
    if s < 60:
        return f"{s} s"
    if s < 3600:
        return f"{s // 60} min {s % 60:02d} s"
    if s < 86400:
        return f"{s // 3600} h {s % 3600 // 60:02d} min"
    return f"{s // 86400} d {s % 86400 // 3600:02d} h"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("carpeta", help="la carpeta de --salida, dentro de test_result/")
    parser.add_argument("--trabajos", type=int, default=0,
                        help="trabajos en paralelo en el cluster, para estimar el tiempo de reloj")
    args = parser.parse_args()

    raiz = os.path.join("test_result", args.carpeta)
    archivos = glob.glob(os.path.join(raiz, "*", "estimacion*.tsv"))
    archivos = [a for a in archivos if not os.path.basename(a).startswith("estimacion_muestra")]
    if not archivos:
        raise SystemExit(f"no hay estimaciones en {raiz}/*/estimacion*.tsv")

    # (combinación, colección, mapa) -> fila. Los archivos van del más antiguo al más reciente, así que
    # un mapa repetido se queda con la estimación más reciente
    filas = {}
    for archivo in sorted(archivos, key=os.path.getmtime):
        combo = os.path.basename(os.path.dirname(archivo))
        with open(archivo, newline="") as f:
            for n, fila in enumerate(csv.DictReader(f, delimiter="\t"), start=2):
                try:
                    valores = [(float(fila[f"{m}_s"]), float(fila[f"{m}_var"])) for m in MODOS]
                    escenarios = int(fila["escenarios"])
                except (TypeError, ValueError, KeyError):
                    # una fila cortada (la estimación se detuvo mientras escribía)
                    print(f"aviso: se ignora la línea {n} de {archivo}, está incompleta")
                    continue
                filas[(combo, fila["coleccion"], fila["mapa"])] = (escenarios, valores)
    if not filas:
        raise SystemExit(f"las estimaciones de {raiz} no tienen mapas (¿la corrida ya estaba completa?)")

    # combinaciones a las que les faltan mapas que sí tienen otras
    por_combo_mapas = defaultdict(set)
    for combo, col, mapa in filas:
        por_combo_mapas[combo].add((col, mapa))
    todos = set().union(*por_combo_mapas.values())
    for combo in sorted(por_combo_mapas):
        faltan = todos - por_combo_mapas[combo]
        if faltan:
            print(f"aviso: a {combo} le faltan {len(faltan)} de {len(todos)} mapas (¿su estimación se cortó?); su total sale corto")

    # por colección y modo: segundos sumados sobre combinaciones y mapas. Para el margen, en cada mapa se
    # suman las desviaciones de las combinaciones (errores en la misma dirección) y recién entonces se
    # suman las varianzas de los mapas, que sí son independientes entre sí
    segundos = defaultdict(lambda: [0.0] * len(MODOS))
    desv_mapa = defaultdict(lambda: [0.0] * len(MODOS))
    mapas = defaultdict(set)
    escenarios = defaultdict(int)
    # por combinación: segundos de cada modo (para el tiempo de reloj, que depende de la más lenta)
    por_combo = defaultdict(lambda: [0.0] * len(MODOS))
    for (combo, col, mapa), (n_esc, valores) in filas.items():
        mapas[col].add(mapa)
        escenarios[col] += n_esc
        for i, (s, v) in enumerate(valores):
            segundos[col][i] += s
            desv_mapa[(col, mapa)][i] += math.sqrt(v)
            por_combo[combo][i] += s
    varianza = defaultdict(lambda: [0.0] * len(MODOS))
    for (col, _), desv in desv_mapa.items():
        for i, d in enumerate(desv):
            varianza[col][i] += d * d

    combos = len(por_combo)
    print(f"{combos} combinaciones estimadas en {raiz}")
    print("Tiempo de CPU (una copia del programa por combinación, sumando todas):\n")
    print(f"{'colección':<16}{'mapas':>7}{'búsquedas':>12}" + "".join(f"{m:>16}" for m in MODOS))
    total = [0.0] * len(MODOS)
    total_var = [0.0] * len(MODOS)
    for col in sorted(segundos):
        print(f"{col:<16}{len(mapas[col]):>7}{escenarios[col]:>12}" + "".join(f"{duracion(s):>16}" for s in segundos[col]))
        for i in range(len(MODOS)):
            total[i] += segundos[col][i]
            total_var[i] += varianza[col][i]
    n_mapas = sum(len(m) for m in mapas.values())
    print(f"{'total':<16}{n_mapas:>7}{sum(escenarios.values()):>12}" + "".join(f"{duracion(s):>16}" for s in total))
    print(f"{'margen (95 %)':<35}" + "".join(f"{'± ' + duracion(2 * math.sqrt(v)):>16}" for v in total_var))
    print("\n(búsquedas cuenta cada escenario una vez por combinación)")

    if args.trabajos > 0:
        # con un trabajo por combinación, el reloj lo marca la combinación más lenta; con menos
        # trabajos que combinaciones, al menos el total repartido entre ellos
        print(f"\nCon {args.trabajos} trabajos en paralelo (aprox.):")
        for i, modo in enumerate(MODOS):
            mas_lenta = max(c[i] for c in por_combo.values())
            reloj = max(mas_lenta, total[i] / args.trabajos)
            print(f"  {modo:<15}{duracion(reloj):>16}")
        print("  (supone nodos exclusivos; si se divide por --coleccion, el más lento baja)")


if __name__ == "__main__":
    main()
