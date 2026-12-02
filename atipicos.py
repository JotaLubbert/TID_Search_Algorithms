from comun import *

CLAVE = ["start_x", "start_y", "goal_x", "goal_y"]
COLS = CLAVE + ["execution_time"]

filas = []
for nombre, d in cargar(COLS):
    t = pd.DataFrame({e: d[e]["execution_time"] for e in ESTRUCTURAS})
    clave = d[BASE][CLAVE]
    for e in ESTRUCTURAS:
        otros = [x for x in ESTRUCTURAS if x != e]
        tipico = t[otros].median(axis=1)   # lo que tardaron las demás en ese mismo escenario
        exceso = t[e] - tipico             # microsegundos de más
        for i, v in exceso.nlargest(3).items():
            filas.append({
                "estructura": e,
                "mapa": nombre.replace(".scen.tsv", ""),
                "inicio": f"{clave.loc[i, 'start_x']},{clave.loc[i, 'start_y']}",
                "meta": f"{clave.loc[i, 'goal_x']},{clave.loc[i, 'goal_y']}",
                "propio (s)": t.loc[i, e] / 1e6,
                "las demás (s)": tipico[i] / 1e6,
                "exceso (s)": v / 1e6,
            })

if not filas:
    sys.exit("Sin datos para este grupo.")
df = pd.DataFrame(filas).sort_values("exceso (s)", ascending=False)
pd.set_option("display.width", 250)
print(f"Grupo: {GRUPO}\n")
print(df.head(20).round(3).to_string(index=False))