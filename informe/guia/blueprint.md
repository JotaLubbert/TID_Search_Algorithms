# Blueprint del informe final

Ideas base del informe, sección por sección, según `instrucciones_informe_final.md`. Todo lo que aparece aquí se puede escribir ya; lo que depende de la corrida completa (DragonAges completo y Mazes muestreado, con el código final) está marcado como **[DATO: ...]** con el CSV o la salida de donde saldrá. Ningún número de resultados se escribe antes de tener esa corrida.

Formato: el mismo LaTeX del informe de avance (`/home/safesoryu/Documents/Uni/TID/Infome-avance/`). Todo en pasado: lo que se hizo y lo que se midió. Sin carta Gantt, planificación ni resultados esperados.

## Decisiones pendientes antes de la corrida completa

1. **Valor de `CORRECTION`**: decidido, `1e-9` (el valor de `src/a_star.rs`).
2. **Repeticiones.** El autor evalúa modificar el código para hacer más de una corrida y guardar cada una por separado (corrida 1, corrida 2, ...). Si se hace, la metodología describe cuántas corridas hubo y cómo se combinan; si no, va como limitación en la discusión.
3. **Título.** Se define después. Mientras, el del avance: "Reducción temporal o espacial en A* mediante estructuras de datos avanzadas", con "Informe final" como subtítulo.
4. **Experimento de reglas de desempate** (LIFO, mayor g, menor g). Se midió solo con BinaryHeap en 4 mapas de DragonAges y 3 de Mazes. Decidir si va como resultado (habría que correrlo en todos los mapas) o como anexo de metodología con esa muestra.

## Portada, resumen y fecha

- Portada igual a la del avance (logo UAI, autor Joaquín Lübbert, profesor guía Matías Greco, Taller de Investigación Dirigida). Fecha de entrega según el avance: 2 de diciembre de 2026.
- Resumen de un párrafo: problema (la open se usa en cada expansión de A*), pregunta, qué se hizo (seis estructuras detrás de una interfaz común, desempate unificado, medición del tiempo propio de la open y de su memoria máxima), datos (DragonAges y Mazes de Moving AI) y respuesta **[DATO: resumen_global.csv y tiempo_open.csv de General]**.

## 1. Introducción, planteamiento del problema y objetivos

**Motivación.** A* resuelve la búsqueda de caminos en videojuegos, robótica y navegación. En cada expansión saca un nodo de la open e inserta sus sucesores, así que el costo de esas operaciones se paga miles de veces por búsqueda. En el avance, el tiempo creció casi lineal con las expansiones (0,69 µs por expansión, Pearson 0,96): bajar el costo por expansión acelera todas las búsquedas por igual.

**Planteamiento del problema.** La open suele ser un binary heap, que solo compara claves y no usa dos propiedades de las grillas:
- las f son acotadas y se pueden pasar a enteros (con costos 1 y √2, toda f es P + Q·√2);
- con una heurística consistente las f extraídas nunca bajan, así que la open es una cola de prioridad monótona.

Estructuras como el radix heap y el árbol de van Emde Boas aprovechan esas propiedades, y el SIMD Quickheap aprovecha el hardware (instrucciones vectoriales). El problema es que sus ventajas son asintóticas o dependen del hardware, mientras que la open de A* en estos mapas es chica (en el avance, a lo más 4.096 entradas en DragonAges), y ahí pesan las constantes y la caché. No se sabe de antemano cuál conviene.

**Pregunta de investigación** (la del avance, sin cambios):
> ¿Qué estructura de datos avanzada puede ser utilizada para mejorar la eficiencia, en tiempo o memoria, de la lista de estados abiertos de A*?

**Objetivos** (los del avance, OE1 a OE4, sin la referencia a la carta Gantt):
- General: mejorar la eficiencia espacial o temporal de A* en grillas mediante estructuras de datos para la open.
- OE1 Implementación, OE2 Análisis, OE3 Integración, OE4 Evaluación. Redactarlos igual que en el avance; el cumplimiento de cada uno se retoma en las conclusiones.

**Qué se hizo** (un párrafo, como cierre de la introducción): seis estructuras en Rust detrás de una misma interfaz, el mismo A* y la misma tabla de nodos para todas, desempate unificado para que todas hagan exactamente la misma búsqueda, y mediciones de tiempo total, tiempo propio de la open y memoria máxima de la open en dos colecciones de mapas.

**Organización del informe**: una oración por sección.

## 2. Marco teórico, antecedentes y estado del arte

### 2.1 A* y sus listas
- f = g + h; admisibilidad y optimalidad; consistencia y monotonía de f (Edelkamp y Schrödl, 2012; Hart et al., 1968). Reutilizar la explicación del avance, más corta.
- Open y closed. En esta implementación la "closed" es una tabla hash con todos los nodos generados (g y padre).
- **Eliminación perezosa**: en vez de disminuir la prioridad de un nodo (decrease-key), se inserta un duplicado y al sacar un nodo obsoleto se descarta. Por eso a la open le bastan dos operaciones: insertar y sacar el mínimo. Esto permite usar estructuras que no tienen decrease-key.

### 2.2 Grillas octiles y benchmarks
- Ocho vecinos, costos 1 y √2, sin cortar esquinas (Sturtevant, 2012). Reutilizar la figura `grilla` del avance.
- Heurística octil: max(dx, dy) + (√2 − 1)·min(dx, dy). Es consistente y exacta sin obstáculos. Nota: en el avance se usó la euclidiana; el informe final usa la octil (decir por qué: es más informada y deja toda f de la forma P + Q·√2, lo que sostiene el redondeo de la sección 3.4).
- Benchmarks de Moving AI: formato `.map` y `.scen`, costo óptimo y bucket por escenario.

### 2.3 Colas de prioridad para la open
Una subsección corta por familia, con su idea, su complejidad y su requisito sobre las claves:
- Binary heap (Williams, 1964): O(log n) por operación, claves comparables.
- Colas monótonas: bucket queue de Dial (1969) y radix heap (Ahuja et al., 1990), O(log C) amortizado; exigen que ninguna clave insertada sea menor que la última extraída.
- Árbol de van Emde Boas (van Emde Boas, 1975; Cormen et al.): O(log log u) sobre enteros en [0, u).
- Quickheap (Navarro y Paredes, 2010) y su versión SIMD (Groot Koerkamp): particiones por pivotes; la versión SIMD compara varias claves a la vez con instrucciones vectoriales (AVX2).
- Tabla de complejidades: la del avance más una fila para el quickheap. **[verificar las cotas del quickheap en la fuente]**

### 2.4 Desempate entre nodos con la misma f
- En grillas hay muchos nodos con la misma f (mesetas), y el orden entre ellos cambia cuántos nodos se expanden.
- El A* original resuelve los empates de forma arbitraria salvo a favor de la meta (Hart et al., 1968). La regla habitual es preferir la menor h (mayor g), con LIFO como tercer criterio (Asai y Fukunaga, 2017). **[verificar ambas citas en las fuentes antes de usarlas]**

### 2.5 Estado del arte
- Comparaciones de colas de prioridad en búsqueda de caminos y efectos de caché. **[FALTA: buscar fuentes; no escribir afirmaciones sin cita]**
- Colas de prioridad vectorizadas (SIMD Quickheap como trabajo reciente).

## 3. Metodología

### 3.1 Diseño
- Un solo A*, una sola tabla de nodos y una interfaz común `OpenList` (insertar, sacar el mínimo, memoria reservada, memoria usada). A* es genérico sobre la open, así que el compilador genera una versión por estructura sin costo de llamadas dinámicas. Las diferencias medidas se atribuyen solo a la open.
- Tabla de módulos del código (actualizar la del avance: `open_list.rs`, `veb.rs`, `radix_alt.rs`, `memory_counter.rs`, `open_time.rs`, `contrast-data.py`).

### 3.2 Implementación de A*
- Rust 1.98.0, perfil release, `target-cpu=native` (habilita AVX2 en el equipo de medición).
- Eliminación perezosa: al sacar un nodo con g mayor que la guardada, se descarta.
- **Corrección de g**: una mejora de g se acepta solo si supera `CORRECTION`. Motivo: dos caminos con los mismos pasos en distinto orden dan g distintas en el último decimal, y sin la corrección A* las tomaba como mejoras y reinsertaba o reexpandía nodos. Se usó `CORRECTION` = 10⁻⁹. Por qué no afecta la optimalidad: la menor mejora real posible es 2,1·10⁻⁴ (dos caminos a una celda difieren en 2m + n·√2, y el mínimo viene de la aproximación 3363/2378 de √2), unas 200.000 veces mayor. Por qué filtra el ruido: el mayor ruido medido en g fue 9,1·10⁻¹³, unas 1.100 veces menor. La cota teórica del peor ruido (~7·10⁻⁹) queda sobre 10⁻⁹, pero si se diera solo costaría una reinserción de más, nunca un camino peor. En la muestra, 10⁻⁹, 10⁻⁶ y 10⁻⁴ dieron exactamente las mismas expansiones. La derivación completa va en un anexo.

### 3.3 Estructuras implementadas
Una tabla (estructura, origen, clave, cómo desempata, bytes por entrada) y un párrafo por estructura:
- **BinaryHeap**: `BinaryHeap` de la biblioteca estándar; entrada (clave, contador de inserción, nodo), 64 bytes. Es la referencia.
- **RadixHeap**: crate `radix-heap` 0.4.2 (Pedersen), vendorizado; es de máximo y se usa como de mínimo con `Reverse`.
- **RadixAltRound**: radix heap propio; guarda índices a un vector de nodos y recicla los espacios libres.
- **vEB**: implementación propia para claves de 64 bits; clusters en una tabla hash con un hash rápido para enteros, hojas de 256 bits, mínimo fuera de los clusters como en Cormen et al.; los nodos con la misma clave van en una pila. Detalles en `sobre_vEB.md`.
- **QuickHeap**: crate `quickheap` 0.1.0 (Groot Koerkamp et al.), vendorizado, con AVX2. Solo guarda enteros u64: la clave va en los 32 bits altos y el contador de inserción en los 32 bajos; una tabla aparte lleva del contador al nodo.
- **QuickHeapScalar**: el mismo algoritmo con un backend escalar (una clave por comparación), agregado al crate. Sirve para separar el efecto del algoritmo del efecto de SIMD.
- RadixAlt (radix propio con la f sin redondear) se eliminó porque con el desempate unificado hacía exactamente lo mismo que RadixAltRound. Mencionarlo en una oración.

### 3.4 Clave entera y desempate unificado
- Clave = round(f·2¹⁸) en todas. 2¹⁸ porque QuickHeap necesita la clave en 32 bits: f < 16.384, y el camino más largo de Mazes cuesta 7.583 (con 2²⁰ el límite era 4.096 y no alcanzaba). Con f de la forma P + Q·√2, dos f distintas de este tamaño difieren en al menos ~1,5·10⁻⁴, unas 39 veces el segmento de 3,8·10⁻⁶: el redondeo no junta f distintas y sí borra el ruido de punto flotante.
- Desempate LIFO en todas: entre claves iguales sale el último insertado.
- Por qué no la regla clásica (menor h, o sea mayor g): un radix heap exige que ninguna clave nueva sea menor que la última extraída, y la tupla (f, h) baja justo en los empates. La tupla se compara primero por f y, si f empata, por h. Dentro de una meseta f queda igual y decide h, que siempre baja al avanzar hacia la meta:

  | Nodo | f | h | Tupla (f, h) |
  |---|---|---|---|
  | Padre (recién extraído) | 10 | 6 | (10, 6) |
  | Sucesor hacia la meta | 10 | 5 | (10, 5), menor |

  Ajustar esa clave a la última extraída (`key.max(top)`) borra la h, y los radix heaps terminarían buscando distinto que el resto (ejemplo de `desempate_lifo.md`, sección 3).
- El dilema de la tupla: si en vez de h se usa g, la tupla (f, g) sí crece dentro de la meseta (g aumenta en cada paso) y el radix la acepta, pero ordenar por menor g es lo mismo que ordenar por mayor h, la regla peor (+3,84 % de expansiones en la muestra de DragonAges). Desempatar hacia la meta hace bajar la clave; desempatar alejándose de la meta la hace subir, pero empeora la búsqueda. LIFO evita el dilema porque no pone nada en la clave.
- Esto no es un problema de la heurística. La octil es consistente: es la distancia exacta en la misma grilla sin obstáculos, cumple la desigualdad triangular, y quitar aristas (obstáculos, no cortar esquinas) no rompe h(u) ≤ c(u,v) + h(v). Hay que separar dos problemas:

  | Clave | ¿Baja alguna vez? | Causa | ¿El redondeo lo arregla? |
  |---|---|---|---|
  | f | Sí, por ~10⁻¹³ | Punto flotante (√2 no es exacto) | Sí |
  | (f, h) | Sí, por 1 o √2 | En una meseta h baja lo mismo que sube g | No |

  A* es monótono en f, no en el par (f, h). Mientras más consistente es la heurística, más seguido baja la tupla, porque la meseta se mantiene exactamente.
- Cuándo el radix heap reescribe una clave: solo cuando llega una menor que la última extraída. No ocurre por encontrar un camino mejor: con una heurística consistente, un nodo reinsertado con menor g sigue teniendo f ≥ f del nodo que se está expandiendo (f(v) = g(u) + c + h(v) ≥ g(u) + h(u) = f(u)). Medido en una muestra (4 mapas de DragonAges con 22,9 millones de inserciones y 3 de Mazes con 114,9 millones), lo que se registró en cada inserción fue si su clave quedaba bajo la última extraída:
  - con la f exacta de punto flotante: 31.290 y 60.212 veces, por a lo más 5,7·10⁻¹⁴ y 9,1·10⁻¹³ (ruido numérico);
  - con la clave round(f·2¹⁸): 0 veces, así que el ajuste `key.max(top)` queda solo como resguardo;
  - con una clave (f, h): 3.428.344 y 15.482.400 veces (15 % y 13,5 % de las inserciones).
- Por qué LIFO sí funciona: la clave es solo f, que nunca baja; el orden de llegada lo da la pila del bucket 0 en los radix heaps, el contador en BinaryHeap y QuickHeap, y la pila por clave en el vEB. En la práctica LIFO elige casi siempre el nodo más cercano a la meta: los sucesores entran al final y los diagonales, que bajan más la h, se generan después de los cardinales. En la muestra quedó a 0,17 % de las expansiones de la regla clásica en DragonAges y a menos de 0,01 % en Mazes (medido con BinaryHeap, donde basta cambiar la tupla de la entrada).
- Consecuencia: las seis estructuras expanden los mismos nodos, generan los mismos y devuelven el mismo camino. **[DATO: verificación en la corrida completa]**
- Fuente: `git show 3842e50~1:desempate_lifo.md`.

### 3.5 Conjunto de datos
Tabla por colección:

| Colección | Mapas | Escenarios en .scen | Escenarios corridos |
|---|---|---|---|
| DragonAges (Dragon Age: Origins) | 156 | 155.620 | 155.620 |
| Mazes (laberintos de 512×512) | 60 | 627.000 | 15.698 (1 de cada 40) |

- Por qué se muestrea Mazes: cada búsqueda tarda ~61 ms contra ~7,6 ms en DragonAges (medido con BinaryHeap en una muestra); completo agregaba ~130 h a la corrida. Se toma 1 de cada 40 escenarios de cada archivo, así que entran los 60 mapas y todo el rango de largos.
- Dificultad: el bucket de Moving AI (largo óptimo / 4) se corta en terciles, calculados por separado en cada análisis (General, DragonAges, Mazes).

### 3.6 Métricas y cómo se midieron
Tabla de columnas del TSV (de `src/write_files.rs`) con su unidad. Párrafos:
- **Tiempo total** por búsqueda con `Instant`, en nanosegundos, solo la llamada a A*. **[verificar unidad final en el código]**
- **Tiempo propio de la open**, por grabación y repetición: se corre A* con la open real y se graba qué nodos salieron; luego se repite la misma búsqueda con una open que solo devuelve lo grabado. La diferencia de tiempos es lo que costó la open. Se verifica que la repetición haga las mismas expansiones. En búsquedas muy cortas la resta puede quedar levemente bajo cero por ruido.
- **Memoria de la open**: máximo reservado durante la búsqueda, medido con un allocator global que cuenta bytes y un envoltorio (`Medido`) que atribuye a la open lo que cambia en cada una de sus operaciones. Además, memoria reservada y usada al final, y memoria de la tabla de nodos.
- Expansiones, nodos generados y costo del camino contra el óptimo del `.scen`.
- Equipo: Intel Core i5-10210U, 8 GB, EndeavourOS, un hilo, búsquedas secuenciales. Las seis estructuras se corren seguidas en cada escenario, para que el ruido del equipo (turbo, temperatura, otros programas) las afecte por igual.

### 3.7 Análisis
- `contrast-data.py`: tres análisis (General, DragonAges, Mazes), cada uno en su carpeta.
- Comparación pareada contra BinaryHeap: cada camino de una estructura dividido por el mismo camino en BinaryHeap (curvas de distribución acumulada de esos cocientes).
- Tiempo de la open: media, desviación estándar, intervalo de confianza del 95 %, porcentaje del tiempo de A* (intervalo por método delta) y diferencia pareada contra BinaryHeap con su intervalo.

## 4. Resultados y análisis

Cada subsección: qué pregunta responde, qué figura o tabla la muestra y de dónde salen los números. Nada se escribe antes de la corrida completa.

| Subsección | Pregunta | Figura o tabla | Fuente |
|---|---|---|---|
| 4.1 Verificación | ¿Todas las búsquedas fueron óptimas e idénticas entre estructuras? | Tabla | **[DATO: salida de `print_optimality` de contrast-data.py]** |
| 4.2 Tiempo total | ¿Qué estructura resuelve antes cada búsqueda? | `todos_los_mapas.png`, tabla resumen | **[DATO: resumen_global.csv por grupo]** |
| 4.3 Tiempo de la open | ¿Cuánto del tiempo de A* es la open y cuánto ahorra cada estructura? | `tiempo_open.png`, tabla con IC 95 % | **[DATO: tiempo_open.csv]** |
| 4.4 Dificultad | ¿Cambia el ranking en búsquedas cortas y largas? | `tiempo_por_dificultad.png`, `tiempo_open_por_dificultad.png` | **[DATO: resumen_por_dificultad.csv, tiempo_open_por_dificultad.csv]** |
| 4.5 Memoria | ¿Cuánta memoria reserva cada open y cuánto pesa frente a la tabla de nodos? | `memoria_por_dificultad.png` | **[DATO: resumen_por_dificultad.csv]** |
| 4.6 SIMD | ¿Cuánto aporta AVX2 al quickheap? | QuickHeap vs QuickHeapScalar | **[DATO: tiempo_open.csv]** |
| 4.7 Colecciones | ¿Qué cambia entre DragonAges y Mazes (tamaño de la open, mesetas de f)? | Comparación de los dos análisis | **[DATO: carpetas DragonAges y Mazes]** |

Análisis que hay que hacer con los números en la mano: el límite que pone el porcentaje de la open (si la open es un X % del tiempo, ninguna estructura puede ahorrar más que ese X %), y la relación entre el tamaño de la open y la ventaja de cada estructura.

Hallazgos de corridas anteriores, solo como hipótesis a verificar (se midieron antes del desempate unificado y de la corrección de g, así que no se reportan si no se repiten): la open fue entre 13 y 20 % del tiempo de A*; la open del vEB costó entre 1,5 y 2 veces la de BinaryHeap; QuickHeapScalar fue solo 0,5 a 1,2 % más lento que QuickHeap; el redondeo hizo la open del radix 3,6 % más rápida.

## 5. Discusión y conclusiones

- Respuesta a la pregunta de investigación, con la condición en que vale (colección, dificultad). **[DATO]**
- Por qué: con opens chicas, las constantes y la caché pesan más que la complejidad asintótica; el vEB paga búsquedas en tablas hash por nivel; el radix aprovecha la monotonía; SIMD ayuda poco si la open es chica. Contrastar cada explicación con los datos.
- Memoria: la open es una fracción chica de la memoria total (en el avance, la tabla de nodos ocupó 19 veces más en la mediana), así que mejorar la memoria de la open mueve poco la memoria del algoritmo.
- Aporte metodológico: unificar el desempate para comparar estructuras sobre exactamente el mismo trabajo, y medir el tiempo propio de la open por grabación y repetición.
- Limitaciones: un solo equipo; una corrida por escenario (si no se repite); Mazes muestreado; solo grillas octiles; la clave de 32 bits de QuickHeap limita f a menos de 16.384; la tabla de nodos es una tabla hash y no un arreglo.
- Trabajo futuro: bucket queue de Dial (no se implementó), tabla de nodos como arreglo, repeticiones y más equipos, otras colecciones de Moving AI, AVX-512.
- Cumplimiento de OE1 a OE4, uno por línea.

## Después de las cinco secciones

- **Declaración de uso de IA**: mismo formato que el avance (Claude, vía Claude Code). Además de redacción y revisión, en este proyecto se usó para implementar y revisar código, diseñar las mediciones y analizar resultados. El autor debe confirmar el texto.
- **Referencias** (`referencias.bib`, APA con apacite). Ya verificadas en el avance: ahuja1990, cormen2022, dial1969, edelkamp2012, hart1968, sturtevant2012, anthropic2026. Por agregar desde `Estructuras/informe_estructuras.tex`: Williams (1964), van Emde Boas (1975), Navarro y Paredes (2010), blog y repositorio del quickheap, crate radix-heap. Por verificar antes de citar: Asai y Fukunaga (2017).
- **Anexos**: (A) análisis del desempate y el experimento de reglas, (B) derivación del rango de `CORRECTION`, (C) detalles de implementación del vEB y del QuickHeap.

## Figuras y tablas que se pueden hacer sin datos

| Archivo en `informe/figuras/` | Qué muestra | Base |
|---|---|---|
| `grilla.tex` | Movimientos octiles y esquinas | Copia del avance |
| `interfaz_open.tex` | A* genérico sobre `OpenList` y las seis estructuras | Nuevo (TikZ) |
| `meseta_desempate.tex` | Nodo extraído y sucesores con la misma f: por qué (f, h) baja y la f sola no | Ejemplo de `desempate_lifo.md` |
| `clave_quickheap.tex` | Los 64 bits de una entrada de QuickHeap: clave y contador | Nuevo (TikZ) |
| `grabacion_repeticion.tex` | Esquema de la medición del tiempo de la open | Nuevo (TikZ) |
| Tabla de estructuras | Origen, clave, desempate y bytes por entrada | Sección 3.3 |
| Tabla de colecciones | Mapas y escenarios | Sección 3.5 |
| Tabla de métricas | Columnas del TSV con su unidad | `src/write_files.rs` |
