"""Compara la distancia que encontró A* con la que trae el .scen, en todos los .tsv de test_result/.

Solo revisa los .tsv que tienen las columnas expected_distance y actual_distance: los de búsquedas
(test_result/busquedas/...) y los del closed (test_result/<estructura>/<grupo>/...). Los de tiempo no
las tienen y se saltan.

Uso: python scripts/validar-distancias.py [carpeta]   (por defecto, test_result/ en la raíz del repo)
"""
import sys
from pathlib import Path

import numpy as np
import pandas as pd

COLUMNAS = ["expected_distance", "actual_distance"]

raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "test_result"

#una carpeta por estructura (o por corrida), con los .tsv de cada mapa en subcarpetas
for carpeta in sorted(c for c in raiz.iterdir() if c.is_dir()):
    revisados = 0
    malos = 0
    for archivo in sorted(p for p in carpeta.rglob("*.tsv*") if p.name.endswith((".tsv", ".tsv.gz"))):
        if not set(COLUMNAS) <= set(pd.read_csv(archivo, sep="\t", nrows=0).columns):
            continue
        #solo las dos columnas que se comparan; la del camino es la más pesada y no se usa
        datos = pd.read_csv(archivo, sep="\t", usecols=COLUMNAS)
        revisados += 1
        # tolerancia relativa del 0,01% respecto a la distancia esperada
        coinciden = np.isclose(datos["actual_distance"], datos["expected_distance"], rtol=0.0001)
        if not coinciden.all():
            print(f"Discrepancia en {archivo.relative_to(raiz)}: {(~coinciden).sum()} filas")
            malos += 1
    if revisados == 0:
        continue
    if malos == 0:
        print(f"Todo bien en {carpeta.name}: {revisados} archivos")
    else:
        print(f"{carpeta.name}: {malos} de {revisados} archivos con discrepancias")
