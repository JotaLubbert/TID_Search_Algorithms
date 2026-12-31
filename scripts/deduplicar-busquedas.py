#!/usr/bin/env python3
"""Deduplica test_result/busquedas/ -> test_result/busquedas_unicas/.

Por qué existe: dos copias del programa escribieron a la vez en los mismos .tsv, así que hay
filas repetidas, líneas pegadas/cortadas, encabezados repetidos y filas perdidas. Aquí se conserva
la PRIMERA fila válida de cada escenario (decisión del autor), se cuentan las demás copias, se
cruza con el .scen y con los tiempos (por defecto test_result/solo_busqueda), y se escribe todo
sin la columna `path`.

Definiciones de los conteos (por estructura x colección):
  lineas_leidas       líneas del archivo sin contar el encabezado de la línea 1
  malformadas         formato inválido: != 15 campos, número no convertible, path_len != '(' en
                      path, escenario fuera de rango, línea vacía o encabezado repetido
  discrepancias_scen  formato válido pero start/goal/expected_distance no coinciden con el .scen
                      (no se consideran válidas)
  validas             pasan formato y .scen   (lineas_leidas = malformadas + discrepancias_scen + validas)
  unicas              escenarios con al menos una fila válida (= filas escritas)
  duplicadas_*        copias válidas posteriores a la primera, idénticas (incluye path) o distintas
  faltantes           escenarios del .scen sin fila válida
  discrepancias_tiempos  filas conservadas cuyo start/goal/expansions no coinciden con los
                      tiempos (o que no existen allí)
Uso: python scripts/deduplicar-busquedas.py [--tiempos DIR] [--salida DIR] [--mapas N]
(--mapas N: solo N mapas por colección, para pruebas; con eso se omiten los chequeos de conteos totales)
"""
import argparse, gzip, math, os, sys
from collections import Counter, defaultdict
from hashlib import blake2b
import numpy as np
import pandas as pd


def plano_o_gz(ruta):
    """El .tsv, o su versión comprimida .tsv.gz si el plano ya no está (pandas lee los dos)."""
    return ruta if os.path.exists(ruta) else ruta + ".gz"

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))  # raíz del repo (el script vive en scripts/)
ESTRUCTURAS = ["binary-heap", "radix-heap", "radix-alt-round", "veb-tree", "quick-heap", "quick-heap-scalar"]
COLECCIONES = ["DragonAges", "Starcraft"]
# Debe coincidir con HEADER_BUSQUEDA de src/archivos/escritura.rs
COLS = "escenario start_x start_y goal_x goal_y expected_distance actual_distance path_len expansions generated open_bytes open_used_bytes open_peak_bytes close_bytes path".split()
HEADER = "\t".join(COLS)
ENTEROS = [0, 1, 2, 3, 4, 7, 8, 9, 10, 11, 12, 13]
FLOATS = [5, 6]
ESPERADO = {"DragonAges": (156, 155620), "Starcraft": (75, 211390)}

def cargar_scen(col, mapa):
    """Lista (start_x,start_y,goal_x,goal_y,costo '8 decimales') por escenario, saltando 'version 1'."""
    out = []
    with open(f"{RAIZ}/test_data/{col}/{mapa}") as f:
        next(f)  # version 1
        for l in f:
            c = l.rstrip("\n").split("\t")
            if len(c) != 9:
                continue
            out.append((c[4], c[5], c[6], c[7], f"{float(c[8]):.8f}"))
    return out

def cargar_tiempos(tiempos, est, col, mapa, n):
    """Arrays start/goal/expansions por escenario de la corrida de tiempos; valida que esté completa."""
    df = pd.read_csv(plano_o_gz(f"{tiempos}/{est}/{col}/{mapa}.tsv"), sep="\t",
                     usecols=["escenario", "start_x", "start_y", "goal_x", "goal_y", "expansions"],
                     dtype="int64")
    if len(df) != n or df["escenario"].duplicated().any() or set(df["escenario"]) != set(range(n)):
        raise SystemExit(f"tiempos incompletos/sucios: {est}/{col}/{mapa} ({len(df)} filas, {n} esperadas)")
    return df.set_index("escenario").sort_index().to_numpy()  # columnas: sx sy gx gy exp

def parsear(linea, n):
    """Devuelve (campos, motivo). campos es None si la línea es malformada."""
    if linea == "":
        return None, "vacia"
    if linea.startswith("escenario\t"):
        return None, "encabezado"
    c = linea.split("\t")
    if len(c) != 15:
        return None, "campos"
    for i in ENTEROS:
        if not (c[i].isascii() and c[i].isdigit()):
            return None, "numero"
    for i in FLOATS:
        try:
            if c[i] != c[i].strip() or not math.isfinite(float(c[i])):
                return None, "numero"
        except ValueError:
            return None, "numero"
    if int(c[7]) != c[14].count("("):
        return None, "path_len"
    if int(c[0]) >= n:
        return None, "rango"
    return c, None

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tiempos", default=f"{RAIZ}/test_result/solo_busqueda",
                    help="carpeta con los tiempos de cada estructura, para cruzar start/goal/expansions")
    ap.add_argument("--salida", default=f"{RAIZ}/test_result/busquedas_unicas")
    ap.add_argument("--mapas", type=int, default=None)
    a = ap.parse_args()
    salida = a.salida
    if not os.path.isdir(a.tiempos):
        sys.exit(f"ERROR: no existe {a.tiempos}")
    tmp = salida + ".parcial"
    for d in (salida, tmp):
        if os.path.exists(d):
            sys.exit(f"ERROR: ya existe {d}; no se pisa. Detenido.")
    os.makedirs(tmp)

    resumen, faltantes, difs, disc_det, motivos = [], [], [], [], Counter()
    falt_set = {e: set() for e in ESTRUCTURAS}      # (col, mapa, escenario) por estructura
    universo = set()
    conj_busq = {}                                  # (col, mapa) -> escenarios únicos por estructura (validación)
    ncols = {}

    for col in COLECCIONES:
        mapas = sorted(f[:-len(".scen")] if False else f for f in os.listdir(f"{RAIZ}/test_data/{col}") if f.endswith(".map.scen"))
        if a.mapas:
            mapas = mapas[:a.mapas]
        scens = {m: cargar_scen(col, m) for m in mapas}
        tot = sum(len(v) for v in scens.values())
        if not a.mapas and (len(mapas), tot) != ESPERADO[col]:
            sys.exit(f"{col}: {len(mapas)} mapas / {tot} escenarios, se esperaba {ESPERADO[col]}")
        for m in mapas:
            for e in range(len(scens[m])):
                universo.add((col, m, e))
        for est in ESTRUCTURAS:
            R = Counter()
            dif_cols = Counter()
            for m in mapas:
                sc = scens[m]; n = len(sc)
                cr = cargar_tiempos(a.tiempos, est, col, m, n)
                ruta = plano_o_gz(f"{RAIZ}/test_result/busquedas/{est}/{col}/{m}.tsv")
                guardadas = {}   # escenario -> (campos[:14], hash del path)
                if os.path.exists(ruta):
                    with (gzip.open(ruta, "rb") if ruta.endswith(".gz") else open(ruta, "rb")) as f:
                        primera = True
                        for raw in f:
                            linea = raw.rstrip(b"\r\n").decode("latin-1")
                            if primera:
                                primera = False
                                if linea == HEADER:
                                    continue
                                # sin encabezado en la línea 1: se trata como una línea más
                            R["lineas_leidas"] += 1
                            c, motivo = parsear(linea, n)
                            if c is None:
                                R["malformadas"] += 1
                                motivos[(est, col, motivo)] += 1
                                continue
                            e = int(c[0])
                            s = sc[e]
                            if (c[1], c[2], c[3], c[4], c[5]) != s:
                                R["discrepancias_scen"] += 1
                                disc_det.append((est, col, m, e, "scen"))
                                continue
                            R["validas"] += 1
                            h = blake2b(c[14].encode("latin-1"), digest_size=8).digest()
                            if e not in guardadas:
                                guardadas[e] = (c[:14], h)
                            else:
                                p, ph = guardadas[e]
                                dc = tuple(COLS[i] for i in range(14) if p[i] != c[i]) + (("path",) if ph != h else ())
                                if dc:
                                    R["duplicadas_distintas"] += 1
                                    dif_cols[dc] += 1
                                else:
                                    R["duplicadas_identicas"] += 1
                R["unicas"] += len(guardadas)
                # faltantes
                for e in range(n):
                    if e not in guardadas:
                        R["faltantes"] += 1
                        faltantes.append((est, col, m, e))
                        falt_set[est].add((col, m, e))
                # cruce con los tiempos (start/goal/expansions)
                for e, (c, _) in guardadas.items():
                    esperado = cr[e]
                    obt = (int(c[1]), int(c[2]), int(c[3]), int(c[4]), int(c[8]))
                    if tuple(int(x) for x in esperado) != obt:
                        R["discrepancias_tiempos"] += 1
                        disc_det.append((est, col, m, e, "tiempos"))
                # salida: mismas columnas sin path, ordenadas por escenario
                d = f"{tmp}/{est}/{col}"
                os.makedirs(d, exist_ok=True)
                with open(f"{d}/{m}.tsv", "w") as o:
                    o.write("\t".join(COLS[:14]) + "\n")
                    for e in sorted(guardadas):
                        o.write("\t".join(guardadas[e][0]) + "\n")
            for dc, k in dif_cols.items():
                difs.append((est, col, ",".join(dc), k))
            resumen.append((est, col, R))
            print(est, col, dict(R), flush=True)

    # --- tablas finales ---
    claves = ["lineas_leidas", "malformadas", "validas", "unicas", "duplicadas_identicas",
              "duplicadas_distintas", "faltantes", "discrepancias_scen", "discrepancias_tiempos"]
    with open(f"{tmp}/resumen.tsv", "w") as o:
        o.write("estructura\tcoleccion\t" + "\t".join(claves) + "\n")
        for est, col, R in resumen:
            o.write(f"{est}\t{col}\t" + "\t".join(str(R[k]) for k in claves) + "\n")
    with open(f"{tmp}/faltantes.tsv", "w") as o:
        o.write("estructura\tcoleccion\tmapa\tescenario\n")
        for t in faltantes:
            o.write("\t".join(map(str, t)) + "\n")
    with open(f"{tmp}/diferencias_duplicados.tsv", "w") as o:
        o.write("estructura\tcoleccion\tcolumnas_distintas\tcopias\n")
        for t in difs:
            o.write("\t".join(map(str, t)) + "\n")
    with open(f"{tmp}/discrepancias_detalle.tsv", "w") as o:
        o.write("estructura\tcoleccion\tmapa\tescenario\tcontra\n")
        for t in disc_det:
            o.write("\t".join(map(str, t)) + "\n")
    with open(f"{tmp}/malformadas_por_motivo.tsv", "w") as o:
        o.write("estructura\tcoleccion\tmotivo\tlineas\n")
        for (est, col, mo), k in sorted(motivos.items()):
            o.write(f"{est}\t{col}\t{mo}\t{k}\n")

    # --- validación independiente: lo escrito se relee y se recuenta ---
    for est, col, R in resumen:
        filas = 0
        d = f"{tmp}/{est}/{col}"
        for fn in os.listdir(d):
            with open(f"{d}/{fn}") as f:
                ls = f.read().split("\n")[:-1]
            assert ls[0] == "\t".join(COLS[:14]) and all(len(l.split("\t")) == 14 for l in ls)
            es = [int(l.split("\t", 1)[0]) for l in ls[1:]]
            assert es == sorted(set(es))
            filas += len(es)
        assert filas == R["unicas"], (est, col, filas, R["unicas"])
        n_tot = sum(len(v) for v in scens.values()) if False else None
        assert R["unicas"] + R["faltantes"] == sum(1 for u in universo if u[0] == col), (est, col)
        assert R["lineas_leidas"] == R["malformadas"] + R["discrepancias_scen"] + R["validas"]
        assert R["validas"] == R["unicas"] + R["duplicadas_identicas"] + R["duplicadas_distintas"]
    union = set().union(*falt_set.values())
    inter = set.intersection(*falt_set.values())
    por_col = {c: (len([u for u in union if u[0] == c]), len([u for u in inter if u[0] == c])) for c in COLECCIONES}
    linea = (f"OK {len(universo)} escenarios; faltan en >=1 estructura: {len(union)} "
             f"({', '.join(f'{c}={por_col[c][0]}' for c in COLECCIONES)}); en las 6: {len(inter)} "
             f"({', '.join(f'{c}={por_col[c][1]}' for c in COLECCIONES)})")
    print(linea)
    os.rename(tmp, salida)
    with open(f"{salida}/COMPLETO", "w") as o:   # al final y solo si todo salió bien
        o.write(linea + "\n")

if __name__ == "__main__":
    main()
