import itertools
import re
import sys
from pathlib import Path

import pandas as pd

# Estructuras comparadas (nombres de las carpetas en test_result/)
ESTRUCTURAS = ["hashmap", "hashmap_hash_robin", "robin_hood", "judy"]
OPCIONALES = ["judy_rapido"]  # solo se incluyen donde existan sus resultados
TODAS = ESTRUCTURAS + OPCIONALES
BASE = "hashmap"  # referencia principal
CLAVE = ["start_x", "start_y", "goal_x", "goal_y"]
RAIZ = Path("test_result")

# Uso: python script.py [grupo ...] [-v]
#   grupo = carpeta dentro de test_result/<estructura>/ (tradicionales, tradicionales_2, laberintos, ...)
_args = [a for a in sys.argv[1:] if not a.startswith("-")]
PEDIDOS = _args
GRUPO = _args[0] if _args else "tradicionales"
VERBOSO = "-v" in sys.argv


def carpeta(e, grupo=None):
    return RAIZ / e / (grupo or GRUPO)


def partir_grupo(nombre):
    """'tradicionales_3' -> ('tradicionales', 3); 'laberintos' -> ('laberintos', 1)."""
    m = re.match(r"^(.*?)_(\d+)$", nombre)
    return (m.group(1), int(m.group(2))) if m else (nombre, 1)


def grupos_disponibles():
    """Grupos presentes para la estructura base: tradicionales, tradicionales_2, ..., luego los demás."""
    base = RAIZ / BASE
    if not base.exists():
        return []
    nombres = [p.name for p in base.iterdir() if p.is_dir()]
    return sorted(nombres, key=lambda n: (partir_grupo(n)[0] != "tradicionales", partir_grupo(n)[0], partir_grupo(n)[1]))


def cargar_mapas(columnas, grupo=None, estructuras=None):
    """Por cada archivo de la estructura base devuelve (nombre, {estructura: DataFrame}) con las
    estructuras que lo tengan. Las obligatorias (ESTRUCTURAS) deben estar; las opcionales, si existen."""
    estructuras = estructuras or TODAS
    cols = sorted(set(columnas) | set(CLAVE))
    base = carpeta(BASE, grupo)
    if not base.exists():
        print(f"No existe {base}")
        return
    for ruta_base in sorted(base.iterdir()):
        nombre = ruta_base.name
        datos = {}
        for e in estructuras:
            ruta = carpeta(e, grupo) / nombre
            if ruta.exists():
                datos[e] = pd.read_csv(ruta, sep="\t", usecols=cols).drop_duplicates(subset=CLAVE)
        if all(e in datos for e in ESTRUCTURAS):
            yield nombre, datos


def cargar(columnas, grupo=None):
    """Como cargar_mapas, pero solo con las estructuras obligatorias y alineadas por escenario
    (inicio y meta): todas devuelven las mismas filas, en el mismo orden."""
    for nombre, datos in cargar_mapas(columnas, grupo, ESTRUCTURAS):
        comun = datos[BASE][CLAVE]
        for e in ESTRUCTURAS:
            comun = comun.merge(datos[e][CLAVE], on=CLAVE)
        yield nombre, {e: comun.merge(datos[e], on=CLAVE, how="left")[list(columnas)] for e in ESTRUCTURAS}


def analizar_grupo(grupo, columnas=("close_bytes", "execution_time")):
    """Sumas por estructura (sobre todos sus escenarios) y por par de estructuras
    (solo sobre los escenarios que ambas tienen), para un grupo de tiradas."""
    cols = list(columnas)
    suma, par = {}, {}
    for nombre, d in cargar_mapas(cols, grupo):
        for e, df in d.items():
            s = suma.setdefault(e, {"n": 0, "sum": pd.Series(0.0, index=cols)})
            s["n"] += len(df)
            s["sum"] += df[cols].sum()
        for a, b in itertools.combinations(d.keys(), 2):
            m = d[a][CLAVE + cols].merge(d[b][CLAVE + cols], on=CLAVE, suffixes=("_a", "_b"))
            p = par.setdefault((a, b), {"n": 0, "a": pd.Series(0.0, index=cols), "b": pd.Series(0.0, index=cols)})
            p["n"] += len(m)
            for c in cols:
                p["a"][c] += m[c + "_a"].sum()
                p["b"][c] += m[c + "_b"].sum()
    return suma, par


def hay_par(par, e, r):
    return (e, r) in par or (r, e) in par


def razon(par, e, r, col):
    """Promedio de e / promedio de r, sobre los escenarios que ambas tienen."""
    if (e, r) in par:
        p = par[(e, r)]
        return p["a"][col] / p["b"][col]
    p = par[(r, e)]
    return p["b"][col] / p["a"][col]


def dif_us(par, e, r):
    """Diferencia de tiempo promedio (e - r) en microsegundos por escenario."""
    if (e, r) in par:
        p = par[(e, r)]
        return (p["a"]["execution_time"] - p["b"]["execution_time"]) / p["n"]
    p = par[(r, e)]
    return (p["b"]["execution_time"] - p["a"]["execution_time"]) / p["n"]