"""Suma las estimaciones de --estimar de todas las combinaciones de una carpeta de resultados.

Cada combinación estimada deja test_result/<carpeta>/<open>+<closed>/estimacion*.tsv, con una fila
por mapa y, para cada modo, los segundos estimados y su varianza. Este script los suma por modo y
colección, y muestra el tiempo total de CPU de la corrida completa (una copia del programa por
combinación) y, con --trabajos, cuánto tardaría con esa cantidad de trabajos en paralelo.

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
    archivos = sorted(glob.glob(os.path.join(raiz, "*", "estimacion*.tsv")))
    archivos = [a for a in archivos if "estimacion_muestra" not in os.path.basename(a)]
    if not archivos:
        raise SystemExit(f"no hay estimaciones en {raiz}/*/estimacion*.tsv")

    # por colección y modo: segundos y varianza, sumados sobre combinaciones
    segundos = defaultdict(lambda: [0.0] * len(MODOS))
    varianza = defaultdict(lambda: [0.0] * len(MODOS))
    mapas = defaultdict(set)
    escenarios = defaultdict(int)
    # por combinación: segundos de cada modo (para el tiempo de reloj, que depende de la más lenta)
    por_combo = defaultdict(lambda: [0.0] * len(MODOS))
    for archivo in archivos:
        combo = os.path.basename(os.path.dirname(archivo))
        with open(archivo, newline="") as f:
            for fila in csv.DictReader(f, delimiter="\t"):
                col = fila["coleccion"]
                mapas[col].add(fila["mapa"])
                escenarios[col] += int(fila["escenarios"])
                for i, modo in enumerate(MODOS):
                    s = float(fila[f"{modo}_s"])
                    segundos[col][i] += s
                    varianza[col][i] += float(fila[f"{modo}_var"])
                    por_combo[combo][i] += s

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
