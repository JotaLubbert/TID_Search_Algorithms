import pandas as pd
from pathlib import Path

carpeta = Path("test_result/hashmap_hash_robin/tradicionales")
cols = ["closed_gets", "closed_inserts", "expansions", "generated"]
d = pd.concat([pd.read_csv(f, sep="\t", usecols=cols) for f in carpeta.iterdir()])

print(f"escenarios: {len(d):,}")
print(f"consultas por escenario:   media {d['closed_gets'].mean():,.0f}   mediana {d['closed_gets'].median():,.0f}")
print(f"inserciones por escenario: media {d['closed_inserts'].mean():,.0f}   mediana {d['closed_inserts'].median():,.0f}")
print(f"expansiones por escenario: media {d['expansions'].mean():,.0f}   generados: media {d['generated'].mean():,.0f}")
print("inserciones == generados + 1 en todas las filas:", bool((d["closed_inserts"] == d["generated"] + 1).all()))