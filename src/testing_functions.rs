use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};
use rand::{self, RngExt};
use crate::{CustomMap, a_star::{Coords, SearchNode, a_star}, closed_set::ClosedSet, distances_types::{self, octile_distance}, timed::{self, Timed}, hasher::CoordBuild, judy::Judy, judy_rapido::JudyRapido, robin_hood::RobinHood, map_visualization, memory_counter::{Medido, SinTamanos}, open_time::{Cronometrado, calibrar_reloj}, open_list::{BinaryHeapOpen, OpenList, QuickHeapOpen, QuickHeapScalarOpen, RadixAltRoundOpen, RadixHeapOpen, VebOpen}, read_files::{MapStats, decode_scen, read_folders, read_lines, read_map}, search_functions::{search_all_valid_coords, search_valid_coords}, write_files};
#[allow(dead_code)]
pub fn test_astar(map:&mut CustomMap, test_atempts: usize)->Vec<(u128, Vec<(u32, u32)>)>{
    let test_coords = search_valid_coords(map, 15);
    let mut end_test:Vec<(u128, Vec<(u32, u32)>)> = Vec::with_capacity(test_atempts);
    for _i in 0..test_atempts{
        let start = test_coords[(rand::rng().random::<u32>() % 15) as usize];
        let goal = test_coords[(rand::rng().random::<u32>() % 15) as usize];
        let star_time = Instant::now();
        let astar_results = a_star::<BinaryHeapOpen, HashMap<Coords, SearchNode>, _>(start, goal, map, distances_types::octile_distance);
        let finish = star_time.elapsed();
        end_test.push((finish.as_millis(), astar_results.unwrap().path));
    }
    return end_test;
}

//cada colección de mapas es una subcarpeta con el mismo nombre en maps/ y en test_data/
//(ej. maps/Starcraft/x.map y test_data/Starcraft/x.map.scen)
const MAPS_DIR: &str = "maps";
const SCEN_DIR: &str = "test_data";

//colecciones que están en test_data/ pero no se corren: Mazes no va en el informe
const EXCLUIDAS: &[&str] = &["Mazes"];

//de cada .scen se corre 1 escenario de cada `paso`; las colecciones que no están acá van completas.
//Hoy van todas completas (el informe exige correr todos los escenarios)
const MUESTREO: &[(&str, usize)] = &[];

fn paso_de(coleccion: &str) -> usize {
    MUESTREO.iter().find(|(nombre, _)| *nombre == coleccion).map_or(1, |&(_, paso)| paso)
}

//qué corridas se hacen, en orden, y dónde queda cada cosa (ver write_files.rs):
//- test_result/busquedas: lo que no cambia entre corridas (camino, expansiones, memoria). Lo escribe
//  una corrida Completa
//- test_result/<carpeta>: los tiempos de esa corrida. Completa = tiempo total y tiempo de la open con
//  cronómetro; SoloBusqueda = solo el tiempo total de la búsqueda limpia
//Del 26 al 30 de noviembre se corrieron ("corrida_1", Completa), ("corrida_2", SoloBusqueda) y
//("corrida_3", SoloBusqueda), pero con dos copias del programa en paralelo, así que sus tiempos se
//midieron compitiendo por la CPU. El 30 de noviembre se empezó ("limpia", SoloBusqueda) con una sola
//copia y se detuvo a propósito tras 9 mapas. Para tener el tiempo total y el de la open a tiempo para
//el informe, se corre una sola pasada con cronómetro por búsqueda (Modo::Cronometrada)
const CORRIDAS: &[(&str, Modo)] = &[("cronometrada", Modo::Cronometrada)];
const RESULTADOS: &str = "test_result";
const BUSQUEDAS: &str = "test_result/busquedas";
//mientras el programa corre, este archivo guarda su número de proceso (ver tomar_candado)
const CANDADO: &str = "test_result/EN_CURSO";

//las estructuras que se comparan, en el orden en que corren en cada escenario
const ESTRUCTURAS: [&str; 6] = [
    <BinaryHeapOpen as OpenList>::NAME,
    <RadixHeapOpen as OpenList>::NAME,
    <RadixAltRoundOpen as OpenList>::NAME,
    <VebOpen as OpenList>::NAME,
    <QuickHeapOpen as OpenList>::NAME,
    <QuickHeapScalarOpen as OpenList>::NAME,
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    //búsqueda limpia (tiempo total y memoria) más una pasada con cronómetro (tiempo de la open)
    Completa,
    //solo la búsqueda limpia
    SoloBusqueda,
    //solo la pasada con cronómetro: da el tiempo total (algo inflado por las lecturas del reloj) y el
    //tiempo de la open en la misma búsqueda. No escribe busquedas
    Cronometrada,
}

//true si a este mapa le falta algo en alguna estructura, en alguna de las `carpetas` que escribe la
//corrida. Un mapa a medias (la corrida se cortó mientras se escribía) se borra entero, en todas las
//estructuras y esas carpetas, para correrlo de nuevo: así, al relanzar, la corrida sigue donde iba
fn mapa_pendiente(carpetas: &[String], nombres: &[String], destino: &str, escenarios: usize) -> bool {
    let rutas: Vec<String> = carpetas.iter()
        .flat_map(|carpeta| nombres.iter().map(move |e| format!("{carpeta}/{e}/{destino}.tsv")))
        .collect();
    //el encabezado más una fila por escenario, cada una terminada en salto de línea
    let completo = |ruta: &String| {
        fs::read(ruta).is_ok_and(|bytes| bytes.iter().filter(|&&c| c == b'\n').count() == escenarios + 1)
    };
    if rutas.iter().all(completo) {
        return false;
    }
    for ruta in &rutas {
        let _ = fs::remove_file(ruta);
    }
    true
}

//carga cada mapa con escenarios y le pasa a `correr` sus escenarios (ya muestreados), uno por uno,
//junto con "colección/archivo.scen", que es donde van sus resultados dentro de cada estructura, y
//el número del escenario en el .scen (desde 0, sin la línea de la versión).
//Se salta los mapas que ya están completos en `carpetas` y anota el avance en salida/progreso.txt
fn recorrer_escenarios(map: &mut CustomMap, salida: &str, carpetas: &[String], nombres: &[String], mut correr: impl FnMut(&CustomMap, MapStats, &str, usize)) {
    let inicio = Instant::now();
    fs::create_dir_all(salida).expect("no se pudo crear la carpeta de la corrida");
    let mut progreso = fs::OpenOptions::new().create(true).append(true)
        .open(format!("{salida}/progreso.txt")).expect("no se pudo abrir progreso.txt");
    let mut anotar = |texto: String| {
        println!("{texto}");
        let _ = std::io::Write::write_all(&mut progreso, format!("{texto}\n").as_bytes());
    };

    let mut colecciones: Vec<String> = read_folders(SCEN_DIR).into_iter()
        .filter(|nombre| Path::new(SCEN_DIR).join(nombre).is_dir() && !EXCLUIDAS.contains(&nombre.as_str()))
        .collect();
    colecciones.sort();
    for coleccion in colecciones {
        let maps = read_folders(&format!("{MAPS_DIR}/{coleccion}"));
        let paso = paso_de(&coleccion);
        //en orden alfabético, para que todas las corridas recorran los mapas igual
        let mut scen_files: Vec<String> = read_folders(&format!("{SCEN_DIR}/{coleccion}")).into_iter().collect();
        scen_files.sort();
        for scen_file in scen_files {
            let Some(map_name) = scen_file.strip_suffix(".scen") else {
                panic!("{SCEN_DIR}/{coleccion}/{scen_file} no es un .scen, probablemente estás leyendo el directorio equivocado");
            };
            if !maps.contains(map_name) {
                anotar(format!("No se encontró el mapa {MAPS_DIR}/{coleccion}/{map_name}."));
                continue;
            }
            //la primera línea del .scen es la versión del formato
            let escenarios = read_lines(&format!("{SCEN_DIR}/{coleccion}/{scen_file}"));
            let destino = format!("{coleccion}/{scen_file}");
            if !mapa_pendiente(carpetas, nombres, &destino, escenarios.len().saturating_sub(1).div_ceil(paso)) {
                anotar(format!("Ya estaba: {coleccion}/{map_name}"));
                continue;
            }
            *map = [[false; 2048]; 2048];
            read_map(map, &format!("{MAPS_DIR}/{coleccion}/{map_name}"));
            for (escenario, line) in escenarios.into_iter().skip(1).enumerate().step_by(paso) {
                correr(map, decode_scen(line), &destino, escenario);
            }
            let minutos = inicio.elapsed().as_secs() / 60;
            anotar(format!("Finish map: {coleccion}/{map_name} ({} h {:02} min)", minutos / 60, minutos % 60));
        }
    }
}

//`nombre` es la subcarpeta de resultados: solo el de la open si el closed es el HashMap de siempre (así
//siguen valiendo las corridas ya hechas), o "open+closed" en las combinaciones (ver nombre_combo)
fn run_map_struct_save<OpenType, CloseType>(map: &CustomMap, stats: MapStats, destino: &str, escenario: usize, salida: &str, modo: Modo, nombre: &str)
where OpenType: OpenList, CloseType: ClosedSet,
{
    //una sola pasada, con cronómetro en cada operación de la open (ver Cronometrado en open_time.rs).
    //Su tiempo total queda algo inflado por las lecturas del reloj (~16 ns por cada una), pero sale de
    //la misma búsqueda que el tiempo de la open. SinTamanos deja fuera del tiempo el cálculo de los
    //tamaños de la open al llegar a la meta (en el vEB recorre toda la estructura); la memoria ya
    //está en test_result/busquedas
    if modo == Modo::Cronometrada {
        //la calibración va antes de empezar a contar el tiempo total
        let reloj_ns = calibrar_reloj();
        let star_time = Instant::now();
        let cronometrada = a_star::<SinTamanos<Cronometrado<OpenType>>, CloseType, _>(
            stats.start,
            stats.goal,
            map,
            octile_distance
        ).unwrap();
        let execution_time = star_time.elapsed().as_nanos();
        let cronometro = cronometrada.open.inner();
        write_files::escribir_tiempo(
            format!("{salida}/{nombre}/{destino}"),
            escenario,
            stats.start,
            stats.goal,
            cronometrada.expansions,
            execution_time,
            Some((cronometro.ns(), cronometro.intervalos(), reloj_ns)),
        );
        return;
    }

    //1. búsqueda limpia, cronometrada entera: es el tiempo total (execution_time). La open va
    //envuelta en Medido, que registra el máximo de memoria que reservó (su costo no se nota en el
    //tiempo), y en SinTamanos, para que calcular sus tamaños al llegar a la meta no entre en el
    //tiempo (ver memory_counter.rs)
    let star_time = Instant::now();
    let mut astar_data = a_star::<SinTamanos<Medido<OpenType>>, CloseType, _>(
        stats.start,
        stats.goal,
        map,
        octile_distance
    ).unwrap();
    let execution_time = star_time.elapsed().as_nanos();
    let open_peak_bytes = astar_data.open.inner().peak_bytes();

    //2. solo en la corrida completa: la misma búsqueda otra vez, con cronómetro en cada operación de
    //la open (ver Cronometrado en open_time.rs). Su tiempo total no se usa: el cronómetro lo alarga
    let cronometro = if modo == Modo::Completa {
        //la tabla de nodos de la búsqueda limpia (varios MB) ya se liberó al terminar a_star (el close
        //no viaja en el resultado): su tamaño quedó en close_bytes
        //lo mismo con la open de la búsqueda limpia (su máximo de memoria ya quedó guardado): así la
        //open cronometrada no paga pedirle memoria nueva al sistema
        drop(std::mem::take(&mut astar_data.open));
        let reloj_ns = calibrar_reloj();
        let cronometrada = a_star::<Cronometrado<OpenType>, CloseType, _>(
            stats.start,
            stats.goal,
            map,
            octile_distance
        ).unwrap();
        //tiene que ser la misma búsqueda; si no, el tiempo de la open no le corresponde
        assert_eq!(astar_data.expansions, cronometrada.expansions, "la pasada con cronómetro no reprodujo la búsqueda de {nombre}");
        //los tamaños de la open al llegar a la meta salen de esta pasada: en la limpia, SinTamanos
        //los dejó en 0
        astar_data.open_bytes = cronometrada.open_bytes;
        astar_data.open_used_bytes = cronometrada.open_used_bytes;
        Some((cronometrada.open.ns(), cronometrada.open.intervalos(), reloj_ns))
    } else {
        None
    };

    //lo que no cambia entre corridas se escribe una sola vez, en la corrida completa
    if modo == Modo::Completa {
        write_files::escribir_busqueda(
            format!("{BUSQUEDAS}/{nombre}/{destino}"),
            escenario,
            stats.start,
            stats.goal,
            stats.distance,
            &astar_data,
            open_peak_bytes,
        );
    }
    write_files::escribir_tiempo(
        format!("{salida}/{nombre}/{destino}"),
        escenario,
        stats.start,
        stats.goal,
        astar_data.expansions,
        execution_time,
        cronometro,
    );
}

//corrida de siempre: la open cambia y el closed es el HashMap
fn run_open_struct_save<OpenType: OpenList>(map: &CustomMap, stats: MapStats, destino: &str, escenario: usize, salida: &str, modo: Modo) {
    run_map_struct_save::<OpenType, HashMap<Coords, SearchNode>>(map, stats, destino, escenario, salida, modo, OpenType::NAME);
}

//Impide que corran dos copias del programa a la vez sobre test_result: las dos escribirían en los
//mismos archivos y competirían por la CPU (pasó en la corrida del 26 al 30 de noviembre). Crea
//CANDADO con el número de proceso; si ya existe y ese proceso sigue vivo, termina el programa. Si el
//proceso ya no existe (la copia anterior se cortó), el candado quedó huérfano y se reemplaza.
//create_new crea el archivo solo si no existe, en un paso, así que dos copias lanzadas al mismo
//tiempo no pueden pasar las dos
fn tomar_candado() {
    fs::create_dir_all(RESULTADOS).expect("no se pudo crear la carpeta de resultados");
    for _ in 0..2 {
        match fs::OpenOptions::new().write(true).create_new(true).open(CANDADO) {
            Ok(mut archivo) => {
                std::io::Write::write_all(&mut archivo, std::process::id().to_string().as_bytes())
                    .expect("no se pudo escribir el candado");
                return;
            }
            Err(_) => {
                let pid = fs::read_to_string(CANDADO).unwrap_or_default();
                //el proceso sigue vivo si /proc/<pid> existe y es este mismo programa (Linux)
                let vivo = fs::read_to_string(format!("/proc/{}/comm", pid.trim()))
                    .is_ok_and(|nombre| nombre.starts_with("SearchAlgorithm"));
                if vivo {
                    eprintln!("Ya hay una copia del programa corriendo (proceso {}). Si no es así, borra {CANDADO}.", pid.trim());
                    std::process::exit(1);
                }
                println!("Candado huérfano del proceso {}: se reemplaza", pid.trim());
                let _ = fs::remove_file(CANDADO);
            }
        }
    }
    panic!("no se pudo tomar el candado {CANDADO}");
}

//corre las CORRIDAS, una después de otra. Una corrida terminada deja el archivo TERMINADA en su
//carpeta; al relanzar el programa se salta las terminadas y sigue la que quedó a medias desde el
//mapa en que iba
pub fn correr_corridas(map: &mut CustomMap) {
    tomar_candado();
    for &(carpeta, modo) in CORRIDAS {
        let salida = format!("{RESULTADOS}/{carpeta}");
        let marca = format!("{salida}/TERMINADA");
        if Path::new(&marca).exists() {
            println!("Corrida {carpeta}: ya estaba terminada");
            continue;
        }
        println!("Corrida {carpeta} ({modo:?}) en {salida}");
        let inicio = Instant::now();
        test_structur_per_map(map, &salida, modo);
        let minutos = inicio.elapsed().as_secs() / 60;
        fs::write(&marca, format!("{modo:?}, {} h {:02} min desde el último lanzamiento\n", minutos / 60, minutos % 60))
            .expect("no se pudo escribir TERMINADA");
        println!("Corrida {carpeta} terminada");
    }
    let _ = fs::remove_file(CANDADO);
}

pub fn test_structur_per_map(map: &mut CustomMap, salida: &str, modo: Modo) {
    //la corrida completa escribe también las búsquedas; las otras, solo sus tiempos
    let carpetas = match modo {
        Modo::Completa => vec![BUSQUEDAS.to_string(), salida.to_string()],
        Modo::SoloBusqueda | Modo::Cronometrada => vec![salida.to_string()],
    };
    let nombres: Vec<String> = ESTRUCTURAS.iter().map(|e| e.to_string()).collect();
    recorrer_escenarios(map, salida, &carpetas, &nombres, |map, stats, destino, escenario| {
        run_open_struct_save::<BinaryHeapOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<RadixHeapOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<RadixAltRoundOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<VebOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<QuickHeapOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<QuickHeapScalarOpen>(map, stats, destino, escenario, salida, modo); // el mismo QuickHeap sin SIMD
    });
    //para dibujar cada búsqueda (hay que traer astar_data y el ancho/alto que devuelve read_map):
            /*
            let ouput_path = format!("generated_output/{}-{}_{}-{}_{}.png",
                &scen_files,
                stats.start.0,
                stats.start.1,
                stats.goal.0,
                stats.goal.1
            );
            map_visualization::visualize_final_state(
                map,
                width, height,
                &astar_data.open, &astar_data.close,
                stats.start, stats.goal,
                &astar_data.path,
                4,
                &ouput_path
            );
            */
}

//Nombre de la subcarpeta de resultados de una combinación, p. ej. "quick-heap+robin_hood"
fn nombre_combo<O: OpenList, C: ClosedSet>() -> String {
    format!("{}+{}", O::NAME, C::NAME)
}

//Corre cada par (open, closed) de la lista sobre todos los escenarios. De una sola lista salen tanto
//los nombres que usa el reinicio (mapa_pendiente) como las llamadas, así que no pueden desincronizarse
macro_rules! correr_pares {
    ($map:expr, $salida:expr, $modo:expr, [$(($o:ty, $c:ty)),+ $(,)?]) => {{
        let salida: &str = $salida;
        let modo: Modo = $modo;
        let carpetas = match modo {
            Modo::Completa => vec![BUSQUEDAS.to_string(), salida.to_string()],
            Modo::SoloBusqueda | Modo::Cronometrada => vec![salida.to_string()],
        };
        let nombres: Vec<String> = vec![$(nombre_combo::<$o, $c>()),+];
        recorrer_escenarios($map, salida, &carpetas, &nombres, |map, stats, destino, escenario| {
            $( run_map_struct_save::<$o, $c>(map, stats, destino, escenario, salida, modo, &nombre_combo::<$o, $c>()); )+
        });
    }};
}

//Como correr_corridas, pero con pares (open, closed). Deja los resultados en test_result/<carpeta>/<open>+<closed>/
//y marca la corrida con TERMINADA. Uso: correr_combinaciones(&mut array, "combinaciones", Modo::Cronometrada)
pub fn correr_combinaciones(map: &mut CustomMap, carpeta: &str, modo: Modo) {
    tomar_candado();
    let salida = format!("{RESULTADOS}/{carpeta}");
    let marca = format!("{salida}/TERMINADA");
    if Path::new(&marca).exists() {
        println!("Combinaciones {carpeta}: ya estaban terminadas");
        let _ = fs::remove_file(CANDADO);
        return;
    }
    let inicio = Instant::now();
    //editar acá los pares que se quieren comparar
    correr_pares!(map, &salida, modo, [
        (BinaryHeapOpen, HashMap<Coords, SearchNode>),
        (QuickHeapOpen, RobinHood),
        (QuickHeapOpen, HashMap<Coords, SearchNode, CoordBuild>),
        (RadixAltRoundOpen, RobinHood),
        (RadixAltRoundOpen, HashMap<Coords, SearchNode, CoordBuild>),
    ]);
    let minutos = inicio.elapsed().as_secs() / 60;
    fs::write(&marca, format!("{modo:?}, {} h {:02} min desde el último lanzamiento\n", minutos / 60, minutos % 60))
        .expect("no se pudo escribir TERMINADA");
    let _ = fs::remove_file(CANDADO);
}

//################ pipeline del closed (ver timed.rs, closed_set.rs y write_files::create_stat_file) ################
//usa BinaryHeapOpen como open y octile_distance, como el resto de las corridas
pub const GRUPOS: [(&str, &str, &str); 3] = [
    ("tradicionales", "test_data", "maps"),
    ("laberintos", "maze_scen", "maps"),
    ("terrain", "terrain_scen", "maps"),
];

pub fn carpetas_grupo(grupo: &str) -> (&'static str, &'static str) {
    for (g, scen_dir, maps_dir) in GRUPOS {
        if g == grupo {
            return (scen_dir, maps_dir);
        }
    }
    panic!("grupo desconocido: {}", grupo);
}

pub fn test_all_valid_points(map: &mut CustomMap) -> Vec<(u128, Vec<(u32, u32)>)> {
    let test_coords = search_all_valid_coords(map);
    let mut end_test: Vec<(u128, Vec<(u32, u32)>)> = Vec::new();
    for (i, start) in test_coords.iter().enumerate() {
        for goal in &test_coords[i..] {
            let star_time = Instant::now();
            let astar_results = a_star::<BinaryHeapOpen, HashMap<Coords, SearchNode>, _>(*start, *goal, map, distances_types::octile_distance).unwrap();
            let finish = star_time.elapsed();
            end_test.push((finish.as_millis(), astar_results.path));
        }
    }
    return end_test;
}

// `C` es la estructura del closed y `label` el nombre de la subcarpeta en test_result/
// Marcas de "mapa completo": test_result/<estructura>/completos_<carpeta>.txt
// Permiten continuar una corrida cortada sin repetir los mapas ya terminados.
fn leer_completos(ruta: &str) -> HashSet<String> {
    std::fs::read_to_string(ruta)
        .map(|s| s.lines().map(String::from).collect::<HashSet<String>>())
        .unwrap_or_default()
}

fn marcar_completo(ruta: &str, scen: &str) {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(ruta).unwrap();
    let _ = writeln!(f, "{}", scen);
}

pub fn test_astar_correctnes<C: ClosedSet>(map: &mut CustomMap, label: &str, grupo: &str, repeticion: u32, reanudar: bool) {
    let (scen_dir, maps_dir) = carpetas_grupo(grupo);
    if !std::path::Path::new(scen_dir).is_dir() {
        println!("No existe la carpeta {}: no se puede correr el grupo {}", scen_dir, grupo);
        return;
    }
    let salida = if repeticion <= 1 { grupo.to_string() } else { format!("{}_{}", grupo, repeticion) };
    let destino = format!("{}/{}", label, salida);
    let completos = format!("test_result/{}/completos_{}.txt", label, salida);
    let _ = std::fs::create_dir_all(format!("test_result/{}", label));

    if !reanudar {
        let _ = std::fs::remove_dir_all(format!("test_result/{}", destino));
        let _ = std::fs::remove_file(&completos);
    }
    let hechos = leer_completos(&completos);

    let sobrecosto = timed::calibrar();
    println!("[{} · {}] sobrecosto del cronómetro: {:.1} ns por medición", label, salida, sobrecosto);

    let maps = read_folders(maps_dir);
    let mut escenarios: Vec<String> = read_folders(scen_dir).into_iter().collect();
    escenarios.sort();
    let total = escenarios.len();

    for (i, scen_files) in escenarios.iter().enumerate() {
        let data_compare = match scen_files.strip_suffix(".scen") {
            Some(data) => data,
            None => {
                println!("Se omite {} (no es un .scen)", scen_files);
                continue;
            }
        };
        let maptowork = match maps.get(data_compare) {
            Some(working_map) => working_map,
            None => {
                println!("No se encontró el mapa de {}.", scen_files);
                continue;
            }
        };
        if hechos.contains(scen_files) {
            println!("[{} · {}] ({}/{}) {} ya completo, se omite", label, salida, i + 1, total, scen_files);
            continue;
        }
        println!("[{} · {}] ({}/{}) {}", label, salida, i + 1, total, scen_files);

        // se descartan las filas parciales de una corrida cortada
        let _ = std::fs::remove_file(format!("test_result/{}/{}.tsv", destino, scen_files));

        let map_dir = format!("{}/{}", maps_dir, maptowork);
        let data_in_dir = format!("{}/{}", scen_dir, scen_files);
        let (_height, _width) = read_map(map, &map_dir);
        let mut first_line = true;
        for line in read_lines(&data_in_dir) {
            if first_line {
                first_line = false;
                continue;
            }
            if line.trim().is_empty() {
                continue;
            }
            let stats = decode_scen(line);

            // corrida limpia: mide execution_time
            let star_time = Instant::now();
            let astar_data = match a_star::<BinaryHeapOpen, C, _>(stats.start, stats.goal, map, octile_distance) {
                Some(d) => d,
                None => {
                    println!("Sin camino en {}: {:?} -> {:?}", scen_files, stats.start, stats.goal);
                    continue;
                }
            };
            let finish = star_time.elapsed().as_micros();

            // segunda corrida: cronómetro en cada get e insert del Closed
            timed::reset_stats();
            let _ = a_star::<BinaryHeapOpen, Timed<C>, _>(stats.start, stats.goal, map, octile_distance);
            let closed = timed::take_stats();

            write_files::create_stat_file(
                &destino,
                scen_files.clone(),
                stats.start,
                stats.goal,
                stats.distance,
                &astar_data,
                finish,
                closed,
            );
        }
        marcar_completo(&completos, scen_files);
    }
}

pub fn test_one_map<C: ClosedSet>(map: &mut CustomMap, label: &str, grupo: &str, scen_name: &str) {
    timed::calibrar();
    let (scen_dir, maps_dir) = carpetas_grupo(grupo);
    let map_name = scen_name.strip_suffix(".scen").expect("el nombre debe terminar en .scen");
    let map_dir = format!("{}/{}", maps_dir, map_name);
    let data_in_dir = format!("{}/{}", scen_dir, scen_name);
    let destino = format!("{}/{}", label, grupo);

    // borra el resultado anterior para no duplicar filas
    let _ = std::fs::remove_file(format!("test_result/{}/{}.tsv", destino, scen_name));

    let (_height, _width) = read_map(map, &map_dir);
    for (i, line) in read_lines(&data_in_dir).into_iter().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let stats = decode_scen(line);
        let star_time = Instant::now();
        let astar_data = match a_star::<BinaryHeapOpen, C, _>(stats.start, stats.goal, map, octile_distance) {
            Some(d) => d,
            None => {
                println!("Sin camino en {}: {:?} -> {:?}", scen_name, stats.start, stats.goal);
                continue;
            }
        };
        let finish = star_time.elapsed().as_micros();

        timed::reset_stats();
        let _ = a_star::<BinaryHeapOpen, Timed<C>, _>(stats.start, stats.goal, map, octile_distance);
        let closed = timed::take_stats();

        write_files::create_stat_file(
            &destino,
            scen_name.to_string(),
            stats.start,
            stats.goal,
            stats.distance,
            &astar_data,
            finish,
            closed,
        );
    }
}
