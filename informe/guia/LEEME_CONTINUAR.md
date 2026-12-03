# Volver al notebook con el avance del informe

Este zip trae lo hecho en el PC con Windows el 1 de diciembre:

| Carpeta | Contenido |
|---|---|
| `Informe final/` | El informe completo: `informe_final.tex`, `secciones/`, `figuras/`, `referencias.bib`, `guia/` y `cita-documentos/` (los PDF citables). Compila limpio (32 páginas). |
| `claude/projects/...` | La conversación con Claude Code (`b9ffa255-....jsonl` y su carpeta) y su memoria (`memory/`). |

## Pasos en el notebook

1. **Informe.** Reemplaza el contenido de la carpeta `informe/` del repositorio por el de `Informe final/`, salvo la carpeta `.claude/` (los agentes ya están en la raíz del repositorio):
   ```bash
   cd ~/Documents
   unzip TID_continuar_vuelta.zip -d TID_vuelta
   rsync -a --exclude .claude "TID_vuelta/Informe final/" ~/Documents/Uni/TID/TID_Search_Algorithms/informe/
   ```
   Recuerda que `informe/` está en el `.gitignore`: no queda en GitHub.

2. **Conversación y memoria.** La carpeta del proyecto en el notebook es
   `~/.claude/projects/-home-safesoryu-Documents-Uni-TID-TID-Search-Algorithms/`.
   La conversación de este zip es la misma sesión, más larga: reemplaza la del notebook.
   ```bash
   D=~/.claude/projects/-home-safesoryu-Documents-Uni-TID-TID-Search-Algorithms
   cp -r ~/Documents/TID_vuelta/claude/projects/d--Progra-U-TID-Informe-final/* "$D"/
   ```
   La memoria nueva incluye `informe-state.md` (estado del informe), `windows-environment.md`
   (el PC con Windows) y `agents-token-economy.md` (agentes con pocos tokens).

3. **Retomar:** `cd ~/Documents/Uni/TID/TID_Search_Algorithms && claude --resume` (o el historial de la extensión de VS Code).

## Estado al momento del zip

- Secciones 1 (introducción, con 1.1 planteamiento, 1.2 objetivos y 1.3 organización), 2 (marco teórico) y 3 (metodología, con el A*-LATE de Felner en inglés y la medición con cronómetro) están completas, salvo cifras de la corrida.
- Secciones 4 y 5: estructura, tablas y figuras listas; quedan ~250 `\falta{}` (en rojo), casi todos datos de la pasada cronometrada.
- Pendiente del autor: revisar la declaración de uso de IA; decidir la frase de Claude Code (metodología, línea ~150) y si la memoria principal es `open_peak_bytes` (recomendado) u `open_bytes` (línea ~415).
- Siguiente paso: con `test_result/cronometrada/` y `test_result/busquedas/` (sin duplicados), adaptar `contrast-data.py` y llenar las tablas. Antes de entregar no debe quedar ningún `\falta`.
