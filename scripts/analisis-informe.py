"""Análisis de los resultados para el informe.

Una función por subsección de resultados.tex:
    4.1 validacion()      -> tab:res-validacion
    4.2 tiempo_total()    -> tab:res-tiempo-total, tab:res-tiempo-coleccion, tab:res-tiempo-dificultad, figuras
    4.3 tiempo_open()     -> tab:res-open, tab:res-open-coleccion, figuras, QuickHeap vs QuickHeapScalar
    4.4 memoria()         -> tab:res-memoria, figura por dificultad
    4.5 cronometro()      -> tab:res-cronometro
La carga de datos va al principio y main() corre todo.

Uso:
    nice .venv/bin/python scripts/analisis-informe.py                  # corrida final (exige busquedas_unicas/COMPLETO)
    nice .venv/bin/python scripts/analisis-informe.py --unicas DIR --salida DIR   # pruebas con otra carpeta
    ... --secciones 4.1,4.5      # solo algunas subsecciones

Salida (carpeta nueva; si ya existe el script se detiene): generated_output/informe_v5/{General,DragonAges,Starcraft}/
con CSV y PNG, más generated_output/informe/cifras.md con todas las cifras en formato chileno.

Definiciones (iguales a las de la metodología):
    tiempo total corregido = execution_time - 2 * open_intervals * clock_overhead_ns
    t_open                 = open_timer_ns  - open_intervals * clock_overhead_ns
    cocientes pareados contra BinaryHeap en la misma búsqueda; el de tiempo solo donde BinaryHeap tardó
    >= 50 µs (en tiempo corregido).
"""
import argparse
import sys
from pathlib import Path

import numpy as np
import pandas as pd


def tsvs(carpeta):
    """Los .tsv de <carpeta>/<colección>/, planos o comprimidos (.tsv.gz: pandas los lee igual)."""
    return sorted(p for p in carpeta.glob("*/*.tsv*") if p.name.endswith((".tsv", ".tsv.gz")))
import matplotlib
matplotlib.use("Agg")  # solo guarda imágenes, no abre ventanas
import matplotlib.pyplot as plt
from matplotlib import font_manager as fm
from matplotlib.ticker import FuncFormatter
from matplotlib.transforms import offset_copy
from matplotlib.patches import Patch

# ----------------------------------------------------------------------------------------------
# Constantes
# ----------------------------------------------------------------------------------------------
RAIZ = Path(__file__).resolve().parent.parent  # raíz del repo (el script vive en scripts/)
CRONOMETRADA = RAIZ / "test_result" / "cronometrada"
LIMPIA = RAIZ / "test_result" / "limpia"
UNICAS = RAIZ / "test_result" / "busquedas_unicas"
SCEN = RAIZ / "test_data"
SALIDA = RAIZ / "generated_output" / "informe_v5"

COLECCIONES = ["DragonAges", "Starcraft"]  # Mazes no entra en el informe
NOMBRE_COLECCION = {"DragonAges": "DragonAges", "Starcraft": "StarCraft"}  # cómo se escribe en el informe
GENERAL = "General"
SCOPES = [GENERAL, *COLECCIONES]
BASE = "binary-heap"  # las demás estructuras se comparan contra esta
# orden de la metodología (y de las tablas)
ESTRUCTURAS = ["binary-heap", "radix-heap", "radix-alt-round", "veb-tree", "quick-heap", "quick-heap-scalar"]
OTRAS = [s for s in ESTRUCTURAS if s != BASE]
NIVELES = ["Fácil", "Medio", "Difícil"]
UMBRAL_NS = 50_000          # 50 µs: el cociente de tiempo solo cuenta donde BinaryHeap tardó al menos esto
TOL_OPTIMA = 1e-6           # el .scen trae el costo con 8 decimales
Z = 1.96                    # IC 95 %
KB = 1024                   # 1 KB = 1.024 bytes
# Tamaño de la open para la figura por tamaño: BinaryHeap reserva 64 bytes por nodo (la entrada
# (clave, Reverse(seq), nodo) con su relleno) más 32 de su struct (Vec de 24 y el contador seq, con
# relleno). Así, nodos = (open_peak_bytes_BinaryHeap - 32) / 64, que es la capacidad del Vec en su
# máximo y por eso una potencia de 2.
BH_BYTES_NODO = 64
BH_BYTES_STRUCT = 32
OPEN_MIN_TRAMO = 128        # las capacidades menores se juntan en un solo tramo
MIN_POR_TRAMO = 50          # un tamaño con menos búsquedas no se dibuja

COLS_CRONO = ["escenario", "start_x", "start_y", "goal_x", "goal_y", "expansions", "execution_time",
              "open_timer_ns", "open_intervals", "clock_overhead_ns"]
COLS_LIMPIA = ["escenario", "start_x", "start_y", "goal_x", "goal_y", "expansions", "execution_time"]
# path no se lee nunca (en busquedas pesa 20 GB); generated y path_len tampoco se usan
COLS_UNICAS = ["escenario", "start_x", "start_y", "goal_x", "goal_y", "expected_distance", "actual_distance",
               "expansions", "open_bytes", "open_used_bytes", "open_peak_bytes", "close_bytes"]

# ----------------------------------------------------------------------------------------------
# Estilo de gráficos
# ----------------------------------------------------------------------------------------------
# el color sigue a la estructura; QuickHeapScalar usa el de QuickHeap con línea discontinua o rayas
ESTILO = {
    "binary-heap": ("BinaryHeap", "#2a78d6"),
    "radix-heap": ("RadixHeap", "#eb6834"),
    "radix-alt-round": ("RadixAltRound", "#eda100"),
    "veb-tree": ("vEB", "#1baf7a"),
    "quick-heap": ("QuickHeap", "#b8327a"),
    "quick-heap-scalar": ("QuickHeapScalar", "#b8327a"),
}
NOMBRE = {s: ESTILO[s][0] for s in ESTRUCTURAS}
PATRON = {"quick-heap-scalar": {"linestyle": (0, (4, 2)), "hatch": "////"}}
GRIS_RESTO = "#bdbcb5"  # la parte de A* que no es la open
INK = {"primary": "#0b0b0b", "secondary": "#52514e", "muted": "#898781",
       "grid": "#e1e0d9", "axis": "#c3c2b7", "surface": "#ffffff"}  # blanco, el color de la página del informe

# registra los OTF de Latin Modern (matplotlib no los encuentra solo)
for _f in ("regular", "bold", "italic", "bolditalic"):
    fm.fontManager.addfont(f"/usr/share/texmf-dist/fonts/opentype/public/lm/lmroman10-{_f}.otf")

plt.rcParams.update({
    "figure.facecolor": INK["surface"], "axes.facecolor": INK["surface"], "savefig.facecolor": INK["surface"],
    # Tipografía Latin Modern Roman (la del informe); STIX solo de respaldo para un glifo que falte.
    # Las figuras miden 6,3 in (el ancho del texto, 16 cm) y se imprimen 1:1, así que todo texto es de 9 pt o más.
    "font.family": ["Latin Modern Roman", "STIXGeneral"],
    "mathtext.fontset": "custom", "mathtext.rm": "Latin Modern Roman", "mathtext.it": "Latin Modern Roman:italic",
    "mathtext.bf": "Latin Modern Roman:bold", "mathtext.fallback": "stix",
    "axes.formatter.use_mathtext": True, "axes.unicode_minus": True, "font.size": 9,
    "xtick.labelsize": 9, "ytick.labelsize": 9, "axes.labelsize": 9, "legend.fontsize": 9, "figure.dpi": 100,
    "axes.edgecolor": INK["axis"], "axes.linewidth": 0.8,
    "axes.spines.top": False, "axes.spines.right": False,
    "axes.titlesize": 9, "axes.titlelocation": "left", "axes.titlecolor": INK["primary"], "axes.titlepad": 5,
    "axes.labelcolor": INK["secondary"],
    "axes.grid": True, "axes.grid.axis": "y", "axes.axisbelow": True,
    "grid.color": INK["grid"], "grid.linewidth": 0.6, "grid.linestyle": "-",
    "xtick.color": INK["muted"], "ytick.color": INK["muted"],
    "xtick.labelcolor": INK["secondary"], "ytick.labelcolor": INK["secondary"],
    "xtick.major.size": 0, "ytick.major.size": 0,
    "lines.linewidth": 1.4, "lines.solid_capstyle": "round", "lines.solid_joinstyle": "round",
    "legend.frameon": False,
})


def linea(s):
    return PATRON.get(s, {}).get("linestyle", "-")


def fmt_number(value, decimals=0):
    # formato chileno: punto para miles y coma para decimales
    text = f"{value:,.{decimals}f}"
    return text.replace(",", "_").replace(".", ",").replace("_", ".")


def fmt_value(value):
    # tres cifras significativas: 0,123 · 1,23 · 12,3 · 123
    decimals = 0 if value >= 100 else 1 if value >= 10 else 2 if value >= 1 else 3
    return fmt_number(value, decimals)


def apply_tick_format(ax, axis="y", suffix=""):
    # mismos decimales en todas las marcas del eje, los justos para que no se repitan.
    # Se llama después de tight_layout porque el ajuste del tamaño puede cambiar las marcas.
    target = ax.yaxis if axis == "y" else ax.xaxis
    ticks = target.get_majorticklocs()
    step = np.min(np.diff(ticks)) if len(ticks) > 1 else 1
    decimals = next(d for d in range(7) if abs(round(step * 10**d) - step * 10**d) < 1e-6)
    target.set_major_formatter(FuncFormatter(lambda v, _: fmt_number(v, decimals) + suffix))


def apply_ratio_format(ax, axis="y"):
    apply_tick_format(ax, axis, "×")


def keep_reference_visible(ax):
    # la línea 1× siempre dentro del eje y con aire a ambos lados
    y_min, y_max = ax.get_ylim()
    span = max(y_max, 1) - min(y_min, 1)
    ax.set_ylim(min(y_min, 1 - 0.06 * span), max(y_max, 1 + 0.06 * span))


def plot_series(ax, drawn, name, x, y, color, label, twin_label, linestyle="-"):
    # si otra estructura ya dibujó exactamente la misma curva, la nueva la taparía entera:
    # la de abajo se engrosa para que asome como un borde y la leyenda lo dice
    x, y = np.asarray(x, dtype=float), np.asarray(y, dtype=float)
    for other, (ox, oy, oline) in drawn.items():
        if np.array_equal(ox, x) and np.array_equal(oy, y):
            oline.set_linewidth(4.5)
            oline.set_zorder(2)
            ax.plot(x, y, color=color, label=twin_label(other), zorder=3, linestyle=linestyle)
            return
    line, = ax.plot(x, y, color=color, label=label, linestyle=linestyle)
    drawn[name] = (x, y, line)


def panel_legend(ax, ncol=2, baja=0.55):
    # la leyenda va bajo el panel, a una distancia fija en pulgadas (no tapa curvas)
    below_axis = offset_copy(ax.transAxes, fig=ax.figure, y=-baja, units="inches")
    ax.legend(loc="upper center", bbox_to_anchor=(0.5, 0), bbox_transform=below_axis, ncol=ncol,
              fontsize=9, labelcolor=INK["secondary"], handlelength=1.6, columnspacing=1.0)


def add_end_labels(ax, ends):
    # etiqueta cada línea en su extremo derecho, salvo que choquen (ahí basta la leyenda)
    if len(ends) < 2:
        return
    y_min, y_max = ax.get_ylim()
    positions = sorted((y - y_min) / (y_max - y_min) for _, y, _ in ends)
    if min(b - a for a, b in zip(positions, positions[1:])) < 0.07:
        return
    for x, y, label in ends:
        ax.annotate(label, xy=(x, y), xytext=(6, 0), textcoords="offset points",
                    va="center", fontsize=9, color=INK["secondary"])


def add_hatches(bars, structures):
    for bar, s in zip(bars, structures):
        hatch = PATRON.get(s, {}).get("hatch")
        if hatch:
            bar.set_hatch(hatch)


def label_bars(ax, x, values, texts, baseline=0, minimo=None, sitio=0.0):
    # el número en la punta de cada barra (girado 90° para que quepa en paneles angostos); si la barra baja
    # de la línea base, bajo la punta. Color casi negro para que se lea aunque la barra apenas salga de la línea.
    for xi, value, text in zip(x, values, texts):
        down = value < baseline
        if down and minimo is not None and value - minimo < sitio:
            # no cabe bajo la punta (la barra casi no sale de la línea): el número va sobre la línea base
            ax.annotate(text, xy=(xi, baseline), xytext=(0, 2), textcoords="offset points",
                        ha="center", va="bottom", rotation=90, fontsize=9, color=INK["primary"])
            continue
        ax.annotate(text, xy=(xi, value), xytext=(0, -2 if down else 2), textcoords="offset points",
                    ha="center", va="top" if down else "bottom", rotation=90, fontsize=9, color=INK["primary"])


def titular(fig, titulo, extra_in=0.32):
    """Título corto sobre la figura (solo en los gráficos por colección; los de General van sin título porque
    el caption del informe lo reemplaza). Agrega `extra_in` pulgadas arriba y reescala los ejes para que
    conserven su tamaño y su distancia al borde inferior en pulgadas: así el resto del diseño no se mueve."""
    if not titulo:
        return
    w, h = fig.get_size_inches()
    H = h + extra_in
    fig.set_size_inches(w, H)
    for ax in fig.axes:
        x0, y0, ww, hh = ax.get_position().bounds
        ax.set_position([x0, y0 * h / H, ww, hh * h / H])
    fig.suptitle(titulo, x=0.01, y=1 - 0.08 / H, ha="left", va="top", fontsize=9, color=INK["primary"])


def guardar(fig, ruta):
    fig.savefig(ruta, dpi=300)
    plt.close(fig)
    print(f"guardado {ruta}")


# ----------------------------------------------------------------------------------------------
# Formato de cifras para cifras.md (chileno, con redondeo pedido)
# ----------------------------------------------------------------------------------------------
def f_int(v):
    return fmt_number(v, 0)


def f_ms(v_ms):
    # ms con 2 decimales; menor que 1 ms, 3 cifras significativas
    if not np.isfinite(v_ms):
        return "n/d"
    a = abs(v_ms)
    dec = 2 if a >= 1 or a == 0 else 2 - int(np.floor(np.log10(a)))
    return fmt_number(v_ms, dec)


def f_ratio(v):
    return fmt_number(v, 3) if np.isfinite(v) else "n/d"


def f_pct(v):
    # 1 decimal; 2 si es menor que 1 %
    if not np.isfinite(v):
        return "n/d"
    return fmt_number(v, 2 if 0 < abs(v) < 1 else 1)


def f_ns(v):
    return fmt_number(v, 1) if np.isfinite(v) else "n/d"


def f_kb(v):
    # KB siempre con 1 decimal (formato uniforme por columna para que las tablas alineen)
    if not np.isfinite(v):
        return "n/d"
    return fmt_number(v, 1)


def f_cut(v):
    # corte de bucket: entero si lo es, si no 2 decimales
    return fmt_number(v, 0 if abs(v - round(v)) < 1e-9 else 2)


def tabla_md(cabeceras, filas):
    out = ["| " + " | ".join(cabeceras) + " |", "|" + "|".join(["---"] * len(cabeceras)) + "|"]
    out += ["| " + " | ".join(str(c) for c in f) + " |" for f in filas]
    return "\n".join(out)


class Cifras:
    """Junta las cifras por etiqueta (tabla o párrafo del informe) y las escribe en el orden de ORDEN."""
    ORDEN = ["sec:datos", "sec:mediciones", "sec:resultados", "sec:res-validacion", "tab:res-validacion",
             "sec:res-tiempo-general", "tab:res-tiempo-total", "sec:res-tiempo-coleccion",
             "tab:res-tiempo-coleccion", "sec:res-tiempo-dificultad", "tab:res-tiempo-dificultad",
             "fig:res-tiempo-tamano-open", "sec:res-open-total", "tab:res-open", "sec:res-open-operacion",
             "tab:res-open-coleccion", "fig:res-open-dificultad", "par:vectoriales", "sec:res-memoria",
             "tab:res-memoria", "fig:res-memoria-dificultad", "sec:res-cronometro", "tab:res-cronometro"]
    TITULO = {"sec:datos": "metodologia.tex, Mapas y escenarios (cortes de dificultad)",
              "sec:mediciones": "metodologia.tex, Mediciones (\\falta pendientes)",
              "sec:resultados": "Párrafo de entrada", "par:vectoriales": "Párrafo «Efecto de las instrucciones vectoriales»"}

    def __init__(self):
        self.bloques = {}

    def add(self, etiqueta, texto):
        self.bloques.setdefault(etiqueta, []).append(texto)

    def escribir(self, ruta):
        etiquetas = [e for e in self.ORDEN if e in self.bloques] + [e for e in self.bloques if e not in self.ORDEN]
        partes = ["# Cifras del informe\n",
                  "Generado por analisis-informe.py. Formato chileno, tiempos en ms salvo que se indique, "
                  "IC 95 % = semiancho (1,96·s/√N), 1 KB = 1.024 B.\n"]
        for e in etiquetas:
            partes.append(f"\n## {e}" + (f" ({self.TITULO[e]})" if e in self.TITULO else "") + "\n")
            partes.append("\n\n".join(self.bloques[e]) + "\n")
        Path(ruta).write_text("\n".join(partes), encoding="utf-8")
        print(f"guardado {ruta}")


# ----------------------------------------------------------------------------------------------
# Estadística básica
# ----------------------------------------------------------------------------------------------
def ic95(x):
    # semiancho del IC 95 % de la media: 1,96 * s / sqrt(N)
    x = np.asarray(x, dtype=float)
    return Z * x.std(ddof=1) / np.sqrt(len(x))


def fraccion_delta(o, t):
    # p = media(o) / media(t), con el IC del método delta (ecuación eq:delta): residuos r_i = o_i - p * t_i
    o, t = np.asarray(o, dtype=float), np.asarray(t, dtype=float)
    p = o.mean() / t.mean()
    r = o - p * t
    return p, Z * r.std(ddof=1) / (np.sqrt(len(o)) * t.mean())


def mediana(x):
    x = np.asarray(x, dtype=float)
    x = x[~np.isnan(x)]
    return float(np.median(x)) if len(x) else float("nan")


# ----------------------------------------------------------------------------------------------
# Carga de datos
# ----------------------------------------------------------------------------------------------
def leer_scen(coleccion, nombre_tsv):
    """Bucket, costo y coordenadas de un .scen. El escenario es la línea contando desde 0 sin 'version 1'."""
    ruta = SCEN / coleccion / nombre_tsv.removesuffix(".tsv")
    filas = [l.split() for l in ruta.read_text().splitlines()[1:] if l.strip()]
    a = np.array(filas, dtype=object)
    return (a[:, 0].astype(float), a[:, 8].astype(float),
            a[:, [4, 5, 6, 7]].astype(float))


class Datos:
    """Todo lo que usan las subsecciones. Los arreglos por estructura tienen largo N (un lugar por escenario
    del .scen, en orden colección/mapa/escenario), así que comparar estructuras es comparar posiciones."""

    def __init__(self, ruta_unicas, usar_unicas=True):
        self.cargar_escenarios_y_cronometrada()
        self.cargar_unicas(ruta_unicas if usar_unicas else None)
        self.preparar_niveles()

    # --- escenarios y pasada cronometrada ---
    def cargar_escenarios_y_cronometrada(self):
        archivos = {s: sorted((p.parent.name, p.name.removesuffix(".gz")) for p in tsvs(CRONOMETRADA / s)
                              if p.parent.name in COLECCIONES) for s in ESTRUCTURAS}
        claves = archivos[BASE]
        for s in ESTRUCTURAS:
            if archivos[s] != claves:
                sys.exit(f"cronometrada: {s} no tiene los mismos mapas que {BASE}")
        buckets, costos, coords, col, mapa = [], [], [], [], []
        self.offset, self.n_scen = {}, {}
        n = 0
        for k, (c, f) in enumerate(claves):
            b, cost, xy = leer_scen(c, f)
            self.offset[(c, f)] = n
            self.n_scen[(c, f)] = len(b)
            n += len(b)
            buckets.append(b); costos.append(cost); coords.append(xy)
            col.append(np.full(len(b), COLECCIONES.index(c), dtype=np.int8))
            mapa.append(np.full(len(b), k, dtype=np.int16))
        self.N = n
        self.claves = claves
        self.bucket = np.concatenate(buckets)
        self.costo = np.concatenate(costos)
        self.coords = np.concatenate(coords)       # start_x, start_y, goal_x, goal_y del .scen
        self.col = np.concatenate(col)             # 0 = DragonAges, 1 = Starcraft
        self.mapa = np.concatenate(mapa)           # índice de claves
        self.mapas = {s_: m for m, s_ in enumerate([f for _, f in claves])}  # solo informativo
        self.mask = {GENERAL: np.ones(n, bool)}
        for i, c in enumerate(COLECCIONES):
            self.mask[c] = self.col == i

        self.cron = {}
        for s in ESTRUCTURAS:
            df, dup, malas = self.leer_arbol(CRONOMETRADA, s, COLS_CRONO)
            if dup or malas:
                sys.exit(f"cronometrada/{s}: {dup} duplicadas y {malas} filas incompletas (se esperaba 0)")
            if not df["presente"].all():
                sys.exit(f"cronometrada/{s}: faltan {(~df['presente']).sum()} búsquedas (se esperaba completa)")
            t = df["execution_time"].to_numpy()
            n_int = df["open_intervals"].to_numpy()
            clk = df["clock_overhead_ns"].to_numpy()
            self.cron[s] = {
                "exp": df["expansions"].to_numpy(), "tot": t, "n_int": n_int, "clk": clk,
                "tot_corr": t - 2 * n_int * clk,                              # tiempo total corregido
                "t_open": df["open_timer_ns"].to_numpy() - n_int * clk,       # ecuación eq:tiempo-open
            }
            print(f"cronometrada/{s}: {len(df):,} búsquedas")
        # razones de tiempo contra BinaryHeap, NaN donde BinaryHeap tardó menos de 50 µs (corregido)
        base_c = self.cron[BASE]["tot_corr"]
        self.filtro_tiempo = base_c >= UMBRAL_NS
        self.razon_t, self.razon_t_sin = {}, {}
        for s in ESTRUCTURAS:
            self.razon_t[s] = np.where(self.filtro_tiempo, self.cron[s]["tot_corr"] / np.where(self.filtro_tiempo, base_c, 1), np.nan)
            self.razon_t_sin[s] = np.where(self.filtro_tiempo, self.cron[s]["tot"] / np.where(self.filtro_tiempo, self.cron[BASE]["tot"], 1), np.nan)

    def leer_arbol(self, raiz, estructura, columnas):
        """Lee <raiz>/<estructura>/<colección>/<mapa>.tsv y devuelve un DataFrame de largo N con las columnas
        (NaN donde falta la búsqueda) y la columna 'presente'. Todo se lee como float64 y se descartan las filas
        con campos vacíos (una línea cortada a medias al detener la corrida). Si hay una búsqueda repetida
        se queda con la primera. Comprueba que start/goal coincidan con el .scen."""
        trozos = []
        malas = 0
        for p in tsvs(raiz / estructura):
            clave = (p.parent.name, p.name.removesuffix(".gz"))
            if p.parent.name not in COLECCIONES:
                continue
            if clave not in self.offset:
                sys.exit(f"{p}: el mapa no está en la pasada cronometrada")
            df = pd.read_csv(p, sep="\t", usecols=columnas, dtype=np.float64, na_values=[""])
            antes = len(df)
            df = df.dropna()
            malas += antes - len(df)
            esc = df["escenario"].to_numpy().astype(np.int64)
            if len(esc) and esc.max() >= self.n_scen[clave]:
                sys.exit(f"{p}: escenario {esc.max()} fuera del .scen ({self.n_scen[clave]} escenarios)")
            df.insert(0, "pos", self.offset[clave] + esc)
            trozos.append(df)
        if not trozos:
            return pd.DataFrame({"presente": np.zeros(self.N, bool)}), 0, malas
        df = pd.concat(trozos, ignore_index=True)
        _, primera = np.unique(df["pos"].to_numpy(), return_index=True)
        dup = len(df) - len(primera)
        df = df.iloc[np.sort(primera)]
        pos = df["pos"].to_numpy()
        # start/goal tienen que ser los del .scen
        xy = df[["start_x", "start_y", "goal_x", "goal_y"]].to_numpy()
        malos = (xy != self.coords[pos]).any(axis=1)
        if malos.any():
            sys.exit(f"{raiz.name}/{estructura}: {malos.sum()} búsquedas con start/goal distintos del .scen")
        full = pd.DataFrame(np.nan, index=np.arange(self.N), columns=[c for c in columnas if c != "escenario"])
        full.iloc[pos] = df[full.columns].to_numpy()
        full["presente"] = False
        full.loc[pos, "presente"] = True
        return full, dup, malas

    # --- busquedas_unicas ---
    def cargar_unicas(self, ruta):
        self.uni = None
        self.completa = None
        if ruta is None:
            return
        ruta = Path(ruta)
        self.ruta_unicas = ruta
        self.uni = {}
        self.uni_info = {}
        for s in ESTRUCTURAS:
            df, dup, malas = self.leer_arbol_unicas(ruta, s)
            self.uni[s] = {c: df[c].to_numpy() for c in df.columns}
            self.uni_info[s] = (dup, malas)
            print(f"busquedas_unicas/{s}: {int(df['presente'].sum()):,} búsquedas ({dup} repetidas, {malas} incompletas)")
        self.completa = np.logical_and.reduce([self.uni[s]["presente"] for s in ESTRUCTURAS])
        # los bytes del BinaryHeap en su máximo dan el tamaño de la open (ver el comentario de arriba)
        peak = self.uni[BASE]["open_peak_bytes"]
        self.nodos_bh = (peak - BH_BYTES_STRUCT) / BH_BYTES_NODO

    def leer_arbol_unicas(self, ruta, s):
        return self.leer_arbol(ruta, s, COLS_UNICAS)

    # --- dificultad ---
    def preparar_niveles(self):
        """Terciles del bucket del .scen, contando una vez cada escenario, por separado en cada análisis.
        Un bucket igual a un corte pasa al nivel de arriba (como pd.cut con right=False):
        nivel = cuántos cortes son <= bucket."""
        self.cortes, self.nivel = {}, {}
        for sc in SCOPES:
            m = self.mask[sc]
            cortes = np.quantile(self.bucket[m], [1 / 3, 2 / 3])
            nivel = np.searchsorted(cortes, self.bucket, side="right").astype(np.int8)
            nivel[~m] = -1
            self.cortes[sc], self.nivel[sc] = cortes, nivel

    def info_niveles(self, sc):
        """Por nivel: cortes, rango de bucket y de costo óptimo, búsquedas y mapas (cuenta de escenarios)."""
        filas = []
        for k, nombre in enumerate(NIVELES):
            m = self.nivel[sc] == k
            filas.append({"nivel": nombre, "busquedas": int(m.sum()), "mapas": len(np.unique(self.mapa[m])),
                          "bucket_min": self.bucket[m].min(), "bucket_max": self.bucket[m].max(),
                          "costo_min": self.costo[m].min(), "costo_max": self.costo[m].max()})
        return pd.DataFrame(filas)


# ----------------------------------------------------------------------------------------------
# Utilidades de las secciones
# ----------------------------------------------------------------------------------------------
def carpeta(out, sc):
    p = out / sc
    p.mkdir(parents=True, exist_ok=True)
    return p


def etiqueta_scope(sc):
    return "General" if sc == GENERAL else NOMBRE_COLECCION[sc]


def tabla_niveles_md(D, sc):
    info = D.info_niveles(sc)
    filas = [[r.nivel, f"{f_cut(r.bucket_min)}–{f_cut(r.bucket_max)}", f"{fmt_number(r.costo_min, 2)}–{fmt_number(r.costo_max, 2)}",
              f_int(r.busquedas), f_int(r.mapas)] for r in info.itertuples()]
    return tabla_md(["Nivel", "Bucket (mín–máx)", "Costo óptimo (mín–máx)", "Búsquedas por estructura", "Mapas"], filas)


def posiciones(mask):
    return np.flatnonzero(mask)


# ----------------------------------------------------------------------------------------------
# 4.1 Validación
# ----------------------------------------------------------------------------------------------
def validacion(D, out, cif):
    print("\n=== 4.1 Validación ===")
    filas_scope, filas_est = [], []
    md_filas = []
    for sc in SCOPES:
        m = D.mask[sc]
        n = int(m.sum())
        n_mapas = len(np.unique(D.mapa[m]))
        exp_bh = D.cron[BASE]["exp"]
        # en cronometrada están las 6 estructuras completas: comparar expansiones con BinaryHeap
        ig_crono = np.logical_and.reduce([D.cron[s]["exp"] == exp_bh for s in OTRAS])
        fila = {"analisis": etiqueta_scope(sc), "mapas": n_mapas, "busquedas_cronometrada_por_estructura": n,
                "expansiones_mediana": float(np.median(exp_bh[m])),
                "iguales_a_base_cronometrada_pct": ig_crono[m].mean() * 100,
                "iguales_a_base_cronometrada_distintas": int((~ig_crono[m]).sum())}
        lineas = []
        if D.uni is not None:
            comp = D.completa & m
            n_comp = int(comp.sum())
            u_bh = D.uni[BASE]
            ig_uni = np.logical_and.reduce([D.uni[s]["expansions"] == u_bh["expansions"] for s in OTRAS])
            ig_costo = np.logical_and.reduce([np.abs(D.uni[s]["actual_distance"] - u_bh["actual_distance"]) <= TOL_OPTIMA for s in OTRAS])
            entre = np.logical_and.reduce([D.uni[s]["expansions"] == D.cron[s]["exp"] for s in ESTRUCTURAS])
            opt_tot, pres_tot, err_max = 0, 0, 0.0
            exp_dist_scen = 0.0
            for s in ESTRUCTURAS:
                u = D.uni[s]
                pres = u["presente"] & m
                err = np.abs(u["actual_distance"] - u["expected_distance"])
                opt = pres & (err <= TOL_OPTIMA)
                opt_tot += int(opt.sum()); pres_tot += int(pres.sum())
                emax = float(np.nanmax(np.where(pres, err, np.nan))) if pres.any() else float("nan")
                err_max = max(err_max, emax)
                # el costo esperado del tsv debe ser el del .scen
                exp_dist_scen = max(exp_dist_scen, float(np.nanmax(np.where(pres, np.abs(u["expected_distance"] - D.costo), np.nan))))
                filas_est.append({"analisis": etiqueta_scope(sc), "estructura": NOMBRE[s],
                                  "busquedas_cronometrada": n, "busquedas_unicas": int(pres.sum()),
                                  "faltantes_unicas": n - int(pres.sum()),
                                  "optimas_pct": opt.sum() / max(pres.sum(), 1) * 100, "error_max": emax,
                                  "iguales_cronometrada_vs_unicas_pct": float(
                                      (u["expansions"][pres] == D.cron[s]["exp"][pres]).mean() * 100)})
            fila.update({
                "busquedas_completas_6": n_comp, "faltantes_alguna_estructura": n - n_comp,
                "optimas_pct": opt_tot / max(pres_tot, 1) * 100, "error_max": err_max,
                "iguales_a_base_unicas_pct": ig_uni[comp].mean() * 100 if n_comp else float("nan"),
                "iguales_a_base_unicas_distintas": int((~ig_uni[comp]).sum()),
                "mismo_costo_que_base_unicas_pct": ig_costo[comp].mean() * 100 if n_comp else float("nan"),
                "iguales_entre_corridas_pct": entre[comp].mean() * 100 if n_comp else float("nan"),
                "iguales_entre_corridas_distintas": int((~entre[comp]).sum()),
                "max_dif_expected_vs_scen": exp_dist_scen})
        filas_scope.append(fila)
        md_filas.append((sc, fila))
        if sc != GENERAL or True:
            pass
    # escenarios con costo óptimo 0 en los .scen (columna 9 = costo; se cuenta una vez cada escenario)
    cz = [{"analisis": etiqueta_scope(sc), "escenarios": int(D.mask[sc].sum()),
           "costo_optimo_0": int((D.costo[D.mask[sc]] == 0).sum()),
           "costo_optimo_menor_tol": int((D.costo[D.mask[sc]] < TOL_OPTIMA).sum()),
           "start_igual_goal": int((D.coords[D.mask[sc]][:, :2] == D.coords[D.mask[sc]][:, 2:]).all(axis=1).sum())}
          for sc in [COLECCIONES[0], COLECCIONES[1], GENERAL]]
    pd.DataFrame(cz).to_csv(carpeta(out, GENERAL) / "escenarios_costo_cero.csv", index=False)
    cif.add("sec:res-validacion", "- Escenarios con costo óptimo 0 en los .scen: " +
            "; ".join(f"{c['analisis']} {f_int(c['costo_optimo_0'])} (de {f_int(c['escenarios'])}; start = goal en {f_int(c['start_igual_goal'])})" for c in cz) + ".")
    df_scope = pd.DataFrame(filas_scope)
    df_scope.to_csv(carpeta(out, GENERAL) / "validacion.csv", index=False)
    if filas_est:
        df_est = pd.DataFrame(filas_est)
        for sc in SCOPES:
            df_est[df_est["analisis"] == etiqueta_scope(sc)].to_csv(carpeta(out, sc) / "validacion_por_estructura.csv", index=False)
    for sc, f in zip(SCOPES, filas_scope):
        df_scope[df_scope["analisis"] == etiqueta_scope(sc)].to_csv(carpeta(out, sc) / "validacion.csv", index=False)

    # --- cifras ---
    cabeceras = ["Colección", "Mapas", "Búsquedas por estructura (cronometrada)", "Expansiones (mediana)",
                 "Óptimas (%)", "Iguales a BinaryHeap (%) [cronometrada]", "Iguales a BinaryHeap (%) [únicas]",
                 "Iguales entre corridas (%)"]
    filas = []
    orden = [COLECCIONES[0], COLECCIONES[1], GENERAL]
    por_sc = dict(zip(SCOPES, filas_scope))
    for sc in orden:
        f = por_sc[sc]
        nom = "Total" if sc == GENERAL else NOMBRE_COLECCION[sc]
        filas.append([nom, f_int(f["mapas"]), f_int(f["busquedas_cronometrada_por_estructura"]),
                      fmt_number(f["expansiones_mediana"], 0) if f["expansiones_mediana"] == int(f["expansiones_mediana"]) else fmt_number(f["expansiones_mediana"], 1),
                      f_pct(f["optimas_pct"]) if "optimas_pct" in f else "n/d",
                      f_pct(f["iguales_a_base_cronometrada_pct"]),
                      f_pct(f["iguales_a_base_unicas_pct"]) if "iguales_a_base_unicas_pct" in f else "n/d",
                      f_pct(f["iguales_entre_corridas_pct"]) if "iguales_entre_corridas_pct" in f else "n/d"])
    cif.add("tab:res-validacion", tabla_md(cabeceras, filas))
    t = por_sc[GENERAL]
    txt = [f"- Mapas: {f_int(t['mapas'])}. Búsquedas por estructura en la cronometrada: {f_int(t['busquedas_cronometrada_por_estructura'])} "
           f"({f_int(por_sc['DragonAges']['busquedas_cronometrada_por_estructura'])} DragonAges, "
           f"{f_int(por_sc['Starcraft']['busquedas_cronometrada_por_estructura'])} StarCraft)."]
    txt.append(f"- Cronometrada: búsquedas con expansiones distintas a BinaryHeap en alguna de las otras 5: "
               f"{f_int(t['iguales_a_base_cronometrada_distintas'])}.")
    if D.uni is not None:
        txt.append(f"- Error máximo contra el costo del .scen (|actual − expected|, las 6 estructuras): {fmt_number(t['error_max'], 10).rstrip('0').rstrip(',') if t['error_max'] > 0 else '0'} (unidades de costo). "
                   f"Óptimas (todas las estructuras juntas): {f_pct(t['optimas_pct'])} %.")
        txt.append(f"- Mayor diferencia entre expected_distance de los TSV y el costo del .scen: {fmt_number(t['max_dif_expected_vs_scen'], 10)}.")
        txt.append(f"- Búsquedas completas en las 6 estructuras (busquedas_unicas): {f_int(t['busquedas_completas_6'])} de "
                   f"{f_int(t['busquedas_cronometrada_por_estructura'])}; con alguna estructura faltante: {f_int(t['faltantes_alguna_estructura'])}.")
        txt.append(f"- busquedas_unicas, de esas completas: con expansiones distintas a BinaryHeap en alguna otra: "
                   f"{f_int(t['iguales_a_base_unicas_distintas'])}; con costo distinto al de BinaryHeap (tol. 1e-6): "
                   f"{f_pct(100 - t['mismo_costo_que_base_unicas_pct'])} %.")
        txt.append(f"- Entre corridas (cronometrada vs busquedas_unicas): búsquedas con expansiones distintas en alguna de las 6: "
                   f"{f_int(t['iguales_entre_corridas_distintas'])}.")
        pe = df_est[df_est["analisis"] == "General"]
        txt.append("- Por estructura (General): búsquedas en busquedas_unicas / faltantes / óptimas %:\n\n" +
                   tabla_md(["Estructura", "Únicas", "Faltantes", "Óptimas (%)", "Error máx", "Iguales crono vs únicas (%)"],
                            [[r.estructura, f_int(r.busquedas_unicas), f_int(r.faltantes_unicas), f_pct(r.optimas_pct),
                              fmt_number(r.error_max, 10), f_pct(r.iguales_cronometrada_vs_unicas_pct)] for r in pe.itertuples()]))
        # faltantes.tsv (estructura, coleccion, mapa, escenario) y resumen.tsv (faltantes por estructura y colección):
        # se comparan con lo que cuenta este script, que tiene que coincidir
        falt = Path(D.ruta_unicas) / "faltantes.tsv"
        resu = Path(D.ruta_unicas) / "resumen.tsv"
        if falt.exists():
            ft = pd.read_csv(falt, sep="\t")
            lista = set(zip(ft.estructura, ft.coleccion, ft.mapa, ft.escenario))
            propios = set()
            for s in ESTRUCTURAS:
                for pos in np.flatnonzero(~D.uni[s]["presente"]):
                    c, f = D.claves[D.mapa[pos]]
                    propios.add((s, c, f.removesuffix(".tsv"), int(pos - D.offset[(c, f)])))
            txt.append(f"- faltantes.tsv: {f_int(len(ft))} filas (una por pareja estructura-escenario); el script encuentra {f_int(len(propios))} parejas ausentes; "
                       f"coinciden exactamente: {'sí' if lista == propios else 'NO'}. Escenarios distintos con alguna estructura ausente: {f_int(t['faltantes_alguna_estructura'])}.")
        if resu.exists():
            rs = pd.read_csv(resu, sep="\t")
            txt.append("- Faltantes por estructura y colección (resumen.tsv):\n\n" +
                       tabla_md(["Estructura", "Colección", "Faltantes"], [[r.estructura, NOMBRE_COLECCION.get(r.coleccion, r.coleccion), f_int(r.faltantes)] for r in rs.itertuples()]) +
                       f"\n\nTotal: {f_int(rs.faltantes.sum())} búsquedas faltantes (entre {f_int(rs.faltantes.min())} y {f_int(rs.faltantes.max())} por estructura y colección); "
                       f"DragonAges {f_int(rs[rs.coleccion == 'DragonAges'].faltantes.sum())}, StarCraft {f_int(rs[rs.coleccion == 'Starcraft'].faltantes.sum())}.")
            cif.add("sec:mediciones", f"- Escenarios faltantes (\\falta «escenarios faltantes completados»): {f_int(rs.faltantes.sum())} búsquedas faltantes en busquedas_unicas "
                    f"(entre {f_int(rs.faltantes.min())} y {f_int(rs.faltantes.max())} por estructura y colección; cada una en una sola estructura), "
                    f"{f_int(t['faltantes_alguna_estructura'])} escenarios incompletos; completas en las 6 estructuras: {f_int(t['busquedas_completas_6'])}.")
    cif.add("sec:res-validacion", "\n".join(txt))


# ----------------------------------------------------------------------------------------------
# 4.2 Tiempo total
# ----------------------------------------------------------------------------------------------
def tabla_tiempo(D, sc):
    """Una fila por estructura: media, IC, mediana, cociente mediano y % más lentas, en el análisis sc."""
    m = D.mask[sc]
    filas = []
    for s in ESTRUCTURAS:
        t = D.cron[s]["tot_corr"][m]
        t_sin = D.cron[s]["tot"][m]
        r = D.razon_t[s][m]
        r = r[~np.isnan(r)]
        fila = {"estructura": NOMBRE[s], "N": int(m.sum()), "media_ms": t.mean() / 1e6, "ic95_ms": ic95(t) / 1e6,
                "mediana_ms": np.median(t) / 1e6, "media_sin_corregir_ms": t_sin.mean() / 1e6,
                "ic95_sin_corregir_ms": ic95(t_sin) / 1e6, "mediana_sin_corregir_ms": np.median(t_sin) / 1e6,
                "N_cociente": len(r)}
        if s == BASE:
            fila.update({"cociente_mediano": 1.0, "cociente_mediano_sin_corregir": 1.0,
                         "pct_mas_lentas": np.nan, "pct_mas_rapidas": np.nan, "pct_iguales": np.nan})
        else:
            fila.update({"cociente_mediano": float(np.median(r)),
                         "cociente_mediano_sin_corregir": mediana(D.razon_t_sin[s][m]),
                         "pct_mas_lentas": (r > 1).mean() * 100, "pct_mas_rapidas": (r < 1).mean() * 100,
                         "pct_iguales": (r == 1).mean() * 100})
        filas.append(fila)
    return pd.DataFrame(filas)


def tiempo_por_nivel(D, sc):
    """(nivel, estructura): mediana de ms, cociente mediano y cuántas búsquedas entran a cada uno."""
    filas = []
    for k, nombre in enumerate(NIVELES):
        m = D.nivel[sc] == k
        for s in ESTRUCTURAS:
            filas.append({"nivel": nombre, "estructura": NOMBRE[s], "busquedas": int(m.sum()),
                          "tiempo_ms_mediana": float(np.median(D.cron[s]["tot_corr"][m])) / 1e6,
                          "cociente_mediano": 1.0 if s == BASE else mediana(D.razon_t[s][m]),
                          "busquedas_con_cociente": int((~np.isnan(D.razon_t[s][m])).sum())})
    return pd.DataFrame(filas)


def tiempo_por_open(D, sc=GENERAL):
    """Mediana del cociente de tiempo según el máximo de nodos de la open de BinaryHeap, redondeado a potencia de 2.
    Solo busquedas donde BinaryHeap está en busquedas_unicas (ahí está su open_peak_bytes).
    sc restringe a una colección (en General la máscara es todo y el resultado no cambia)."""
    nodos = np.where(D.mask[sc], D.nodos_bh, np.nan)
    ok = ~np.isnan(nodos)
    redondeo = 2 ** np.ceil(np.log2(np.where(ok, nodos, 1)))
    exacto = (redondeo[ok] == nodos[ok]).mean() * 100
    tramo = np.where(ok, np.maximum(redondeo, OPEN_MIN_TRAMO), np.nan)
    tramos, cuentas = np.unique(tramo[ok], return_counts=True)
    bins = [(b, n) for b, n in zip(tramos, cuentas) if n >= MIN_POR_TRAMO]
    filas = []
    for b, n in bins:
        m = tramo == b
        fila = {"max_nodos_open_redondeado": int(b), "busquedas": int(n), "busquedas_con_cociente": int((m & ~np.isnan(D.razon_t[OTRAS[0]])).sum())}
        for s in OTRAS:
            fila[NOMBRE[s]] = mediana(D.razon_t[s][m])
        filas.append(fila)
    return pd.DataFrame(filas), exacto


def tiempo_total(D, out, cif):
    print("\n=== 4.2 Tiempo total ===")
    tablas = {}
    for sc in SCOPES:
        t = tabla_tiempo(D, sc)
        tablas[sc] = t
        t.to_csv(carpeta(out, sc) / "tiempo_total.csv", index=False)
        tiempo_por_nivel(D, sc).to_csv(carpeta(out, sc) / "tiempo_por_dificultad.csv", index=False)
        D.info_niveles(sc).to_csv(carpeta(out, sc) / "niveles_dificultad.csv", index=False)

    # --- tab:res-tiempo-total (General) ---
    t = tablas[GENERAL]
    filas = [[r.estructura, f_ms(r.media_ms), f_ms(r.ic95_ms), f_ms(r.mediana_ms),
              "1" if r.estructura == NOMBRE[BASE] else f_ratio(r.cociente_mediano),
              "---" if r.estructura == NOMBRE[BASE] else f_pct(r.pct_mas_lentas)] for r in t.itertuples()]
    n_r = int(t["N_cociente"].iloc[0])
    txt = [tabla_md(["Estructura", "Media (ms)", "IC 95 % (ms)", "Mediana (ms)", "Cociente mediano", "Búsquedas más lentas que BinaryHeap (%)"], filas),
           f"N = {f_int(t['N'].iloc[0])} búsquedas por estructura. Búsquedas con BinaryHeap >= 50 µs (corregido), que entran al cociente: "
           f"{f_int(n_r)} ({f_pct(n_r / t['N'].iloc[0] * 100)} %).",
           "Sin corregir (para referencia):\n\n" + tabla_md(["Estructura", "Media (ms)", "IC 95 % (ms)", "Mediana (ms)", "Cociente mediano"],
                [[r.estructura, f_ms(r.media_sin_corregir_ms), f_ms(r.ic95_sin_corregir_ms), f_ms(r.mediana_sin_corregir_ms),
                  f_ratio(r.cociente_mediano_sin_corregir)] for r in t.itertuples()])]
    cif.add("tab:res-tiempo-total", "\n\n".join(txt))
    o = t[t["estructura"] != NOMBRE[BASE]]
    mejor = o.loc[o["cociente_mediano"].idxmin()]
    peor = o.loc[o["cociente_mediano"].idxmax()]
    menor_media = t.loc[t["media_ms"].idxmin()]
    cif.add("sec:res-tiempo-general",
            f"- Menor cociente mediano: {mejor.estructura}, {f_ratio(mejor.cociente_mediano)}; más rápida que BinaryHeap en "
            f"{f_pct(mejor.pct_mas_rapidas)} % de las búsquedas (más lenta en {f_pct(mejor.pct_mas_lentas)} %, igual en {f_pct(mejor.pct_iguales)} %).\n"
            f"- Más lenta (mayor cociente mediano): {peor.estructura}, {f_ratio(peor.cociente_mediano)}; más lenta que BinaryHeap en "
            f"{f_pct(peor.pct_mas_lentas)} % de las búsquedas.\n"
            f"- Menor tiempo medio: {menor_media.estructura}, {f_ms(menor_media.media_ms)} ms (BinaryHeap {f_ms(t.media_ms.iloc[0])} ms).\n"
            f"- Orden por cociente mediano (de menor a mayor): " + " < ".join(f"{r.estructura} ({fmt_number(r.cociente_mediano, 4)})" for r in o.sort_values("cociente_mediano").itertuples()) + ".")

    # --- tab:res-tiempo-coleccion ---
    da, sw = tablas["DragonAges"], tablas["Starcraft"]
    filas = []
    for a, b in zip(da.itertuples(), sw.itertuples()):
        base = a.estructura == NOMBRE[BASE]
        filas.append([a.estructura, f_ms(a.media_ms), "1" if base else f_ratio(a.cociente_mediano),
                      f_ms(b.media_ms), "1" if base else f_ratio(b.cociente_mediano)])
    def orden(t, col):
        # con el valor a 4 decimales: varios cocientes empatan a 3 decimales
        return " < ".join(f"{r.estructura} ({fmt_number(getattr(r, col), 4)})" for r in t.sort_values(col).itertuples())
    o_da, o_sw = orden(da[da.estructura != NOMBRE[BASE]], "cociente_mediano"), orden(sw[sw.estructura != NOMBRE[BASE]], "cociente_mediano")
    om_da, om_sw = orden(da, "media_ms"), orden(sw, "media_ms")
    mx = []
    for sc_ in SCOPES:
        tt = tablas[sc_]
        tt = tt[tt.estructura != NOMBRE[BASE]]
        r_ = tt.loc[tt.cociente_mediano.idxmax()]
        mx.append({"analisis": etiqueta_scope(sc_), "estructura": r_.estructura, "cociente_mediano": r_.cociente_mediano})
    mx = pd.DataFrame(mx)
    mx.to_csv(carpeta(out, GENERAL) / "tiempo_mayor_cociente.csv", index=False)
    cif.add("sec:res-tiempo-coleccion", "- Estructura con el mayor cociente mediano (la más lenta) por análisis: " +
            "; ".join(f"{r.analisis}: {r.estructura} ({fmt_number(r.cociente_mediano, 4)})" for r in mx.itertuples()) + ".")
    cif.add("tab:res-tiempo-coleccion",
            tabla_md(["Estructura", "DragonAges media (ms)", "DragonAges cociente mediano", "StarCraft media (ms)", "StarCraft cociente mediano"], filas) +
            f"\n\nN por estructura: DragonAges {f_int(da.N.iloc[0])}; StarCraft {f_int(sw.N.iloc[0])}. "
            f"Con cociente: DragonAges {f_int(da.N_cociente.iloc[0])}, StarCraft {f_int(sw.N_cociente.iloc[0])}.")
    cif.add("sec:res-tiempo-coleccion",
            f"- Orden por cociente mediano (menor a mayor, sin BinaryHeap): DragonAges: {o_da}. StarCraft: {o_sw}. "
            f"{'Mismo orden.' if o_da == o_sw else 'El orden cambia.'}\n"
            f"- Orden por tiempo medio: DragonAges: {om_da}. StarCraft: {om_sw}. {'Mismo orden.' if om_da == om_sw else 'El orden cambia.'}")

    # --- tab:res-tiempo-dificultad (General) ---
    info = D.info_niveles(GENERAL)
    pn = tiempo_por_nivel(D, GENERAL)
    cuts = D.cortes[GENERAL]
    filas = [["Costo óptimo"] + [f"{fmt_number(r.costo_min, 2)}–{fmt_number(r.costo_max, 2)}" for r in info.itertuples()],
             ["Búsquedas por estructura"] + [f_int(r.busquedas) for r in info.itertuples()]]
    for s in OTRAS:
        sub = pn[pn.estructura == NOMBRE[s]]
        filas.append([NOMBRE[s]] + [f_ratio(v) for v in sub.cociente_mediano])
    cif.add("tab:res-tiempo-dificultad",
            f"Cortes del bucket (General): {f_cut(cuts[0])} y {f_cut(cuts[1])}.\n\n" +
            tabla_md(["", *NIVELES], filas) +
            "\n\nBúsquedas con cociente por nivel: " + ", ".join(f"{n}: {f_int(v)}" for n, v in zip(NIVELES, pn[pn.estructura == NOMBRE[OTRAS[0]]].busquedas_con_cociente)) +
            "\n\nMediana del tiempo total corregido (ms) por nivel:\n" +
            tabla_md(["Estructura", *NIVELES], [[NOMBRE[s]] + [f_ms(v) for v in pn[pn.estructura == NOMBRE[s]].tiempo_ms_mediana] for s in ESTRUCTURAS]))
    cif.add("sec:res-tiempo-dificultad",
            "Cociente mediano de fácil a difícil por estructura: " +
            "; ".join(f"{NOMBRE[s]} {' → '.join(f_ratio(v) for v in pn[pn.estructura == NOMBRE[s]].cociente_mediano)}" for s in OTRAS))

    # --- figuras (solo General) ---
    g = carpeta(out, GENERAL)
    plot_dificultad(D, GENERAL, "tiempo_ms", g / "tiempo_por_dificultad.png")
    if D.uni is not None:
        tab_open, exacto = tiempo_por_open(D)
        tab_open.to_csv(g / "tiempo_por_open.csv", index=False)
        plot_por_open(D, tab_open, g / "tiempo_por_open.png")
        filas = [[f_int(r.max_nodos_open_redondeado), f_int(r.busquedas), f_int(r.busquedas_con_cociente)] +
                 [f_ratio(getattr(r, NOMBRE[s])) for s in OTRAS] for r in tab_open.itertuples()]
        cif.add("fig:res-tiempo-tamano-open",
                f"Tamaño = (open_peak_bytes de BinaryHeap − 32) / 64, redondeado hacia arriba a potencia de 2; "
                f"{f_pct(exacto)} % de las búsquedas ya era potencia de 2 exacta. Tramo mínimo ≤{OPEN_MIN_TRAMO}; "
                f"se dibujan tramos con al menos {MIN_POR_TRAMO} búsquedas. Cociente mediano de tiempo por tamaño:\n\n" +
                tabla_md(["Máx. nodos en la open", "Búsquedas", "Con cociente", *[NOMBRE[s] for s in OTRAS]], filas))
        # primer tamaño donde cada estructura cruza 1
        cruces = []
        for s in OTRAS:
            v = tab_open[NOMBRE[s]].to_numpy()
            signos = np.sign(v - 1)
            cambia = [int(tab_open.max_nodos_open_redondeado.iloc[i]) for i in range(1, len(v)) if signos[i] != signos[i - 1]]
            cruces.append(f"{NOMBRE[s]}: " + (f"cruza 1× al llegar a {', '.join(f_int(c) for c in cambia)} nodos" if cambia else
                          ("siempre bajo 1×" if (v < 1).all() else "siempre sobre 1×" if (v > 1).all() else "sin patrón claro")))
        cif.add("fig:res-tiempo-tamano-open", "- " + "\n- ".join(cruces))
        # % acumulado de búsquedas por tramo (todas las que tienen BinaryHeap en busquedas_unicas, incluidos los tramos
        # con menos de 50 búsquedas que no se dibujan) y tramo donde cae la mediana
        nod = D.nodos_bh[~np.isnan(D.nodos_bh)]
        tr = np.maximum(2 ** np.ceil(np.log2(nod)), OPEN_MIN_TRAMO)
        tv, cn = np.unique(tr, return_counts=True)
        ac = pd.DataFrame({"max_nodos_open_redondeado": tv.astype(int), "busquedas": cn,
                           "pct": cn / cn.sum() * 100, "pct_acumulado": np.cumsum(cn) / cn.sum() * 100})
        ac.to_csv(g / "tiempo_por_open_acumulado.csv", index=False)
        tmed = int(ac.max_nodos_open_redondeado[ac.pct_acumulado >= 50].iloc[0])
        cif.add("fig:res-tiempo-tamano-open",
                f"Búsquedas por tramo de tamaño y % acumulado (base: {f_int(cn.sum())} búsquedas con BinaryHeap en busquedas_unicas; "
                f"incluye tramos con menos de {MIN_POR_TRAMO} búsquedas que no se dibujan):\n\n" +
                tabla_md(["Tramo (nodos, tope)", "Búsquedas", "%", "% acumulado"],
                         [[f_int(r.max_nodos_open_redondeado), f_int(r.busquedas), fmt_number(r.pct, 2), fmt_number(r.pct_acumulado, 2)] for r in ac.itertuples()]) +
                f"\n\nLa mediana del tamaño cae en el tramo de {f_int(tmed)} nodos (primer tramo con acumulado >= 50 %).")


def datos_global(D, sc, que):
    """Cocientes contra BinaryHeap por búsqueda, de las búsquedas del análisis sc (None si no hay datos)."""
    m = D.mask[sc]
    if que == "tiempo":
        return {s: D.razon_t[s][m & ~np.isnan(D.razon_t[s])] for s in OTRAS}
    if D.uni is None:
        return None
    peak_b = D.uni[BASE]["open_peak_bytes"]
    return {s: (D.uni[s]["open_peak_bytes"] / peak_b)[m & D.completa] for s in OTRAS}


def lims_global(D, sc, que):
    """Límites del eje x de las curvas acumuladas (cuantiles 0,5 % y 99,5 % de todas las estructuras juntas)."""
    todos = np.concatenate(list(datos_global(D, sc, que).values()))
    return np.quantile(todos, 0.005), np.quantile(todos, 0.995)


def plot_global(D, out_png, sc=GENERAL, titulo_fig=None, xlims=None):
    """Curvas acumuladas del cociente de tiempo y de memoria máxima (2 paneles).
    sc: análisis (General o una colección); xlims: {'tiempo': (lo, hi), 'memoria': (lo, hi)} para compartir
    el eje entre colecciones; titulo_fig: solo en los gráficos por colección."""
    fig, axes = plt.subplots(1, 2, figsize=(6.3, 6.0))
    paneles = [(axes[0], "tiempo", "Tiempo", "el tiempo"),
               (axes[1], "memoria", "Memoria", "la memoria máxima")]
    for ax, que, titulo, que_txt in paneles:
        datos = datos_global(D, sc, que)
        if datos is None:
            ax.set_visible(False)
            continue
        lo, hi = xlims[que] if xlims else lims_global(D, sc, que)
        ax.axvline(1, color=ESTILO[BASE][1], linewidth=1.2, zorder=1, label="BinaryHeap (referencia = 1×)")
        drawn = {}
        for s in OTRAS:
            v = datos[s]
            frac = np.linspace(0, 1, 2001)
            med = np.median(v)
            mas = (v > 1).mean() * 100
            texto = (f"{NOMBRE[s]}: mediana {fmt_number(med, 3 if abs(med - 1) < 0.01 else 2)}×\n"
                     f"{fmt_number(mas, 0 if mas >= 10 else 1)} % de las búsquedas sobre 1×")
            plot_series(ax, drawn, NOMBRE[s], np.quantile(v, frac), frac, ESTILO[s][1], texto,
                        lambda other, texto=texto: f"{texto}\n(igual a {other})", linea(s))
        ax.set_xlim(min(lo, 0.95), max(hi, 1.05))
        ax.set_ylim(0, 1)
        ax.set_title(titulo)
        ax.set_xlabel(f"Veces {que_txt} de BinaryHeap")
        ax.grid(axis="x")
        ax.yaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{fmt_number(v * 100)} %"))
        panel_legend(ax, ncol=1, baja=0.5)
    axes[0].set_ylabel("Porcentaje acumulado de búsquedas")
    fig.subplots_adjust(left=0.115, right=0.985, top=0.96, bottom=2.8 / 6.0, wspace=0.28)
    for ax in axes:
        if ax.get_visible():
            apply_ratio_format(ax, "x")
    titular(fig, titulo_fig)
    guardar(fig, out_png)


def valores_por_nivel(D, sc, tipo):
    """Medianas por nivel y estructura. tipo: 'tiempo_ms' o 'peak_kb'. Devuelve (valores, razones) como
    DataFrames nivel x estructura."""
    idx = pd.Index(NIVELES, name="nivel")
    vals = pd.DataFrame(index=idx, columns=ESTRUCTURAS, dtype=float)
    rats = pd.DataFrame(index=idx, columns=ESTRUCTURAS, dtype=float)
    for k, nombre in enumerate(NIVELES):
        m = D.nivel[sc] == k
        for s in ESTRUCTURAS:
            if tipo == "tiempo_ms":
                vals.loc[nombre, s] = np.median(D.cron[s]["tot_corr"][m]) / 1e6
                rats.loc[nombre, s] = mediana(D.razon_t[s][m])
            else:
                mm = m & D.completa
                vals.loc[nombre, s] = np.median(D.uni[s]["open_peak_bytes"][mm]) / KB
                rats.loc[nombre, s] = mediana((D.uni[s]["open_peak_bytes"] / D.uni[BASE]["open_peak_bytes"])[mm])
    return vals, rats


def plot_dificultad(D, sc, tipo, out_png, titulo=None, rats_ref=None):
    """Un panel por nivel con una barra por estructura. Arriba, la mediana por búsqueda (escala propia por
    panel); abajo, la mediana del cociente contra BinaryHeap (escala compartida, las barras salen de 1×).
    rats_ref: lista de tablas de cocientes (de varias colecciones) para fijar el mismo eje de cocientes en todas."""
    if tipo == "tiempo_ms":
        unidad, que = "Milisegundos por búsqueda", "el tiempo"
    else:
        unidad, que = "Kilobytes por búsqueda", "la memoria máxima"
    vals, rats = valores_por_nivel(D, sc, tipo)
    info = D.info_niveles(sc)
    names = ESTRUCTURAS
    fig, axes = plt.subplots(2, 3, figsize=(6.3, 6.6))
    for ax in axes[1, 1:]:
        ax.sharey(axes[1, 0])
    etiquetas_bot = []
    for col, row in enumerate(info.itertuples()):
        ax_top, ax_bot = axes[0, col], axes[1, col]
        x = np.arange(len(names))
        y = vals.loc[row.nivel, names].to_numpy(dtype=float)
        bars = ax_top.bar(x, y, width=0.72, color=[ESTILO[s][1] for s in names], edgecolor=INK["surface"], linewidth=1, zorder=2)
        add_hatches(bars, names)
        label_bars(ax_top, x, y, [fmt_value(v) for v in y])
        ax_top.set_ylim(0, np.nanmax(y) * 1.4)
        ax_top.set_xticks(x, [NOMBRE[s] for s in names], rotation=90)
        ax_top.set_title(row.nivel)
        x = np.arange(len(OTRAS))
        y = rats.loc[row.nivel, OTRAS].to_numpy(dtype=float)
        ax_bot.axhline(1, color=ESTILO[BASE][1], linewidth=1.2, zorder=3)
        bars = ax_bot.bar(x, y - 1, bottom=1, width=0.72, color=[ESTILO[s][1] for s in OTRAS], edgecolor=INK["surface"], linewidth=1, zorder=2)
        add_hatches(bars, OTRAS)
        etiquetas_bot.append((ax_bot, x, y, [fmt_number(v, 2) + "×" for v in y]))
        ax_bot.set_xticks(x, [NOMBRE[s] for s in OTRAS], rotation=90)
        ax_bot.set_title(f"{row.nivel}: relativo a BinaryHeap")
        if col > 0:
            ax_bot.tick_params(labelleft=False)
    axes[0, 0].set_ylabel(unidad)
    axes[1, 0].set_ylabel(f"Veces {que} de BinaryHeap" if tipo != "tiempo_ms" else "Veces el tiempo de BinaryHeap")
    todas = np.concatenate([r[OTRAS].to_numpy(dtype=float).ravel() for r in (rats_ref or [rats])])
    low, high = min(np.nanmin(todas), 1), max(np.nanmax(todas), 1)
    span = high - low
    # espacio para el número girado sobre (o bajo) la barra más extrema
    axes[1, 0].set_ylim(max(low - (0.45 if low < 1 else 0.06) * span, 0), high + (0.45 if high > 1 else 0.06) * span)
    fig.tight_layout(h_pad=1.2, w_pad=1.4)
    for ax in axes[0]:
        apply_tick_format(ax)
    apply_ratio_format(axes[1, 0])
    # los números de las barras de cocientes se ponen al final, cuando ya se conoce el alto real del panel
    y0, y1 = axes[1, 0].get_ylim()
    alto_in = axes[1, 0].get_window_extent().height / fig.dpi
    sitio = 0.40 * (y1 - y0) / alto_in   # lo que ocupa un número de 5 caracteres girado, en unidades del eje
    for a, xx, yy, tt in etiquetas_bot:
        label_bars(a, xx, yy, tt, baseline=1, minimo=y0, sitio=sitio)
    titular(fig, titulo)
    guardar(fig, out_png)


def plot_por_open(D, tabla, out_png, titulo=None, ylim=None):
    """Arriba, mediana del cociente de tiempo por tamaño de open; abajo, cuántas búsquedas hay de cada tamaño."""
    bins = tabla["max_nodos_open_redondeado"].to_numpy()
    x = np.arange(len(bins))
    etiquetas = [f"≤{fmt_number(b)}" if b == OPEN_MIN_TRAMO else fmt_number(b) for b in bins]
    fig, (ax, ax_n) = plt.subplots(2, 1, figsize=(6.3, 5.6), sharex=True, gridspec_kw={"height_ratios": [2.2, 1]})
    ax.axhline(1, color=ESTILO[BASE][1], linewidth=1.2, zorder=1, label="BinaryHeap (referencia = 1×)")
    drawn, ends = {}, []
    for s in OTRAS:
        y = tabla[NOMBRE[s]].to_numpy()
        plot_series(ax, drawn, NOMBRE[s], x, y, ESTILO[s][1], NOMBRE[s], lambda other, n=NOMBRE[s]: f"{n}\n(igual a {other})", linea(s))
        ax.plot(x, y, linestyle="none", marker="o", markersize=4.5, color=ESTILO[s][1],
                markeredgecolor=INK["surface"], markeredgewidth=1.2, zorder=4)
        ends.append((x[-1], y[-1], NOMBRE[s]))
    ax.set_title("Tiempo relativo a BinaryHeap")
    ax.set_ylabel("Veces el tiempo de BinaryHeap")
    keep_reference_visible(ax)
    if ylim:
        ax.set_ylim(*ylim)   # mismo eje de cocientes en las dos colecciones
    ax.set_xlim(-0.4, len(bins) - 1 + 0.9)
    ax.set_xticks(x, etiquetas)
    ax.tick_params(labelbottom=True)
    ax.set_xlabel("Máximo de nodos en la open de BinaryHeap")
    # la leyenda va bajo los dos paneles (figura entera), no entre ellos
    h_, l_ = ax.get_legend_handles_labels()
    fig.legend(h_, l_, loc="lower center", ncol=3, bbox_to_anchor=(0.5, 0.005), frameon=False, fontsize=9,
               labelcolor=INK["secondary"], handlelength=1.6, columnspacing=1.0)
    add_end_labels(ax, ends)
    ax_n.bar(x, tabla["busquedas"].to_numpy(), width=0.24, color=ESTILO[BASE][1])
    ax_n.set_title("Búsquedas por tamaño de open")
    ax_n.set_ylabel("Búsquedas")
    ax_n.yaxis.set_major_formatter(FuncFormatter(lambda v, _: fmt_number(v)))
    ax_n.set_xticks(x, etiquetas)
    ax_n.tick_params(labelbottom=True)
    ax_n.set_xlabel("Máximo de nodos en la open de BinaryHeap")
    fig.subplots_adjust(left=0.12, right=0.985, top=0.97, bottom=1.3 / 5.6, hspace=0.42)
    apply_ratio_format(ax)
    titular(fig, titulo)
    guardar(fig, out_png)


# ----------------------------------------------------------------------------------------------
# 4.3 Tiempo de la open
# ----------------------------------------------------------------------------------------------
def tabla_open(D, sc, mask=None):
    """Por estructura, en las búsquedas de `mask` (por defecto todo el análisis sc)."""
    m = D.mask[sc] if mask is None else mask
    base_o = D.cron[BASE]["t_open"][m]
    filas = []
    for s in ESTRUCTURAS:
        c = D.cron[s]
        o, t = c["t_open"][m], c["tot_corr"][m]
        p, p_ic = fraccion_delta(o, t)
        fila = {"estructura": NOMBRE[s], "N": int(m.sum()),
                "open_media_ms": o.mean() / 1e6, "open_ic95_ms": ic95(o) / 1e6,
                "total_media_ms": t.mean() / 1e6, "resto_media_ms": (t.mean() - o.mean()) / 1e6,
                "fraccion_pct": p * 100, "fraccion_ic95_pct": p_ic * 100,
                "ns_por_operacion": o.sum() / c["n_int"][m].sum(),
                "intervalos": int(c["n_int"][m].sum()), "open_negativos": int((o < 0).sum())}
        if s != BASE:
            d = o - base_o
            fila.update({"dif_vs_base_media_ms": d.mean() / 1e6, "dif_vs_base_ic95_ms": ic95(d) / 1e6})
        else:
            fila.update({"dif_vs_base_media_ms": np.nan, "dif_vs_base_ic95_ms": np.nan})
        filas.append(fila)
    return pd.DataFrame(filas)


def plot_open_barras(ax, t, etiqueta):
    # una barra por estructura: la open desde el cero (así se comparan sus largos) y el resto de A* después
    y = np.arange(len(t))[::-1]
    for yi, (s, row) in zip(y, zip(ESTRUCTURAS, t.itertuples())):
        bars = ax.barh(yi, row.open_media_ms, height=0.62, color=ESTILO[s][1], edgecolor=INK["surface"], linewidth=1, zorder=2)
        add_hatches(bars, [s])
        ax.barh(yi, row.resto_media_ms, left=row.open_media_ms, height=0.62, color=GRIS_RESTO, edgecolor=INK["surface"], linewidth=1, zorder=2)
        # IC 95 % del promedio de la open, al final de su parte
        ax.errorbar(row.open_media_ms, yi, xerr=row.open_ic95_ms, fmt="none", ecolor=INK["primary"],
                    elinewidth=1.2, capsize=4, capthick=1.2, zorder=3)
        ax.annotate(etiqueta(row), xy=(row.total_media_ms, yi), xytext=(6, 0), textcoords="offset points",
                    va="center", fontsize=9, color=INK["secondary"], linespacing=1.3)
    ax.set_yticks(y, [NOMBRE[s] for s in ESTRUCTURAS])
    ax.grid(axis="x")
    ax.grid(axis="y", visible=False)


def leyenda_resto(ax):
    ax.legend(handles=[Patch(facecolor=GRIS_RESTO, label="Resto de A*: generar sucesores, tabla de nodos y camino")],
              loc="upper center", bbox_to_anchor=(0.5, 0), ncol=1, fontsize=9, labelcolor=INK["secondary"],
              bbox_transform=offset_copy(ax.transAxes, fig=ax.figure, y=-0.5, units="inches"))


def tiempo_open(D, out, cif):
    print("\n=== 4.3 Tiempo de la open ===")
    tablas = {}
    for sc in SCOPES:
        t = tabla_open(D, sc)
        tablas[sc] = t
        t.to_csv(carpeta(out, sc) / "tiempo_open.csv", index=False)
        por_nivel = []
        for k, nombre in enumerate(NIVELES):
            tn = tabla_open(D, sc, D.nivel[sc] == k)
            tn.insert(0, "nivel", nombre)
            por_nivel.append(tn)
        pd.concat(por_nivel).to_csv(carpeta(out, sc) / "tiempo_open_por_dificultad.csv", index=False)
        tablas[(sc, "niveles")] = pd.concat(por_nivel)

    t = tablas[GENERAL]
    # --- tab:res-open ---
    # fracción e IC con 2 decimales en toda la columna; si algún IC queda en 0,00 la columna del IC pasa a 3
    dec_ic = 3 if (t.fraccion_ic95_pct.round(2) == 0).any() else 2
    filas = [[r.estructura, f_ms(r.open_media_ms), f_ms(r.open_ic95_ms), fmt_number(r.fraccion_pct, 2), fmt_number(r.fraccion_ic95_pct, dec_ic), f_ns(r.ns_por_operacion),
              "---" if r.estructura == NOMBRE[BASE] else f_ms(r.dif_vs_base_media_ms),
              "---" if r.estructura == NOMBRE[BASE] else f_ms(r.dif_vs_base_ic95_ms)] for r in t.itertuples()]
    cif.add("tab:res-open",
            tabla_md(["Estructura", "Open media (ms)", "IC 95 % (ms)", "Fracción media (%)", "IC 95 % (%)", "ns por operación",
                      "Dif. con BinaryHeap media (ms)", "IC 95 % (ms)"], filas) +
            f"\n\nN = {f_int(t.N.iloc[0])} búsquedas por estructura; {f_int(t.intervalos.iloc[0])} intervalos en BinaryHeap. "
            f"Búsquedas con t_open negativo tras corregir (BinaryHeap … QuickHeapScalar): {', '.join(f_int(v) for v in t.open_negativos)}.")
    bh = t.iloc[0]
    o = t.iloc[1:]
    sig = o[(o.dif_vs_base_media_ms + o.dif_vs_base_ic95_ms < 0)]    # IC entero bajo 0: open más rápida
    sig_mas = o[(o.dif_vs_base_media_ms - o.dif_vs_base_ic95_ms > 0)]
    cif.add("sec:res-open-total",
            f"- Fracción de la open en BinaryHeap: {f_pct(bh.fraccion_pct)} % ± {f_pct(bh.fraccion_ic95_pct)}. Otras: " +
            "; ".join(f"{r.estructura} {f_pct(r.fraccion_pct)} % ± {f_pct(r.fraccion_ic95_pct)}" for r in o.itertuples()) + ".\n"
            f"- Open más rápida que BinaryHeap con IC que no contiene el cero: {', '.join(sig.estructura) if len(sig) else 'ninguna'}. "
            f"Open más lenta con IC sin cero: {', '.join(sig_mas.estructura) if len(sig_mas) else 'ninguna'}. "
            f"IC que contiene el cero: {', '.join(o[~o.estructura.isin(list(sig.estructura) + list(sig_mas.estructura))].estructura) or 'ninguna'}.")
    # margen: cuánto del tiempo total podía ahorrarse (p) y cuánto ahorró la mejor estructura (por tiempo total medio)
    mejor = t.loc[t.total_media_ms.idxmin()]
    ahorro = (bh.total_media_ms - mejor.total_media_ms) / bh.total_media_ms * 100
    p = bh.fraccion_pct
    mejor_open = o.loc[o.open_media_ms.idxmin()]
    ahorro_o = (bh.total_media_ms - mejor_open.total_media_ms) / bh.total_media_ms * 100
    cif.add("sec:res-open-total",
            f"- p (fracción de la open en BinaryHeap) = {f_pct(p)} %. Mejor estructura por tiempo total medio: {mejor.estructura} "
            f"({f_ms(mejor.total_media_ms)} ms contra {f_ms(bh.total_media_ms)} ms de BinaryHeap): redujo el tiempo total en {f_pct(ahorro)} %, "
            f"o sea {f_pct(ahorro / p * 100)} % del margen p.\n"
            f"- Estructura con menor tiempo medio de open: {mejor_open.estructura}; su reducción del tiempo total medio contra BinaryHeap: {f_pct(ahorro_o)} % "
            f"({f_pct(ahorro_o / p * 100)} % del margen).")

    # --- tab:res-open-coleccion ---
    da, sw = tablas["DragonAges"], tablas["Starcraft"]
    filas = [[a.estructura, f_pct(a.fraccion_pct), f_ns(a.ns_por_operacion), f_pct(b.fraccion_pct), f_ns(b.ns_por_operacion)]
             for a, b in zip(da.itertuples(), sw.itertuples())]
    cif.add("tab:res-open-coleccion",
            tabla_md(["Estructura", "DragonAges fracción (%)", "DragonAges ns por operación", "StarCraft fracción (%)", "StarCraft ns por operación"], filas))
    # fracción según la dificultad (General)
    pn = tablas[(GENERAL, "niveles")]
    cif.add("sec:res-open-operacion",
            "Fracción de la open (%) por nivel de dificultad, General:\n\n" +
            tabla_md(["Estructura", *NIVELES], [[NOMBRE[s]] + [f_pct(v) for v in pn[pn.estructura == NOMBRE[s]].fraccion_pct] for s in ESTRUCTURAS]) +
            "\n\nns por operación por nivel:\n\n" +
            tabla_md(["Estructura", *NIVELES], [[NOMBRE[s]] + [f_ns(v) for v in pn[pn.estructura == NOMBRE[s]].ns_por_operacion] for s in ESTRUCTURAS]) +
            "\n\nFracción por nivel y estructura en cada colección (DragonAges | StarCraft), solo BinaryHeap y la mejor open:\n\n" +
            tabla_md(["Estructura", *[f"DA {n}" for n in NIVELES], *[f"SC {n}" for n in NIVELES]],
                     [[NOMBRE[s]] + [f_pct(v) for v in tablas[("DragonAges", "niveles")].query("estructura == @NOMBRE[@s]").fraccion_pct] +
                      [f_pct(v) for v in tablas[("Starcraft", "niveles")].query("estructura == @NOMBRE[@s]").fraccion_pct] for s in ESTRUCTURAS]))

    # --- QuickHeap − QuickHeapScalar ---
    filas = []
    for sc in SCOPES:
        m = D.mask[sc]
        d = D.cron["quick-heap"]["t_open"][m] - D.cron["quick-heap-scalar"]["t_open"][m]
        o_s = D.cron["quick-heap-scalar"]["t_open"][m].mean()
        filas.append([etiqueta_scope(sc), f_ms(d.mean() / 1e6), f_ms(ic95(d) / 1e6), f_pct(d.mean() / o_s * 100), f_pct(ic95(d) / o_s * 100),
                      f_ms(o_s / 1e6)])
        pd.DataFrame([{"dif_ms": d.mean() / 1e6, "ic95_ms": ic95(d) / 1e6, "dif_pct_open_scalar": d.mean() / o_s * 100,
                       "ic95_pct": ic95(d) / o_s * 100, "open_scalar_media_ms": o_s / 1e6}]).to_csv(carpeta(out, sc) / "quickheap_vs_scalar.csv", index=False)
    cif.add("par:vectoriales",
            "QuickHeap − QuickHeapScalar en t_open (pareada; negativo = QuickHeap más rápido). % = diferencia sobre la open media de QuickHeapScalar; IC como semiancho.\n\n" +
            tabla_md(["Análisis", "Diferencia media (ms)", "IC 95 % (ms)", "Diferencia (% de la open de QuickHeapScalar)", "IC 95 % (%)", "Open media de QuickHeapScalar (ms)"], filas))

    # --- figuras (General) ---
    g = carpeta(out, GENERAL)
    n = int(t.N.iloc[0])
    fig, ax = plt.subplots(figsize=(6.3, 3.0))
    plot_open_barras(ax, t, lambda r: f"open {fmt_number(r.fraccion_pct, 1)} % ± {fmt_number(r.fraccion_ic95_pct, 3)} · {fmt_value(r.total_media_ms)} ms")
    ax.set_xlim(0, t.total_media_ms.max() * 1.8)
    ax.set_xlabel("Milisegundos por búsqueda (promedio)")
    leyenda_resto(ax)
    fig.subplots_adjust(left=0.2, right=0.985, top=0.97, bottom=0.95 / 3.0)
    apply_tick_format(ax, "x")
    guardar(fig, g / "tiempo_open.png")

    info = D.info_niveles(GENERAL)
    # tres paneles apilados (uno por nivel, cada uno con su escala): en 6,3 in no caben lado a lado con texto de 8 pt
    fig, axes = plt.subplots(3, 1, figsize=(6.3, 6.0))
    for col, (ax, row) in enumerate(zip(axes, info.itertuples())):
        tn = pn[pn.nivel == row.nivel].reset_index(drop=True)
        plot_open_barras(ax, tn, lambda r: f"open {fmt_number(r.fraccion_pct, 1)} % ± {fmt_number(r.fraccion_ic95_pct, 3)} · {fmt_value(r.total_media_ms)} ms")
        ax.set_xlim(0, tn.total_media_ms.max() * 1.8)
        ax.set_xlabel("Milisegundos por búsqueda (promedio)")
        ax.set_title(row.nivel)
    leyenda_resto(axes[-1])
    fig.subplots_adjust(left=0.2, right=0.985, top=1 - 0.25 / 6.0, bottom=0.8 / 6.0, hspace=0.59)
    for ax in axes:
        apply_tick_format(ax, "x")
    guardar(fig, g / "tiempo_open_por_dificultad.png")


# ----------------------------------------------------------------------------------------------
# 4.4 Memoria
# ----------------------------------------------------------------------------------------------
def tabla_memoria(D, sc):
    """Medianas por estructura sobre las búsquedas completas en las 6 estructuras del análisis sc."""
    m = D.mask[sc] & D.completa
    peak_b = D.uni[BASE]["open_peak_bytes"][m]
    filas = []
    for s in ESTRUCTURAS:
        u = D.uni[s]
        filas.append({"estructura": NOMBRE[s], "N": int(m.sum()),
                      "reservada_kb_mediana": np.median(u["open_bytes"][m]) / KB,
                      "usada_kb_mediana": np.median(u["open_used_bytes"][m]) / KB,
                      "maxima_kb_mediana": np.median(u["open_peak_bytes"][m]) / KB,
                      "maxima_vs_base_mediana": 1.0 if s == BASE else float(np.median(u["open_peak_bytes"][m] / peak_b)),
                      "maxima_vs_close_mediana": float(np.median(u["open_peak_bytes"][m] / u["close_bytes"][m])),
                      "close_kb_mediana": np.median(u["close_bytes"][m]) / KB,
                      "sin_usar_kb_mediana": np.median((u["open_bytes"][m] - u["open_used_bytes"][m])) / KB,
                      "sin_usar_pct_mediana": float(np.median((u["open_bytes"][m] - u["open_used_bytes"][m]) / u["open_bytes"][m])) * 100})
    return pd.DataFrame(filas)


def coincidencia_peak(D, sc):
    """¿open_peak_bytes == open_bytes en las 5 estructuras que no son vEB? Porcentaje igual y diferencia (peak - open)."""
    m = D.mask[sc] & D.completa
    filas = []
    for s in ESTRUCTURAS:
        u = D.uni[s]
        d = (u["open_peak_bytes"][m] - u["open_bytes"][m])
        vals, cuentas = np.unique(d, return_counts=True)
        top = sorted(zip(cuentas, vals), reverse=True)[:3]
        filas.append({"estructura": NOMBRE[s], "N": int(m.sum()), "iguales_pct": (d == 0).mean() * 100,
                      "dif_max_abs_bytes": float(np.abs(d).max()), "dif_min_bytes": float(d.min()), "dif_max_bytes": float(d.max()),
                      "dif_mediana_bytes": float(np.median(d)),
                      "valores_mas_frecuentes": "; ".join(f"{int(v)} B ({c / len(d) * 100:.2f} %)" for c, v in top)})
    return pd.DataFrame(filas)


def memoria(D, out, cif):
    print("\n=== 4.4 Memoria ===")
    if D.uni is None:
        print("sin busquedas_unicas: se omite")
        return
    for sc in SCOPES:
        tabla_memoria(D, sc).to_csv(carpeta(out, sc) / "memoria.csv", index=False)
        coincidencia_peak(D, sc).to_csv(carpeta(out, sc) / "memoria_peak_vs_open_bytes.csv", index=False)
        vals, rats = valores_por_nivel(D, sc, "peak_kb")
        pd.concat({"mediana_kb": vals, "cociente_mediano": rats}, axis=1).rename(columns=NOMBRE, level=1).to_csv(
            carpeta(out, sc) / "memoria_por_dificultad.csv")
    g_ = carpeta(out, GENERAL)
    t = tabla_memoria(D, GENERAL)
    filas = [[r.estructura, f_kb(r.reservada_kb_mediana), f_kb(r.usada_kb_mediana), f_kb(r.maxima_kb_mediana),
              f_ratio(1.0) if r.estructura == NOMBRE[BASE] else f_ratio(r.maxima_vs_base_mediana), f_ratio(r.maxima_vs_close_mediana)] for r in t.itertuples()]
    n = int(t.N.iloc[0])
    cif.add("tab:res-memoria",
            tabla_md(["Estructura", "Reservada al final (KB)", "Usada al final (KB)", "Máxima (KB)", "Máxima contra BinaryHeap", "Máxima contra la tabla de nodos"], filas) +
            f"\n\nBúsquedas completas en las 6 estructuras: {f_int(n)} de {f_int(D.N)}. "
            f"Mediana de close_bytes (tabla de nodos): {f_kb(t.close_kb_mediana.iloc[0])} KB (misma en las seis: "
            f"{'sí' if np.allclose(t.close_kb_mediana, t.close_kb_mediana.iloc[0]) else 'NO, revisar'}).")
    # ¿la misma tabla de nodos en las 6? close_bytes debe ser idéntico en cada búsqueda
    c_igual = np.logical_and.reduce([D.uni[s]["close_bytes"] == D.uni[BASE]["close_bytes"] for s in OTRAS])
    cif.add("tab:res-memoria", f"close_bytes igual al de BinaryHeap en las 5 restantes: {f_pct(c_igual[D.completa].mean() * 100)} % de las búsquedas completas.")
    # --- cifras extra de memoria (búsquedas completas en las 6): memoria total = open_peak_bytes + close_bytes ---
    comp = D.completa
    tot_b = D.uni[BASE]["open_peak_bytes"][comp] + D.uni[BASE]["close_bytes"][comp]
    ex = []
    for s_ in ESTRUCTURAS:
        pk, cl = D.uni[s_]["open_peak_bytes"][comp], D.uni[s_]["close_bytes"][comp]
        ex.append({"estructura": NOMBRE[s_], "N": int(comp.sum()),
                   "cociente_mediano_memoria_total_vs_base": float(np.median((pk + cl) / tot_b)),
                   "pct_peak_mayor_que_close": float((pk > cl).mean() * 100),
                   "p90_peak_sobre_close": float(np.percentile(pk / cl, 90))})
    ex = pd.DataFrame(ex)
    ex.to_csv(g_ / "memoria_extra.csv", index=False)
    cif.add("tab:res-memoria",
            "Memoria total (open_peak_bytes + close_bytes): mediana del cociente pareado contra BinaryHeap; % de búsquedas con open_peak_bytes > close_bytes; "
            "percentil 90 del cociente open_peak_bytes / close_bytes (búsquedas completas en las 6):\n\n" +
            tabla_md(["Estructura", "Memoria total contra BinaryHeap (mediana)", "open_peak_bytes > close_bytes (%)", "P90 de peak / close"],
                     [[r.estructura, f_ratio(r.cociente_mediano_memoria_total_vs_base), f_pct(r.pct_peak_mayor_que_close), f_ratio(r.p90_peak_sobre_close)] for r in ex.itertuples()]))
    o = t.iloc[1:]
    menor = t.loc[t.maxima_kb_mediana.idxmin()]
    cif.add("sec:res-memoria",
            f"- Menor memoria máxima (mediana en KB): {menor.estructura}, {f_kb(menor.maxima_kb_mediana)} KB ({f_ratio(menor.maxima_vs_base_mediana)} veces BinaryHeap, mediana pareada).\n"
            f"- Capacidad sin usar al llegar a la meta (reservada − usada), mediana en KB y como % de lo reservado (mediana pareada):\n\n" +
            tabla_md(["Estructura", "Sin usar (KB)", "Sin usar (% de lo reservado)"], [[r.estructura, f_kb(r.sin_usar_kb_mediana), f_pct(r.sin_usar_pct_mediana)] for r in t.itertuples()]) +
            "\n\n- Máxima contra tabla de nodos (mediana del cociente peak/close_bytes): " +
            "; ".join(f"{r.estructura} {f_ratio(r.maxima_vs_close_mediana)}" for r in t.itertuples()) + ".")
    c = coincidencia_peak(D, GENERAL)
    no_veb = c[c.estructura != NOMBRE["veb-tree"]]
    cif.add("sec:res-memoria",
            "- open_peak_bytes contra open_bytes (peak − open_bytes), búsquedas completas, General:\n\n" +
            tabla_md(["Estructura", "Iguales (%)", "Dif. máx. abs. (B)", "Dif. mín. (B)", "Dif. máx. (B)", "Dif. mediana (B)", "Valores más frecuentes"],
                     [[r.estructura, f_pct(r.iguales_pct), f_int(r.dif_max_abs_bytes), f_int(r.dif_min_bytes), f_int(r.dif_max_bytes),
                       f_int(r.dif_mediana_bytes), r.valores_mas_frecuentes] for r in c.itertuples()]) +
            "\n\nEstructuras con peak == open_bytes en el 100 % de las búsquedas: " +
            (", ".join(no_veb[no_veb.iguales_pct == 100].estructura) or "ninguna") + ". Las demás (excluido vEB, que libera memoria): " +
            (", ".join(no_veb[no_veb.iguales_pct < 100].estructura) or "ninguna") +
            ". Un desfase constante no existe: en las que no coinciden la diferencia toma valores positivos y negativos (QuickHeap y QuickHeapScalar eligen "
            "pivotes al azar y open_bytes sale de otra ejecución de la búsqueda que open_peak_bytes); en las coincidentes la diferencia es 0.")
    g = carpeta(out, GENERAL)
    plot_dificultad(D, GENERAL, "peak_kb", g / "memoria_por_dificultad.png")
    vals, rats = valores_por_nivel(D, GENERAL, "peak_kb")
    cif.add("fig:res-memoria-dificultad",
            "Mediana de la memoria máxima (KB) por nivel:\n\n" +
            tabla_md(["Estructura", *NIVELES], [[NOMBRE[s]] + [f_kb(v) for v in vals[s]] for s in ESTRUCTURAS]) +
            "\n\nCociente mediano contra BinaryHeap por nivel:\n\n" +
            tabla_md(["Estructura", *NIVELES], [[NOMBRE[s]] + [f_ratio(v) for v in rats[s]] for s in ESTRUCTURAS]))


# ----------------------------------------------------------------------------------------------
# 4.5 Efecto del cronómetro
# ----------------------------------------------------------------------------------------------
def cronometro(D, out, cif):
    print("\n=== 4.5 Efecto del cronómetro ===")
    limpia = {}
    parcial = {}
    for s in ESTRUCTURAS:
        df, dup, malas = D.leer_arbol(LIMPIA, s, COLS_LIMPIA)
        limpia[s] = df
        parcial[s] = (dup, malas)
    pres = np.logical_and.reduce([limpia[s]["presente"].to_numpy() for s in ESTRUCTURAS])
    # las expansiones tienen que ser las de la cronometrada (misma búsqueda)
    for s in ESTRUCTURAS:
        dist = (limpia[s]["expansions"].to_numpy()[pres] != D.cron[s]["exp"][pres]).sum()
        if dist:
            sys.exit(f"limpia/{s}: {dist} búsquedas con expansiones distintas a la cronometrada")
    n = int(pres.sum())
    mapas = np.unique(D.mapa[pres])
    # mapas completos = todas las búsquedas del .scen presentes en las 6; el resto es parcial
    por_mapa = []
    for k in mapas:
        mk = D.mapa == k
        por_mapa.append((D.claves[k][1].removesuffix(".map.scen.tsv"), int((pres & mk).sum()), int(mk.sum())))
    parciales = [x for x in por_mapa if x[1] < x[2]]
    completos_mask = pres.copy()
    for nombre, hecho, total in parciales:
        k = [i for i, c in enumerate(D.claves) if c[1].removesuffix(".map.scen.tsv") == nombre][0]
        completos_mask &= D.mapa != k

    def calcular(m):
        L = {s: limpia[s]["execution_time"].to_numpy()[m] for s in ESTRUCTURAS}
        C = {s: D.cron[s]["tot"][m] for s in ESTRUCTURAS}
        K = {s: D.cron[s]["tot_corr"][m] for s in ESTRUCTURAS}
        filas = []
        for s in ESTRUCTURAS:
            ints = D.cron[s]["n_int"][m].sum()
            filas.append({"estructura": NOMBRE[s], "N": int(m.sum()), "limpia_media_ms": L[s].mean() / 1e6,
                          "cronometrada_media_ms": C[s].mean() / 1e6, "corregida_media_ms": K[s].mean() / 1e6,
                          "inflado_pct": (C[s].sum() / L[s].sum() - 1) * 100,
                          "extra_por_intervalo_ns": (C[s].sum() - L[s].sum()) / ints,
                          "corregido_vs_limpia_pct": (K[s].sum() / L[s].sum() - 1) * 100,
                          "clock_overhead_medio_ns": D.cron[s]["clk"][m].mean()})
        t = pd.DataFrame(filas)
        # cociente mediano contra BinaryHeap en las 3 versiones, sobre las mismas búsquedas: las que cumplen el
        # filtro de 50 µs de la definición principal (BinaryHeap corregido), así el conjunto no cambia entre columnas
        f = m & D.filtro_tiempo
        Lf = {s: limpia[s]["execution_time"].to_numpy()[f] for s in ESTRUCTURAS}
        t["N_cociente"] = int(f.sum())
        t["cociente_limpia"] = [1.0 if s == BASE else float(np.median(Lf[s] / Lf[BASE])) for s in ESTRUCTURAS]
        t["cociente_cronometrada"] = [1.0 if s == BASE else float(np.median(D.cron[s]["tot"][f] / D.cron[BASE]["tot"][f])) for s in ESTRUCTURAS]
        t["cociente_corregida"] = [1.0 if s == BASE else float(np.median(D.cron[s]["tot_corr"][f] / D.cron[BASE]["tot_corr"][f])) for s in ESTRUCTURAS]
        return t

    t = calcular(pres)
    t9 = calcular(completos_mask)
    g = carpeta(out, "DragonAges")  # la pasada limpia solo tiene DragonAges
    t.to_csv(g / "cronometro.csv", index=False)
    t9.to_csv(g / "cronometro_solo_mapas_completos.csv", index=False)
    # por mapa (inflado y corregido), para ver el rango que cita la metodología
    filas = []
    for nombre, hecho, total in por_mapa:
        k = [i for i, c in enumerate(D.claves) if c[1].removesuffix(".map.scen.tsv") == nombre][0]
        m = pres & (D.mapa == k)
        for s in ESTRUCTURAS:
            Ls, Cs, Ks = limpia[s]["execution_time"].to_numpy()[m].sum(), D.cron[s]["tot"][m].sum(), D.cron[s]["tot_corr"][m].sum()
            filas.append({"mapa": nombre, "busquedas": int(m.sum()), "estructura": NOMBRE[s], "inflado_pct": (Cs / Ls - 1) * 100,
                          "extra_por_intervalo_ns": (Cs - Ls) / D.cron[s]["n_int"][m].sum(), "corregido_vs_limpia_pct": (Ks / Ls - 1) * 100})
    pm = pd.DataFrame(filas)
    pm.to_csv(g / "cronometro_por_mapa.csv", index=False)

    def tabla_cifras(t):
        return tabla_md(["Estructura", "Sin cronómetro (ms)", "Con cronómetro (ms)", "Inflado (%)", "Extra por intervalo (ns)", "Corregido contra limpio (%)"],
                        [[r.estructura, f_ms(r.limpia_media_ms), f_ms(r.cronometrada_media_ms), f_pct(r.inflado_pct), f_ns(r.extra_por_intervalo_ns),
                          f_pct(r.corregido_vs_limpia_pct)] for r in t.itertuples()])

    def ranking(t, col):
        return " < ".join(t.sort_values(col).estructura)

    lineas_parciales = (", ".join(f"{nm}: {f_int(h)} de {f_int(tt)} búsquedas" for nm, h, tt in parciales) if parciales else "ninguno")
    mapas_completos = len(por_mapa) - len(parciales)
    resumen = (f"Mapas con búsquedas en las 6 estructuras de la limpia: {len(por_mapa)} ({mapas_completos} completos, "
               f"parciales: {lineas_parciales}). Búsquedas por estructura (intersección de las 6, cruzadas con la cronometrada): {f_int(n)}; "
               f"solo mapas completos: {f_int(int(completos_mask.sum()))}.")
    cif.add("sec:resultados", f"- La pasada limpia cubre {len(por_mapa)} mapas de DragonAges ({mapas_completos} completos y {len(parciales)} parcial). " + resumen)
    cif.add("tab:res-cronometro",
            "Todas las búsquedas presentes en las 6 (incluye el mapa parcial):\n\n" + tabla_cifras(t) +
            f"\n\n{resumen}\n\nSolo mapas completos ({f_int(int(completos_mask.sum()))} búsquedas):\n\n" + tabla_cifras(t9))
    cif.add("tab:res-cronometro",
            "Orden de las estructuras (menor a mayor tiempo medio) en cada pasada, todas las búsquedas presentes:\n"
            f"- Limpia: {ranking(t, 'limpia_media_ms')}\n- Cronometrada sin corregir: {ranking(t, 'cronometrada_media_ms')}\n- Corregida: {ranking(t, 'corregida_media_ms')}\n"
            f"- ¿Mismo orden limpia vs cronometrada? {'sí' if ranking(t, 'limpia_media_ms') == ranking(t, 'cronometrada_media_ms') else 'NO'}; "
            f"limpia vs corregida: {'sí' if ranking(t, 'limpia_media_ms') == ranking(t, 'corregida_media_ms') else 'NO'}.")
    cif.add("tab:res-cronometro",
            f"Mediana del cociente contra BinaryHeap (misma búsqueda; {f_int(int(t.N_cociente.iloc[0]))} búsquedas con BinaryHeap >= 50 µs corregido):\n\n" +
            tabla_md(["Estructura", "Limpia", "Cronometrada sin corregir", "Corregida"],
                     [[r.estructura, f_ratio(r.cociente_limpia), f_ratio(r.cociente_cronometrada), f_ratio(r.cociente_corregida)] for r in t.itertuples()]))
    o = t.iloc[1:]
    achica = (np.abs(o.cociente_cronometrada - 1) < np.abs(o.cociente_limpia - 1)).all()
    cif.add("tab:res-cronometro",
            f"- ¿Los cocientes sin corregir quedan más cerca de 1 que los de la limpia en las 5 estructuras? {'sí' if achica else 'no (ver tabla)'}.\n"
            f"- Inflado: de {f_pct(t.inflado_pct.min())} % a {f_pct(t.inflado_pct.max())} % (sin corregir); extra por intervalo de {f_ns(t.extra_por_intervalo_ns.min())} a {f_ns(t.extra_por_intervalo_ns.max())} ns; "
            f"corregido contra limpio de {f_pct(t.corregido_vs_limpia_pct.min())} % a {f_pct(t.corregido_vs_limpia_pct.max())} %.\n"
            f"- Rango por mapa y estructura (todos los mapas): inflado {f_pct(pm.inflado_pct.min())} % a {f_pct(pm.inflado_pct.max())} %; corregido {f_pct(pm.corregido_vs_limpia_pct.min())} % a {f_pct(pm.corregido_vs_limpia_pct.max())} %; "
            f"extra por intervalo {f_ns(pm.extra_por_intervalo_ns.min())} a {f_ns(pm.extra_por_intervalo_ns.max())} ns.\n"
            f"- Dos veces el clock_overhead_ns medio de estas búsquedas (referencia para el extra por intervalo): {f_ns(2 * t.clock_overhead_medio_ns.mean())} ns.")
    cif.add("sec:res-cronometro",
            "- Ojo: la limpia se midió con la open envuelta en Medido (cuenta bytes en cada operación) y la cronometrada con Cronometrado sin Medido; "
            "ese costo extra de la limpia puede explicar parte de que el tiempo corregido quede bajo el limpio.")
    cif.add("sec:res-cronometro",
            f"- Mapas de la pasada limpia: {len(por_mapa)}; búsquedas por estructura: {f_int(n)}. Último mapa parcial: {'sí, ' + lineas_parciales if parciales else 'no'}.\n"
            f"- Inflado (todas las búsquedas): {'; '.join(f'{r.estructura} {f_pct(r.inflado_pct)} %' for r in t.itertuples())}.\n"
            f"- Extra por intervalo: {'; '.join(f'{r.estructura} {f_ns(r.extra_por_intervalo_ns)} ns' for r in t.itertuples())}.")
    # metodología: inflado en los mapas de la limpia, sin corregir y corregido (solo mapas completos y todos)
    cif.add("sec:mediciones",
            f"- Inflado del tiempo total en los mapas de la pasada limpia (\\falta «inflado... sin corregir y corregido»): todos los mapas con datos ({len(por_mapa)}; {f_int(n)} búsquedas): "
            f"sin corregir de {f_pct(t.inflado_pct.min())} % a {f_pct(t.inflado_pct.max())} % según la estructura; corregido de {f_pct(t.corregido_vs_limpia_pct.min())} % a {f_pct(t.corregido_vs_limpia_pct.max())} %. "
            f"Solo los {mapas_completos} mapas completos ({f_int(int(completos_mask.sum()))} búsquedas): sin corregir de {f_pct(t9.inflado_pct.min())} % a {f_pct(t9.inflado_pct.max())} %; "
            f"corregido de {f_pct(t9.corregido_vs_limpia_pct.min())} % a {f_pct(t9.corregido_vs_limpia_pct.max())} %.")


# ----------------------------------------------------------------------------------------------
# Cifras de metodología que salen de los datos cronometrados
# ----------------------------------------------------------------------------------------------
def metodologia(D, cif):
    # cortes de dificultad de cada análisis (\falta de «Mapas y escenarios»)
    partes = []
    for sc in SCOPES:
        c = D.cortes[sc]
        partes.append(f"**{etiqueta_scope(sc)}**: cortes de bucket {f_cut(c[0])} y {f_cut(c[1])} "
                      f"(terciles de {f_int(D.mask[sc].sum())} escenarios; fácil: bucket < {f_cut(c[0])}, medio: {f_cut(c[0])} <= bucket < {f_cut(c[1])}, difícil: >= {f_cut(c[1])}).\n\n" + tabla_niveles_md(D, sc))
    cif.add("sec:datos", "\n\n".join(partes))
    # rango de clock_overhead_ns en la pasada cronometrada
    clk = np.concatenate([D.cron[s]["clk"] for s in ESTRUCTURAS])
    meds = ", ".join(f"{NOMBRE[s]} {f_ns(np.median(D.cron[s]['clk']))}" for s in ESTRUCTURAS)
    cif.add("sec:mediciones",
            f"- Rango de clock_overhead_ns en la pasada cronometrada: mínimo {f_ns(clk.min())} ns, máximo {f_ns(clk.max())} ns; "
            f"percentiles 1 y 99: {f_ns(np.quantile(clk, 0.01))} y {f_ns(np.quantile(clk, 0.99))} ns; mediana {f_ns(np.median(clk))} ns "
            f"(por estructura: {meds}).")


# ----------------------------------------------------------------------------------------------
# Gráficos por colección (para analizar; no van al informe). Solo agregan PNG y tiempo_por_open.csv por
# colección: no tocan ningún otro CSV ni cifras.md.
# ----------------------------------------------------------------------------------------------
def graficos_colecciones(D, out, secciones):
    print("\n=== Gráficos por colección ===")
    if D.uni is None:
        print("sin busquedas_unicas: se omite")
        return
    nc = NOMBRE_COLECCION
    # ejes compartidos entre colecciones (solo en los cocientes contra BinaryHeap): la unión de los rangos de ambas
    xl = {que: (min(lims_global(D, c, que)[0] for c in COLECCIONES), max(lims_global(D, c, que)[1] for c in COLECCIONES))
          for que in ("tiempo", "memoria")}
    rats_t = [valores_por_nivel(D, c, "tiempo_ms")[1] for c in COLECCIONES]
    rats_m = [valores_por_nivel(D, c, "peak_kb")[1] for c in COLECCIONES]
    tabs = {c: tiempo_por_open(D, c)[0] for c in COLECCIONES}
    ys = np.concatenate([t[[NOMBRE[s] for s in OTRAS]].to_numpy().ravel() for t in tabs.values()])
    lo, hi = min(ys.min(), 1), max(ys.max(), 1)
    ylim_open = (lo - 0.06 * (hi - lo), hi + 0.06 * (hi - lo))
    for c in COLECCIONES:
        g = carpeta(out, c)
        n = nc[c]
        if "4.2" in secciones:
            plot_global(D, g / "todos_los_mapas.png", c, f"{n}: distribución de los cocientes de tiempo y de memoria máxima contra BinaryHeap", xl)
            plot_dificultad(D, c, "tiempo_ms", g / "tiempo_por_dificultad.png", f"{n}: tiempo total por búsqueda según la dificultad", rats_t)
            tabs[c].to_csv(g / "tiempo_por_open.csv", index=False)
            plot_por_open(D, tabs[c], g / "tiempo_por_open.png", f"{n}: tiempo total relativo a BinaryHeap según el tamaño máximo de la open", ylim_open)
        if "4.3" in secciones:
            t = tabla_open(D, c)
            etq = lambda r: f"open {fmt_number(r.fraccion_pct, 1)} % ± {fmt_number(r.fraccion_ic95_pct, 3)} · {fmt_value(r.total_media_ms)} ms"
            fig, ax = plt.subplots(figsize=(6.3, 3.0))
            plot_open_barras(ax, t, etq)
            ax.set_xlim(0, t.total_media_ms.max() * 1.8)
            ax.set_xlabel("Milisegundos por búsqueda (promedio)")
            leyenda_resto(ax)
            fig.subplots_adjust(left=0.2, right=0.985, top=0.97, bottom=0.95 / 3.0)
            apply_tick_format(ax, "x")
            titular(fig, f"{n}: tiempo de A* por búsqueda separado en la open y el resto")
            guardar(fig, g / "tiempo_open.png")
            fig, axes = plt.subplots(3, 1, figsize=(6.3, 6.0))
            for k, (ax, nivel) in enumerate(zip(axes, NIVELES)):
                tn = tabla_open(D, c, D.nivel[c] == k)
                plot_open_barras(ax, tn, etq)
                ax.set_xlim(0, tn.total_media_ms.max() * 1.8)
                ax.set_xlabel("Milisegundos por búsqueda (promedio)")
                ax.set_title(nivel)
            leyenda_resto(axes[-1])
            fig.subplots_adjust(left=0.2, right=0.985, top=1 - 0.25 / 6.0, bottom=0.8 / 6.0, hspace=0.59)
            for ax in axes:
                apply_tick_format(ax, "x")
            titular(fig, f"{n}: tiempo de la open y del resto de A* según la dificultad")
            guardar(fig, g / "tiempo_open_por_dificultad.png")
        if "4.4" in secciones:
            plot_dificultad(D, c, "peak_kb", g / "memoria_por_dificultad.png",
                            f"{n}: memoria de la open según la dificultad", rats_m)


# ----------------------------------------------------------------------------------------------
# main
# ----------------------------------------------------------------------------------------------
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--unicas", default=str(UNICAS), help="carpeta de busquedas_unicas")
    ap.add_argument("--salida", default=str(SALIDA), help="carpeta de salida (nueva)")
    ap.add_argument("--sin-unicas", action="store_true", help="solo lo que no usa busquedas_unicas")
    ap.add_argument("--secciones", default="4.1,4.2,4.3,4.4,4.5")
    args = ap.parse_args()

    out = Path(args.salida)
    if out.exists():
        sys.exit(f"{out} ya existe: no se sobrescribe. Bórrala tú o elige otra con --salida.")
    unicas = Path(args.unicas)
    if not args.sin_unicas:
        if not unicas.is_dir():
            sys.exit(f"no existe {unicas}")
        if unicas == UNICAS and not (unicas / "COMPLETO").exists():
            sys.exit(f"{unicas / 'COMPLETO'} no existe: busquedas_unicas todavía no está lista")
    secciones = set(args.secciones.split(","))
    if args.sin_unicas:
        secciones -= {"4.4"}

    D = Datos(unicas, usar_unicas=not args.sin_unicas)
    out.mkdir(parents=True)
    cif = Cifras()
    metodologia(D, cif)
    if "4.1" in secciones:
        validacion(D, out, cif)
    if "4.2" in secciones:
        if D.uni is not None:
            plot_global(D, carpeta(out, GENERAL) / "todos_los_mapas.png")
        tiempo_total(D, out, cif)
    if "4.3" in secciones:
        tiempo_open(D, out, cif)
    if "4.4" in secciones:
        memoria(D, out, cif)
    if "4.5" in secciones:
        cronometro(D, out, cif)
    graficos_colecciones(D, out, secciones)
    cif.escribir(out / "cifras.md")


if __name__ == "__main__":
    main()
