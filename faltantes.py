from pathlib import Path
import numpy as np
import pandas as pd

RAIZ = Path("test_result")
ESTR = ["hashmap", "hashmap_hash_robin", "robin_hood", "judy", "judy_rapido"]
CLAVE = ["mapa", "start_x", "start_y", "goal_x", "goal_y"]
COLS = {"start_x", "start_y", "goal_x", "goal_y", "expected_distance", "actual_distance", "expansions", "generated",
        "close_nodes", "close_bytes", "execution_time", "closed_get_ns", "closed_insert_ns", "closed_gets", "closed_inserts"}

grupos = sorted(p.name for p in (RAIZ / "hashmap").iterdir() if p.is_dir() and p.name.startswith("tradicionales"))
datos = {}
for e in ESTR:
    for g in grupos:
        carpeta = RAIZ / e / g
        if not carpeta.exists():
            continue
        partes = []
        for f in sorted(carpeta.glob("*.tsv")):
            try:
                d = pd.read_csv(f, sep="\t", usecols=lambda c: c in COLS)
                d["mapa"] = f.name
                partes.append(d)
            except Exception as ex:
                print(f"[aviso] no se pudo leer {f}: {ex}")
        if partes:
            datos[(e, g)] = pd.concat(partes, ignore_index=True)
print(f"Grupos leidos: {grupos}\n")

print("=== 1. VALIDACION: distancia obtenida vs distancia del archivo .scen ===")
for e in ESTR:
    tot = ok6 = ok4 = 0
    for g in grupos:
        d = datos.get((e, g))
        if d is None:
            continue
        a, b = d["expected_distance"].to_numpy(), d["actual_distance"].to_numpy()
        tot += len(d)
        ok6 += int(np.isclose(b, a, rtol=0, atol=1e-6).sum())
        ok4 += int(np.isclose(b, a, rtol=1e-4, atol=0).sum())
    if tot:
        print(f"{e:<20} filas {tot:>10,}  coinciden (|dif|<=1e-6): {ok6:>10,}  (rtol 1e-4: {ok4:>10,})")

print("\n=== 2. IGUALDAD ENTRE ESTRUCTURAS (expansiones, generados, distancia) frente a hashmap ===")
for e in ESTR[1:]:
    malas = comp = 0
    for g in grupos:
        a, b = datos.get(("hashmap", g)), datos.get((e, g))
        if a is None or b is None:
            continue
        m = a.drop_duplicates(CLAVE).merge(b.drop_duplicates(CLAVE), on=CLAVE, suffixes=("_a", "_b"))
        comp += len(m)
        dif = ((m["expansions_a"] != m["expansions_b"]) | (m["generated_a"] != m["generated_b"]) |
               ((m["actual_distance_a"] - m["actual_distance_b"]).abs() > 1e-9))
        malas += int(dif.sum())
    if comp:
        print(f"{e:<20} filas comparadas {comp:>10,}  con diferencias: {malas:,}")

print("\n=== 3. MEMORIA POR NODO (close_bytes / close_nodes, todas las tiradas) ===")
for e in ESTR:
    d = [datos[(e, g)] for g in grupos if (e, g) in datos]
    if d:
        d = pd.concat(d)
        print(f"{e:<20} {d['close_bytes'].sum() / d['close_nodes'].sum():8.1f} B/nodo   (mediana por escenario: {(d['close_bytes'] / d['close_nodes']).median():.1f})")

print("\n=== 4. TIEMPO DENTRO DEL CLOSED, por tirada y promedio ===")
print(f"{'estructura':<20} {'get (s)':>9} {'insert (s)':>11} {'Closed (s)':>11} {'ns/get':>8} {'ns/ins':>8} {'sd Closed':>10}  [promedio de tiradas]")
for e in ESTR:
    f = []
    for g in grupos:
        d = datos.get((e, g))
        if d is not None and "closed_get_ns" in d:
            f.append((d["closed_get_ns"].sum() / 1e9, d["closed_insert_ns"].sum() / 1e9,
                      d["closed_gets"].sum(), d["closed_inserts"].sum()))
    if f:
        f = np.array(f)
        cl = f[:, 0] + f[:, 1]
        print(f"{e:<20} {f[:, 0].mean():9.1f} {f[:, 1].mean():11.1f} {cl.mean():11.1f} "
              f"{(f[:, 0] * 1e9 / f[:, 2]).mean():8.1f} {(f[:, 1] * 1e9 / f[:, 3]).mean():8.1f} {cl.std(ddof=1) if len(cl) > 1 else 0:10.1f}  [{len(f)} tiradas]")