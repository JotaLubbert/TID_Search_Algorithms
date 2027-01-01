# A* con distintas estructuras para la open y el closed

A* sobre grillas de 8 vecinos (sin corner cutting, heurística octil) con mapas de [movingai.com](https://movingai.com/benchmarks/grids.html). El algoritmo es uno solo y genérico: la open y el closed se eligen como parámetros de tipo, así que cada estructura se mide haciendo exactamente la misma búsqueda.

## Estructura

```
src/
  main.rs              elige qué corrida se hace (las demás quedan comentadas)
  a_star.rs            el algoritmo, SearchNode y AStarResults
  heuristicas.rs       octil (la que se usa) y euclidiana
  open/                trait OpenList y sus implementaciones
    mod.rs             BinaryHeap, RadixHeap (crate), RadixAltRound, vEB, QuickHeap (AVX2, AVX-512 y escalar)
    radix_alt.rs       radix heap propio con máscara de buckets no vacíos
    veb.rs             árbol de van Emde Boas
  closed/              trait ClosedSet y sus implementaciones
    mod.rs             HashMap con SipHash y con el hash de Robin Hood
    robin_hood.rs      tabla Robin Hood propia
    hasher.rs          el hash de Robin Hood como Hasher para HashMap
    judy.rs            arreglo Judy
    judy_rapido.rs     variante de Judy que pide memoria en bloques más grandes
    direct_addressing.rs  direccionamiento directo por bloques de 16 a 2048 de lado
  medicion/            envoltorios que miden sin cambiar la estructura
    memoria.rs         allocator que cuenta bytes, Medido, SinTamanos y el tamaño de un HashMap
    tiempo_open.rs     medición por resta del tiempo de la open (Grabado, Repeticion)
  experimentos/        lo que se llama desde main
    corridas_open.rs   corridas de la open, reanudables, y pares open + closed
    corridas_closed.rs corridas del closed
    benchmark_closed.rs  comparaciones rápidas del closed por consola
  archivos/
    lectura.rs         lee .map y .scen
    escritura.rs       escribe los .tsv de resultados
  visualizacion.rs     dibuja una búsqueda en PNG (para depurar, no lo usa ninguna corrida)
vendor/
  radix-heap/          crate radix-heap, se mide tal cual
  quickheap/           QuickHeap con un backend escalar agregado para compararlo sin SIMD
maps/                  mapas por colección (DragonAges, Starcraft, Mazes...); test_data/ tiene sus .scen
scripts/               análisis en Python de los resultados
```

## Cómo correr

Los escenarios no van en el repo. Hay que bajar los `.scen` de movingai y dejarlos en `test_data/<colección>/`, con el mismo nombre de subcarpeta que en `maps/` (por ejemplo `maps/Starcraft/x.map` y `test_data/Starcraft/x.map.scen`).

```
cargo run --release
```

En debug el programa se niega a correr, porque los tiempos no serían comparables. Si se compila en una CPU con AVX-512 (`target-cpu=native` en el cluster), las corridas agregan `quick-heap-avx512`; en una CPU sin AVX-512 esa estructura no corre. Para compilar para el cluster desde otra máquina hay que indicar su CPU y el `--target`, para que las dependencias que se compilan y ejecutan durante la compilación no usen AVX-512: `RUSTFLAGS="-C target-cpu=icelake-server" cargo build --release --target x86_64-unknown-linux-gnu` (el binario queda en `target/x86_64-unknown-linux-gnu/release/`). Sin argumentos, el programa hace la corrida que está en `main.rs`. Las corridas de la open se pueden cortar y relanzar: siguen desde el mapa en que iban, y un candado en `test_result/EN_CURSO` impide que corran dos copias a la vez.

### Una combinación por línea de comandos (cluster)

Con argumentos se corre una sola combinación de open y closed, sin recompilar:

```
./target/release/SearchAlgorithms --open quick-heap --closed judy --salida cluster_1 [--modo resta|traza|ambos|solo-busqueda|completa] [--coleccion Starcraft] [--estimar [n]]
```

`--help` lista los nombres válidos. Los resultados quedan en `test_result/<salida>/<open>+<closed>/`, junto con el progreso, el candado (`EN_CURSO`) y la marca de terminada (`TERMINADA`) de esa combinación; con `--coleccion`, esos tres archivos llevan el nombre de la colección. Así se pueden lanzar varias combinaciones, o varias colecciones de una misma combinación, en trabajos distintos sin que se pisen. Una corrida se relanza con el mismo `--modo` con que empezó: si en la salida ya hay resultados o una marca de terminada de otro modo, el programa se detiene sin borrar nada. El candado guarda el nodo: si lo dejó otro nodo, el programa no puede saber si sigue corriendo y pide borrarlo a mano. Todos los modos menos `solo-busqueda` guardan también la búsqueda de cada escenario (distancia esperada y encontrada, camino, expansiones, nodos generados y memoria de la open y del closed). Con `resta`, `traza` y `ambos` van a `test_result/<salida>/busquedas/<open>+<closed>/`, así dos corridas con distinta `--salida` no escriben en los mismos archivos; con `--modo completa`, a `test_result/busquedas/<open>+<closed>/`, como en la corrida de siempre. Una corrida de `resta`, `traza` o `ambos` empezada antes de este cambio no tiene búsquedas: al relanzarla, el programa rehace todos sus mapas.

El modo por defecto es `resta`, el mismo de la corrida sin argumentos (que escribe en `test_result/resta/`): además del tiempo de la búsqueda limpia (`execution_time`), corre tres pasadas más y guarda su tiempo en `real_ns`, `sin_open_ns` y `sin_open_ni_closed_ns`. El tiempo de la open es `real_ns − sin_open_ns` y el del closed, `sin_open_ns − sin_open_ni_closed_ns` (ver `src/medicion/tiempo_open.rs` y `tiempo_closed.rs`). En una búsqueda corta la resta puede dar negativa por ruido: conviene sumar o promediar por mapa o colección, sin recortar a 0. `solo-busqueda` corre solo la búsqueda limpia y guarda solo su tiempo.

`traza` mide lo mismo de otra forma (ver `src/medicion/traza.rs`): graba las operaciones que A* le hace a la open y al closed y las repite sobre cada estructura sola, y guarda el tiempo de cada repetición en `traza_open_ns` y `traza_closed_ns`. Es más barata que la resta, pero no captura lo que la estructura le cuesta al resto de A* por la caché, así que da tiempos menores. `ambos` guarda las dos cosas. Sin `--coleccion` se corren todas las colecciones de `test_data/`.

Para saber cuánto va a tardar antes de lanzar, se agrega `--estimar [n]` al mismo comando. No corre la corrida: de cada mapa que le falta corre `n` escenarios (10 por defecto, mínimo 2) repartidos a lo largo del `.scen`, con todas las pasadas, y estima el tiempo de cada modo (solo búsqueda, resta, traza y ambos) por colección, incluido escribir y comprimir las búsquedas en los modos que las guardan, con un margen del 95 %. Antes de medir calienta la CPU 30 s, porque una CPU desocupada corre un rato en turbo y la estimación saldría corta. No escribe resultados ni toma el candado, y los mapas ya completos no cuentan. Deja en `test_result/<salida>/<open>+<closed>/` el archivo `estimacion.tsv` (una fila por mapa) y `estimacion_muestra.tsv` (los tiempos de cada pasada de cada escenario de la muestra). La estimación vale para la máquina donde se corre: en el cluster hay que correrla en el mismo tipo de nodo. Para el total de todas las combinaciones se estima cada una (por ejemplo, un trabajo por combinación) y se suman con `python scripts/resumir-estimacion.py <salida> [--trabajos N]`, que también aproxima el tiempo de reloj con N trabajos en paralelo.

## Análisis

Los scripts se corren desde la raíz del repo y leen `test_result/`:

1. `scripts/deduplicar-busquedas.py` limpia `test_result/busquedas/` y deja el resultado en `test_result/busquedas_unicas/`.
2. `scripts/analisis-informe.py` arma las tablas y figuras del informe en `generated_output/`.
3. `scripts/validar-distancias.py` revisa que la distancia encontrada coincida con la del `.scen`.

Los dos primeros toman los tiempos de `test_result/solo_busqueda/` (la corrida sin argumentos); con `--tiempos DIR` se usa otra carpeta.
