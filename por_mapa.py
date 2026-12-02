import pandas as pd
from pathlib import Path

base = Path("test_result/hashmap")
estructuras = ["robin_hood", "judy"]

import sys
GRUPO = sys.argv[1] if len(sys.argv) > 1 else "tradicionales"   # o "laberintos"

def celdas(mapa):
    # ancho x alto leídos del encabezado del .map
    try:
        with open(f"maps/{mapa}", encoding="utf-8") as fh:
            lineas = [fh.readline() for _ in range(3)]
        return int(lineas[1].split()[1]) * int(lineas[2].split()[1])
    except Exception:
        return float("nan")


filas = []
for f in sorted(base.iterdir()):
    a = pd.read_csv(f, sep="\t")
    mapa = f.name.replace(".scen.tsv", "")
    fila = {
        "mapa": mapa.replace(".map", ""),
        "celdas": celdas(mapa),
        "n": len(a),
        "expansiones": a["expansions"].mean(),
        "hashmap B/nodo": a["close_bytes"].sum() / a["close_nodes"].sum(),
    }
    for e in estructuras:
        g = Path("test_result") / e / f.name
        if not g.exists():
            continue
        b = pd.read_csv(g, sep="\t")
        n = min(len(a), len(b))
        fila[f"{e} tiempo %"] = (b["execution_time"][:n].sum() / a["execution_time"][:n].sum() - 1) * 100
        fila[f"{e} B/nodo"] = b["close_bytes"].sum() / b["close_nodes"].sum()
    filas.append(fila)

df = pd.DataFrame(filas).sort_values("judy tiempo %", ascending=False)
pd.set_option("display.width", 250)
pd.set_option("display.max_columns", None)
print(df.round(1).to_string(index=False))

print("\nCorrelación (Spearman) del tiempo % de Judy con:")
for c in ["celdas", "expansiones", "judy B/nodo"]:
    # Spearman = correlación de Pearson entre los rangos (así no se necesita scipy)
    print(f"  {c}: {df['judy tiempo %'].rank().corr(df[c].rank()):.2f}")