//Corridas de la open: A* con el closed de siempre (HashMap) o con pares (open, closed), sobre todos
//los escenarios de test_data/. Se pueden cortar y relanzar: siguen desde el mapa en que iban.
//correr_combo corre una sola combinación elegida por línea de comandos (ver cli.rs).
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use crate::a_star::CustomMap;
use crate::a_star::{Coords, SearchNode, a_star};
use crate::archivos::escritura;
use crate::archivos::lectura::{MapStats, decode_scen, read_folders, read_lines, read_map};
use crate::cli::{self, Arguments};
use crate::closed::ClosedSet;
use crate::closed::direct_addressing::{Direct, Direct16, Direct32, Direct64, Direct128};
use crate::closed::hasher::CoordBuild;
use crate::closed::judy::Judy;
use crate::closed::judy_rapido::JudyRapido;
use crate::closed::robin_hood::RobinHood;
use crate::heuristicas::octile_distance;
use crate::medicion::memoria::{Medido, SinTamanos};
use crate::medicion::tiempo_closed::{GrabadoClosed, RepeticionClosed};
use crate::medicion::tiempo_open::{Grabado, Repeticion};
use crate::medicion::traza::{GrabaClosed, GrabaOpen, Traza, reproducir_closed, reproducir_open};
use crate::open::{BinaryHeapOpen, OpenList, QuickHeapAvx512Open, QuickHeapOpen, QuickHeapScalarOpen, RadixAltRoundOpen, RadixHeapOpen, VebOpen};

//cada colección de mapas es una subcarpeta con el mismo nombre en maps/ y en test_data/
//(ej. maps/Starcraft/x.map y test_data/Starcraft/x.map.scen)
const MAPS_DIR: &str = "maps";
const SCEN_DIR: &str = "test_data";

//colecciones que están en test_data/ pero no se corren (salvo con --coleccion). Hoy se corren todas;
//para el informe se excluía Mazes
const EXCLUIDAS: &[&str] = &[];

//de cada .scen se corre 1 escenario de cada `paso`; las colecciones que no están acá van completas.
//Hoy van todas completas (el informe exige correr todos los escenarios)
const MUESTREO: &[(&str, usize)] = &[];

fn paso_de(coleccion: &str) -> usize {
    MUESTREO.iter().find(|(nombre, _)| *nombre == coleccion).map_or(1, |&(_, paso)| paso)
}

//qué corridas se hacen, en orden, y dónde queda cada cosa (ver archivos/escritura.rs):
//- test_result/busquedas: lo que no cambia entre corridas (camino, expansiones, memoria) de una
//  corrida Completa. Resta, Traza y Ambos lo escriben en test_result/<carpeta>/busquedas (ver
//  carpeta_busquedas)
//- test_result/<carpeta>: el tiempo total de la búsqueda limpia en esa corrida
//Del 26 al 30 de noviembre se corrieron ("corrida_1", Completa), ("corrida_2", SoloBusqueda) y
//("corrida_3", SoloBusqueda), pero con dos copias del programa en paralelo, así que sus tiempos se
//midieron compitiendo por la CPU. El 30 de noviembre se empezó ("limpia", SoloBusqueda) con una sola
//copia y se detuvo a propósito tras 9 mapas. Para el informe se corrió una sola pasada con cronómetro
//en cada operación de la open ("cronometrada"); ese método se sacó del código, y el tiempo de cada
//estructura queda para la medición por resta (ver medicion/tiempo_open.rs)
const CORRIDAS: &[(&str, Modo)] = &[("resta", Modo::Resta)];
const RESULTADOS: &str = "test_result";
const BUSQUEDAS: &str = "test_result/busquedas";
//mientras corre correr_corridas o correr_combinaciones, este archivo guarda el nodo y el número de
//proceso (ver tomar_candado). correr_combo usa uno propio por combinación
const CANDADO: &str = "test_result/EN_CURSO";

//QuickHeap con AVX-512 corre solo si el binario se compiló con AVX-512 activado (por ejemplo con
//target-cpu=native en el cluster). Sin eso sus intrínsecos no se compilan en línea y en una CPU sin
//AVX-512 se caería, así que en ese caso la corrida es la de siempre, sin esta estructura
const CON_AVX512: bool = cfg!(target_feature = "avx512f");

//las estructuras que se comparan, en el orden en que corren en cada escenario. Son también las opens
//que acepta --open (ver correr_combo)
fn estructuras() -> Vec<&'static str> {
    let mut nombres = vec![
        <BinaryHeapOpen as OpenList>::NAME,
        <RadixHeapOpen as OpenList>::NAME,
        <RadixAltRoundOpen as OpenList>::NAME,
        <VebOpen as OpenList>::NAME,
        <QuickHeapOpen as OpenList>::NAME,
        <QuickHeapScalarOpen as OpenList>::NAME,
    ];
    if CON_AVX512 {
        nombres.push(<QuickHeapAvx512Open as OpenList>::NAME);
    }
    nombres
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    //búsqueda limpia (tiempo total y memoria) y escribe busquedas
    Completa,
    //solo la búsqueda limpia
    SoloBusqueda,
    //búsqueda limpia más las tres pasadas de la medición por resta (tiempo de la open y del closed,
    //ver run_map_struct_save). Escribe busquedas
    Resta,
    //búsqueda limpia más la medición por traza (una pasada que graba y las dos repeticiones). Escribe
    //busquedas
    Traza,
    //búsqueda limpia más resta y traza. Escribe busquedas
    Ambos,
}

impl Modo {
    fn con_resta(self) -> bool {
        matches!(self, Modo::Resta | Modo::Ambos)
    }

    fn con_traza(self) -> bool {
        matches!(self, Modo::Traza | Modo::Ambos)
    }

    //todos menos SoloBusqueda guardan, además del tiempo, el camino, el trabajo de A* y la memoria
    fn escribe_busquedas(self) -> bool {
        self != Modo::SoloBusqueda
    }
}

//dónde escribe las búsquedas una corrida en `salida` con ese modo. La completa, en BUSQUEDAS, como
//siempre (ahí las buscan los scripts); las demás, dentro de su propia salida, así dos corridas de la
//misma combinación con distinta --salida no escriben en los mismos archivos
fn carpeta_busquedas(modo: Modo, salida: &str) -> String {
    match modo {
        Modo::Completa => BUSQUEDAS.to_string(),
        _ => format!("{salida}/busquedas"),
    }
}

//tiempo en ns de cada pasada de un escenario en run_map_struct_save (0 si ese modo no la corre), y las
//expansiones. Lo usa estimar para calcular cuánto cuesta cada modo
#[derive(Default, Clone, Copy)]
struct Pasadas {
    expansiones: u64,
    limpia: u128,
    real: u128,
    sin_open: u128,
    sin_ambas: u128,
    grabar_traza: u128,
    traza_open: u128,
    traza_closed: u128,
    //calcular los tamaños de la open en la meta y escribir la fila de la búsqueda (armar el texto del
    //camino incluido): lo pagan los modos que escriben busquedas, no solo-busqueda
    escribir_busqueda: u128,
}

//carpetas que escribe una corrida en `salida` con ese modo (las que revisa mapa_pendiente), cada una
//con el encabezado que tienen sus .tsv: todos los modos menos solo-busqueda escriben también las
//búsquedas (ver carpeta_busquedas); todos, sus tiempos, con las columnas de su medición
fn carpetas_de(modo: Modo, salida: &str) -> Vec<(String, String)> {
    let tiempos = (salida.to_string(), escritura::encabezado_tiempo(modo.con_resta(), modo.con_traza()));
    if modo.escribe_busquedas() {
        vec![(carpeta_busquedas(modo, salida), escritura::encabezado_busqueda()), tiempos]
    } else {
        vec![tiempos]
    }
}

//Al relanzar, lo ya escrito tiene que ser del mismo modo: si no, la corrida seguiría agregando mapas
//con otras columnas, o daría por terminada una corrida de otro modo. Revisa el encabezado de cada .tsv
//(plano o .tsv.gz) de estas estructuras en estas carpetas y, si alguno no es el del modo, detiene el
//programa sin borrar nada. Se llama antes de tomar el candado (o, con `candado`, lo suelta antes de salir)
fn revisar_modo(carpetas: &[(String, String)], nombres: &[String], candado: Option<&str>) {
    for (carpeta, esperado) in carpetas {
        for nombre in nombres {
            let Ok(colecciones) = fs::read_dir(format!("{carpeta}/{nombre}")) else { continue };
            for coleccion in colecciones.flatten().filter(|c| c.path().is_dir()) {
                let Ok(archivos) = fs::read_dir(coleccion.path()) else { continue };
                for archivo in archivos.flatten() {
                    let ruta = archivo.path().to_string_lossy().into_owned();
                    let Some(base) = ruta.strip_suffix(".tsv.gz").or_else(|| ruta.strip_suffix(".tsv")) else { continue };
                    if let Some(encabezado) = escritura::encabezado_tsv(base)
                        && encabezado != *esperado
                    {
                        detener(&format!("{ruta} es de otro modo (sus columnas no son las de este). Relanza con el mismo --modo con que empezó o usa otra --salida"), candado);
                    }
                }
            }
        }
    }
}

//true si la corrida ya terminó (existe su marca) con este modo; si terminó con otro, detiene el programa
fn terminada(marca: &str, modo: Modo) -> bool {
    let Ok(contenido) = fs::read_to_string(marca) else { return false };
    //la marca empieza con el modo, p. ej. "Resta, 2 h 05 min desde el último lanzamiento"
    if !contenido.starts_with(&format!("{modo:?},")) {
        detener(&format!("{marca} es de una corrida con otro modo ({}). Usa el mismo --modo u otra --salida", contenido.trim()), None);
    }
    true
}

fn detener(mensaje: &str, candado: Option<&str>) -> ! {
    if let Some(candado) = candado {
        let _ = fs::remove_file(candado);
    }
    eprintln!("ERROR: {mensaje}");
    std::process::exit(1);
}

//true si a este mapa le falta algo en alguna estructura, en alguna de las `carpetas` que escribe la
//corrida. Un mapa a medias (la corrida se cortó mientras se escribía) se borra entero, en todas las
//estructuras y esas carpetas, para correrlo de nuevo: así, al relanzar, la corrida sigue donde iba
fn mapa_pendiente(carpetas: &[(String, String)], nombres: &[String], destino: &str, escenarios: usize) -> bool {
    if mapa_completo(carpetas, nombres, destino, escenarios) {
        //un .tsv plano completo (la corrida se cortó justo al comprimirlo) se comprime ahora
        for base in bases_mapa(carpetas, nombres, destino) {
            escritura::comprimir_tsv(&base);
        }
        return false;
    }
    for base in bases_mapa(carpetas, nombres, destino) {
        escritura::borrar_tsv(&base);
    }
    true
}

//como mapa_pendiente, pero sin borrar ni comprimir nada (lo usa estimar)
fn mapa_completo(carpetas: &[(String, String)], nombres: &[String], destino: &str, escenarios: usize) -> bool {
    //el encabezado más una fila por escenario, cada una terminada en salto de línea. Vale el .tsv plano
    //o el .tsv.gz
    bases_mapa(carpetas, nombres, destino).iter().all(|base| escritura::lineas_tsv(base) == Some(escenarios + 1))
}

//los .tsv de este mapa en cada carpeta y estructura, sin la extensión (pueden estar planos o en .tsv.gz)
fn bases_mapa(carpetas: &[(String, String)], nombres: &[String], destino: &str) -> Vec<String> {
    carpetas.iter()
        .flat_map(|(carpeta, _)| nombres.iter().map(move |e| format!("{carpeta}/{e}/{destino}")))
        .collect()
}

//un .scen que recorre la corrida
struct MapaScen {
    coleccion: String,
    scen_file: String,
    map_name: String,
    //false si el .map no está en maps/<colección>
    existe: bool,
}

//los .scen que recorre una corrida, en orden. Con `coleccion`, solo esa colección (puede ser una de
//EXCLUIDAS); sin ella, todas menos las EXCLUIDAS (hoy ninguna)
fn listar_mapas(coleccion: Option<&str>) -> Vec<MapaScen> {
    let mut colecciones: Vec<String> = read_folders(SCEN_DIR).into_iter()
        .filter(|nombre| Path::new(SCEN_DIR).join(nombre).is_dir() && match coleccion {
            Some(pedida) => nombre == pedida,
            None => !EXCLUIDAS.contains(&nombre.as_str()),
        })
        .collect();
    colecciones.sort();
    let mut lista = Vec::new();
    for coleccion in colecciones {
        let maps = read_folders(&format!("{MAPS_DIR}/{coleccion}"));
        //en orden alfabético, para que todas las corridas recorran los mapas igual
        let mut scen_files: Vec<String> = read_folders(&format!("{SCEN_DIR}/{coleccion}")).into_iter().collect();
        scen_files.sort();
        for scen_file in scen_files {
            let Some(map_name) = scen_file.strip_suffix(".scen") else {
                panic!("{SCEN_DIR}/{coleccion}/{scen_file} no es un .scen, probablemente estás leyendo el directorio equivocado");
            };
            let existe = maps.contains(map_name);
            let map_name = map_name.to_string();
            lista.push(MapaScen { coleccion: coleccion.clone(), scen_file, map_name, existe });
        }
    }
    lista
}

//carga cada mapa con escenarios y le pasa a `correr` sus escenarios (ya muestreados), uno por uno,
//junto con "colección/archivo.scen", que es donde van sus resultados dentro de cada estructura, y
//el número del escenario en el .scen (desde 0, sin la línea de la versión).
//Se salta los mapas que ya están completos en `carpetas` y anota el avance en `progreso` (la ruta del
//archivo). Con `coleccion` recorre solo esa colección (puede ser una de EXCLUIDAS); sin ella, todas
//menos las EXCLUIDAS
fn recorrer_escenarios(map: &mut CustomMap, progreso: &str, coleccion: Option<&str>, carpetas: &[(String, String)], nombres: &[String], mut correr: impl FnMut(&CustomMap, MapStats, &str, usize)) {
    let inicio = Instant::now();
    if let Some(carpeta) = Path::new(progreso).parent() {
        fs::create_dir_all(carpeta).expect("no se pudo crear la carpeta de la corrida");
    }
    let mut progreso = fs::OpenOptions::new().create(true).append(true)
        .open(progreso).expect("no se pudo abrir el archivo de progreso");
    let mut anotar = |texto: String| {
        println!("{texto}");
        let _ = std::io::Write::write_all(&mut progreso, format!("{texto}\n").as_bytes());
    };

    for MapaScen { coleccion, scen_file, map_name, existe } in listar_mapas(coleccion) {
        if !existe {
            anotar(format!("No se encontró el mapa {MAPS_DIR}/{coleccion}/{map_name}."));
            continue;
        }
        let paso = paso_de(&coleccion);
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
        //el mapa terminó: sus .tsv pasan a .tsv.gz
        for base in bases_mapa(carpetas, nombres, &destino) {
            escritura::comprimir_tsv(&base);
        }
        let minutos = inicio.elapsed().as_secs() / 60;
        anotar(format!("Finish map: {coleccion}/{map_name} ({} h {:02} min)", minutos / 60, minutos % 60));
    }
}

//`nombre` es la subcarpeta de resultados: solo el de la open si el closed es el HashMap de siempre (así
//siguen valiendo las corridas ya hechas), o "open+closed" en las combinaciones (ver nombre_combo).
//Las búsquedas van a carpeta_busquedas(modo, salida)
fn run_map_struct_save<OpenType, CloseType>(map: &CustomMap, stats: MapStats, destino: &str, escenario: usize, salida: &str, modo: Modo, nombre: &str) -> Pasadas
where OpenType: OpenList, CloseType: ClosedSet,
{
    //1. búsqueda limpia, cronometrada entera: es el tiempo total (execution_time). La open va
    //envuelta en Medido, que registra el máximo de memoria que reservó (su costo no se nota en el
    //tiempo), y en SinTamanos, para que calcular sus tamaños al llegar a la meta no entre en el
    //tiempo (ver medicion/memoria.rs)
    let star_time = Instant::now();
    let mut astar_data = a_star::<SinTamanos<Medido<OpenType>>, CloseType, _>(
        stats.start,
        stats.goal,
        map,
        octile_distance
    ).unwrap();
    let execution_time = star_time.elapsed().as_nanos();
    let open_peak_bytes = astar_data.open.inner().peak_bytes();
    let mut pasadas = Pasadas { expansiones: astar_data.expansions, limpia: execution_time, ..Pasadas::default() };

    //2. los tamaños de la open al llegar a la meta, para las búsquedas. En la limpia, SinTamanos los
    //dejó en 0 para que no entraran en el tiempo; a_star devuelve la open tal como quedó en la meta,
    //así que se leen de ella ahora, con el cronómetro ya detenido. Lo que tarda (en el vEB recorre toda
    //la estructura) se cuenta como parte de escribir la búsqueda, para estimar
    if modo.escribe_busquedas() {
        let inicio = Instant::now();
        astar_data.open_bytes = astar_data.open.inner().size_in_bytes();
        astar_data.open_used_bytes = astar_data.open.inner().used_bytes();
        pasadas.escribir_busqueda = inicio.elapsed().as_nanos();
    }

    //3. solo en la corrida con resta: tres pasadas más, cronometradas enteras, que se diferencian en
    //una sola estructura (ver medicion/tiempo_open.rs y medicion/tiempo_closed.rs):
    //- real: la open real envuelta en Grabado y el closed real en GrabadoClosed
    //- sin open: la open falsa (Repeticion) y el closed real en GrabadoClosed
    //- sin open ni closed: Repeticion y RepeticionClosed
    //tiempo de la open = real - sin open; tiempo del closed = sin open - sin open ni closed. Las tres
    //van en SinTamanos para que los tamaños de la open no entren en el tiempo, como en la limpia
    let resta = if modo.con_resta() {
        //la open de la búsqueda limpia ya no hace falta: así la pasada real no paga pedirle memoria
        //nueva al sistema
        drop(std::mem::take(&mut astar_data.open));
        let inicio = Instant::now();
        let mut real = a_star::<SinTamanos<Grabado<OpenType>>, GrabadoClosed<CloseType>, _>(
            stats.start,
            stats.goal,
            map,
            octile_distance
        ).unwrap();
        let real_ns = inicio.elapsed().as_nanos();
        //tienen que ser la misma búsqueda; si no, la resta no vale
        assert_eq!(astar_data.expansions, real.expansions, "la pasada real no reprodujo la búsqueda de {nombre}");
        real.open.inner_mut().preparar_repeticion();
        drop(real);

        let inicio = Instant::now();
        let sin_open = a_star::<SinTamanos<Repeticion>, GrabadoClosed<CloseType>, _>(
            stats.start,
            stats.goal,
            map,
            octile_distance
        ).unwrap();
        let sin_open_ns = inicio.elapsed().as_nanos();
        assert_eq!(astar_data.expansions, sin_open.expansions, "la pasada sin open no reprodujo la búsqueda de {nombre}");
        drop(sin_open);

        let inicio = Instant::now();
        let sin_ambas = a_star::<SinTamanos<Repeticion>, RepeticionClosed, _>(
            stats.start,
            stats.goal,
            map,
            octile_distance
        ).unwrap();
        let sin_ambas_ns = inicio.elapsed().as_nanos();
        assert_eq!(astar_data.expansions, sin_ambas.expansions, "la pasada sin open ni closed no reprodujo la búsqueda de {nombre}");
        (pasadas.real, pasadas.sin_open, pasadas.sin_ambas) = (real_ns, sin_open_ns, sin_ambas_ns);
        Some((real_ns, sin_open_ns, sin_ambas_ns))
    } else {
        None
    };

    //4. solo en la corrida con traza: una pasada que graba las operaciones de la open y del closed, y
    //después cada traza repetida sobre una estructura nueva, sin A* (ver medicion/traza.rs). Lo que se
    //guarda es el tiempo de cada repetición; el de la pasada que graba solo lo usa estimar
    let traza = if modo.con_traza() {
        drop(std::mem::take(&mut astar_data.open));
        let inicio = Instant::now();
        let mut grabada = a_star::<SinTamanos<GrabaOpen<OpenType>>, GrabaClosed<CloseType>, _>(
            stats.start,
            stats.goal,
            map,
            octile_distance
        ).unwrap();
        pasadas.grabar_traza = inicio.elapsed().as_nanos();
        assert_eq!(astar_data.expansions, grabada.expansions, "la pasada que graba la traza no reprodujo la búsqueda de {nombre}");
        let traza = Traza::tomar(grabada.open.inner_mut());
        drop(grabada);
        pasadas.traza_open = reproducir_open::<OpenType>(&traza.open);
        pasadas.traza_closed = reproducir_closed::<CloseType>(&traza.closed);
        Some((pasadas.traza_open, pasadas.traza_closed))
    } else {
        None
    };

    //lo que no cambia entre corridas (camino, trabajo de A*, memoria), en todos los modos menos solo-busqueda
    if modo.escribe_busquedas() {
        let inicio = Instant::now();
        escritura::escribir_busqueda(
            format!("{}/{nombre}/{destino}", carpeta_busquedas(modo, salida)),
            escenario,
            stats.start,
            stats.goal,
            stats.distance,
            &astar_data,
            open_peak_bytes,
        );
        pasadas.escribir_busqueda += inicio.elapsed().as_nanos();
    }
    escritura::escribir_tiempo(
        format!("{salida}/{nombre}/{destino}"),
        escenario,
        stats.start,
        stats.goal,
        astar_data.expansions,
        execution_time,
        resta,
        traza,
    );
    pasadas
}

//corrida de siempre: la open cambia y el closed es el HashMap
fn run_open_struct_save<OpenType: OpenList>(map: &CustomMap, stats: MapStats, destino: &str, escenario: usize, salida: &str, modo: Modo) {
    run_map_struct_save::<OpenType, HashMap<Coords, SearchNode>>(map, stats, destino, escenario, salida, modo, OpenType::NAME);
}

//Impide que corran dos copias del programa a la vez sobre los mismos resultados: las dos escribirían en
//los mismos archivos y competirían por la CPU (pasó en la corrida del 26 al 30 de noviembre). Crea el
//archivo `candado` con el nodo y el número de proceso; si ya existe y ese proceso sigue vivo, termina
//el programa. Si el proceso ya no existe (la copia anterior se cortó), el candado quedó huérfano y se
//reemplaza. Si lo dejó otro nodo del cluster no hay cómo saber si sigue vivo (/proc es de cada nodo),
//así que el programa termina y pide borrarlo a mano.
//create_new crea el archivo solo si no existe, en un paso, así que dos copias lanzadas al mismo
//tiempo no pueden pasar las dos
fn tomar_candado(candado: &str) {
    if let Some(carpeta) = Path::new(candado).parent() {
        fs::create_dir_all(carpeta).expect("no se pudo crear la carpeta de resultados");
    }
    let este_nodo = nodo();
    for _ in 0..2 {
        match fs::OpenOptions::new().write(true).create_new(true).open(candado) {
            Ok(mut archivo) => {
                std::io::Write::write_all(&mut archivo, format!("{este_nodo} {}", std::process::id()).as_bytes())
                    .expect("no se pudo escribir el candado");
                return;
            }
            Err(_) => {
                let contenido = fs::read_to_string(candado).unwrap_or_default();
                //"nodo pid"; los candados de antes guardaban solo el pid, de este mismo equipo
                let (dueño, pid) = match contenido.split_whitespace().collect::<Vec<_>>()[..] {
                    [dueño, pid] => (dueño.to_string(), pid.to_string()),
                    [pid] => (este_nodo.clone(), pid.to_string()),
                    _ => (este_nodo.clone(), String::new()),
                };
                if dueño != este_nodo {
                    eprintln!("El candado {candado} es del proceso {pid} del nodo {dueño}. Si ya no está corriendo, bórralo.");
                    std::process::exit(1);
                }
                //el proceso sigue vivo si /proc/<pid> existe y es este mismo programa (Linux)
                let vivo = !pid.is_empty() && fs::read_to_string(format!("/proc/{pid}/comm"))
                    .is_ok_and(|nombre| nombre.starts_with("SearchAlgorithm"));
                if vivo {
                    eprintln!("Ya hay una copia del programa corriendo (proceso {pid}). Si no es así, borra {candado}.");
                    std::process::exit(1);
                }
                println!("Candado huérfano del proceso {pid}: se reemplaza");
                let _ = fs::remove_file(candado);
            }
        }
    }
    panic!("no se pudo tomar el candado {candado}");
}

//nombre de este equipo (en el cluster, el nodo); sin espacios, porque va en el candado separado por uno
fn nodo() -> String {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|nombre| nombre.trim().replace(char::is_whitespace, "_"))
        .ok()
        .filter(|nombre| !nombre.is_empty())
        .unwrap_or_else(|| "desconocido".to_string())
}

//corre las CORRIDAS, una después de otra. Una corrida terminada deja el archivo TERMINADA en su
//carpeta; al relanzar el programa se salta las terminadas y sigue la que quedó a medias desde el
//mapa en que iba
pub fn correr_corridas(map: &mut CustomMap) {
    let nombres: Vec<String> = estructuras().iter().map(|e| e.to_string()).collect();
    for &(carpeta, modo) in CORRIDAS {
        let salida = format!("{RESULTADOS}/{carpeta}");
        if !terminada(&format!("{salida}/TERMINADA"), modo) {
            revisar_modo(&carpetas_de(modo, &salida), &nombres, None);
        }
    }
    tomar_candado(CANDADO);
    for &(carpeta, modo) in CORRIDAS {
        let salida = format!("{RESULTADOS}/{carpeta}");
        let marca = format!("{salida}/TERMINADA");
        if terminada(&marca, modo) {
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
    let carpetas = carpetas_de(modo, salida);
    let nombres: Vec<String> = estructuras().iter().map(|e| e.to_string()).collect();
    recorrer_escenarios(map, &format!("{salida}/progreso.txt"), None, &carpetas, &nombres, |map, stats, destino, escenario| {
        run_open_struct_save::<BinaryHeapOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<RadixHeapOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<RadixAltRoundOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<VebOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<QuickHeapOpen>(map, stats, destino, escenario, salida, modo);
        run_open_struct_save::<QuickHeapScalarOpen>(map, stats, destino, escenario, salida, modo); // el mismo QuickHeap sin SIMD
        if CON_AVX512 {
            run_open_struct_save::<QuickHeapAvx512Open>(map, stats, destino, escenario, salida, modo); // el mismo QuickHeap con vectores de 512 bits
        }
    });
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
        let carpetas = carpetas_de(modo, salida);
        let nombres: Vec<String> = vec![$(nombre_combo::<$o, $c>()),+];
        revisar_modo(&carpetas, &nombres, Some(CANDADO));
        recorrer_escenarios($map, &format!("{salida}/progreso.txt"), None, &carpetas, &nombres, |map, stats, destino, escenario| {
            $( run_map_struct_save::<$o, $c>(map, stats, destino, escenario, salida, modo, &nombre_combo::<$o, $c>()); )+
        });
    }};
}

//Como correr_corridas, pero con pares (open, closed). Deja los resultados en test_result/<carpeta>/<open>+<closed>/
//y marca la corrida con TERMINADA. Uso: correr_combinaciones(&mut array, "combinaciones", Modo::Resta)
pub fn correr_combinaciones(map: &mut CustomMap, carpeta: &str, modo: Modo) {
    tomar_candado(CANDADO);
    let salida = format!("{RESULTADOS}/{carpeta}");
    let marca = format!("{salida}/TERMINADA");
    if terminada(&marca, modo) {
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

//################ una combinación (open, closed) elegida por línea de comandos (ver cli.rs) ################
//Las estructuras son parámetros genéricos, que se fijan al compilar. Para elegirlas con un texto, un
//match traduce cada nombre a su tipo: el primero fija la open y el segundo el closed. El compilador
//genera una copia de A* para cada combinación y todas quedan en el mismo ejecutable; al correr, el
//match solo elige cuál se usa. Para agregar una estructura: una línea en su match y su nombre en
//nombres_open o nombres_closed.

type HmSip = HashMap<Coords, SearchNode>;
type HmRobin = HashMap<Coords, SearchNode, CoordBuild>;

//opens que acepta --open: las mismas de la corrida de siempre (quick-heap-avx512 solo si se compiló con AVX-512)
pub fn nombres_open() -> Vec<&'static str> {
    estructuras()
}

//closed que acepta --closed, en el mismo orden que el match de elegir_closed
pub fn nombres_closed() -> Vec<&'static str> {
    vec![
        <HmSip as ClosedSet>::NAME,
        <HmRobin as ClosedSet>::NAME,
        RobinHood::NAME,
        Judy::NAME,
        JudyRapido::NAME,
        Direct::NAME,
        Direct16::NAME,
        Direct32::NAME,
        Direct64::NAME,
        Direct128::NAME,
    ]
}

pub fn correr_combo(map: &mut CustomMap, args: &Arguments) {
    match args.open.as_str() {
        n if n == BinaryHeapOpen::NAME => elegir_closed::<BinaryHeapOpen>(map, args),
        n if n == RadixHeapOpen::NAME => elegir_closed::<RadixHeapOpen>(map, args),
        n if n == RadixAltRoundOpen::NAME => elegir_closed::<RadixAltRoundOpen>(map, args),
        n if n == VebOpen::NAME => elegir_closed::<VebOpen>(map, args),
        n if n == QuickHeapOpen::NAME => elegir_closed::<QuickHeapOpen>(map, args),
        n if n == QuickHeapScalarOpen::NAME => elegir_closed::<QuickHeapScalarOpen>(map, args),
        n if n == QuickHeapAvx512Open::NAME => {
            //se compila siempre, pero sin AVX-512 activado sus intrínsecos no van en línea y en una CPU
            //sin AVX-512 se caería al correr
            if !CON_AVX512 {
                cli::error("quick-heap-avx512 necesita un binario compilado con AVX-512 (target-cpu=native en una CPU que lo tenga)");
            }
            elegir_closed::<QuickHeapAvx512Open>(map, args)
        }
        otro => cli::error(&format!("open desconocida: {otro}")),
    }
}

fn elegir_closed<O: OpenList>(map: &mut CustomMap, args: &Arguments) {
    match args.closed.as_str() {
        n if n == <HmSip as ClosedSet>::NAME => correr::<O, HmSip>(map, args),
        n if n == <HmRobin as ClosedSet>::NAME => correr::<O, HmRobin>(map, args),
        n if n == RobinHood::NAME => correr::<O, RobinHood>(map, args),
        n if n == Judy::NAME => correr::<O, Judy>(map, args),
        n if n == JudyRapido::NAME => correr::<O, JudyRapido>(map, args),
        n if n == Direct::NAME => correr::<O, Direct>(map, args),
        n if n == Direct16::NAME => correr::<O, Direct16>(map, args),
        n if n == Direct32::NAME => correr::<O, Direct32>(map, args),
        n if n == Direct64::NAME => correr::<O, Direct64>(map, args),
        n if n == Direct128::NAME => correr::<O, Direct128>(map, args),
        otro => cli::error(&format!("closed desconocido: {otro}")),
    }
}

//Corre una combinación sobre todos los escenarios (o los de una colección), como correr_pares! con un
//solo par. Deja los resultados en test_result/<salida>/<open>+<closed>/, y ahí también su candado, su
//progreso y su marca de terminada. Con --coleccion, esos tres archivos llevan el nombre de la colección:
//así se pueden correr colecciones de la misma combinación en trabajos distintos sin pisarse
fn correr<O: OpenList, C: ClosedSet>(map: &mut CustomMap, args: &Arguments) {
    if let Some(coleccion) = &args.coleccion
        && !Path::new(SCEN_DIR).join(coleccion).is_dir()
    {
        cli::error(&format!("no existe la colección {SCEN_DIR}/{coleccion}"));
    }
    if let Some(muestra) = args.estimar {
        estimar::<O, C>(map, args, muestra);
        return;
    }
    let nombre = nombre_combo::<O, C>();
    let salida = format!("{RESULTADOS}/{}", args.salida);
    let carpeta = format!("{salida}/{nombre}");
    let sufijo = args.coleccion.as_ref().map_or(String::new(), |c| format!("_{c}"));
    let marca = format!("{carpeta}/TERMINADA{sufijo}");
    if terminada(&marca, args.mode) {
        println!("{nombre}{sufijo}: ya estaba terminada ({marca})");
        return;
    }
    let carpetas = carpetas_de(args.mode, &salida);
    revisar_modo(&carpetas, std::slice::from_ref(&nombre), None);
    let candado = format!("{carpeta}/EN_CURSO{sufijo}");
    tomar_candado(&candado);
    println!("Combinación {nombre} ({:?}) en {carpeta}", args.mode);

    let inicio = Instant::now();
    recorrer_escenarios(map, &format!("{carpeta}/progreso{sufijo}.txt"), args.coleccion.as_deref(), &carpetas, &[nombre.clone()],
        |map, stats, destino, escenario| {
            run_map_struct_save::<O, C>(map, stats, destino, escenario, &salida, args.mode, &nombre);
        });
    let minutos = inicio.elapsed().as_secs() / 60;
    fs::write(&marca, format!("{:?}, {} h {:02} min desde el último lanzamiento\n", args.mode, minutos / 60, minutos % 60))
        .expect("no se pudo escribir la marca de terminada");
    let _ = fs::remove_file(&candado);
    println!("{nombre}{sufijo} terminada");
}

//--estimar: estima cuánto tardaría correr esta combinación en cada modo, en esta máquina, sin correrla.
//De cada mapa pendiente (los completos no cuentan, igual que al relanzar) corre `muestra` escenarios
//repartidos a lo largo del .scen, que está ordenado por largo del camino, así que la muestra cubre
//desde los cortos hasta los largos. Cada uno pasa por run_map_struct_save en Modo::Ambos, que corre
//todas las pasadas, con la misma escritura de resultados que la corrida real (tiempos y búsquedas)
//pero en una carpeta temporal que se borra al final (así el costo de escribir, que en un disco de red
//puede pesar, también entra). Del tiempo de cada pasada sale lo que costaría cada modo (ver costos).
//Tiempo de un mapa = lo que tardó cargarlo + promedio de su muestra × escenarios que se corren + lo que
//tardaría comprimir sus .tsv al terminar (ver medir_compresion); el .tsv de búsquedas, solo en los
//modos que lo escriben.
//El margen es ±2 errores estándar, sumando la varianza de la muestra de cada mapa; con escenarios
//repartidos parejo la estimación suele ser mejor que ese margen.
//Antes de medir, CALENTAMIENTO segundos de búsquedas que no cuentan: una CPU recién desocupada corre
//un rato en turbo, más rápido que en una corrida de horas, y sin calentar la estimación salía hasta
//un 40 % corta (en un notebook: 14 s estimados en frío y 22 s en caliente; con calentamiento, 21 s
//estimados contra 22 s reales).
//Deja en la carpeta de la combinación estimacion.tsv (una fila por mapa, con lo estimado para cada
//modo y su varianza) y estimacion_muestra.tsv (los tiempos de cada pasada de cada escenario de la
//muestra); con --coleccion llevan su nombre. scripts/resumir-estimacion.py suma las combinaciones
const CALENTAMIENTO: std::time::Duration = std::time::Duration::from_secs(30);
const MODOS_ESTIMADOS: [&str; 4] = ["solo-busqueda", "resta", "traza", "ambos"];

//filas, como máximo, del .tsv de prueba de medir_compresion
const FILAS_COMPRESION: usize = 1000;

//al terminar un mapa la corrida comprime sus .tsv (enteros: esto solo cambia la estimación). Para
//medirlo se arma, junto al .tsv de la muestra (`base`), uno de prueba con sus filas repetidas hasta
//`escenarios`, el tamaño que tendría el de verdad, y se cronometra comprimirlo (incluidos crear,
//renombrar y borrar, que pasan una vez por mapa). Con más de FILAS_COMPRESION escenarios se arma con
//FILAS_COMPRESION filas y el tiempo se escala a `escenarios`: comprimir tarda en proporción a lo que
//se comprime, y armar el archivo entero (en Mazes, cientos de MB por mapa) hacía que la estimación
//tardara más en esto que en las búsquedas. Lo de una vez por mapa también queda escalado, así que en
//los mapas grandes la estimación sale un poco alta
fn medir_compresion(base: &str, escenarios: usize) -> f64 {
    let Ok(texto) = fs::read_to_string(format!("{base}.tsv")) else { return 0.0 };
    let mut lineas = texto.lines();
    let Some(encabezado) = lineas.next() else { return 0.0 };
    let filas: Vec<&str> = lineas.filter(|l| !l.is_empty()).collect();
    if filas.is_empty() {
        return 0.0;
    }
    let armadas = escenarios.min(FILAS_COMPRESION);
    let prueba = format!("{base}-comprimir");
    let mut contenido = format!("{encabezado}\n");
    for fila in filas.iter().cycle().take(armadas) {
        contenido.push_str(fila);
        contenido.push('\n');
    }
    fs::write(format!("{prueba}.tsv"), contenido).expect("no se pudo escribir el .tsv de prueba de la estimación");
    let t = Instant::now();
    escritura::comprimir_tsv(&prueba);
    let segundos = t.elapsed().as_secs_f64();
    escritura::borrar_tsv(&prueba);
    segundos * escenarios as f64 / armadas as f64
}

//segundos que costaría un escenario en cada modo de MODOS_ESTIMADOS, a partir de sus pasadas en
//Modo::Ambos y de lo que tardó entero (`total`). Escribir la búsqueda lo pagan solo los modos que la
//escriben (todos menos solo-busqueda). El resto (escribir la fila de tiempo, comprobar las expansiones,
//liberar memoria) se le suma a todos los modos
fn costos(p: &Pasadas, total: f64) -> [f64; 4] {
    let s = |ns: u128| ns as f64 / 1e9;
    let todas = [p.limpia, p.real, p.sin_open, p.sin_ambas, p.grabar_traza, p.traza_open, p.traza_closed, p.escribir_busqueda];
    let resto = (total - todas.iter().map(|&ns| s(ns)).sum::<f64>()).max(0.0);
    let limpia = s(p.limpia) + resto;
    let busqueda = s(p.escribir_busqueda);
    let resta = s(p.real) + s(p.sin_open) + s(p.sin_ambas);
    let traza = s(p.grabar_traza) + s(p.traza_open) + s(p.traza_closed);
    [limpia, limpia + busqueda + resta, limpia + busqueda + traza, limpia + busqueda + resta + traza]
}

//lo estimado de una colección (o del total): por modo, segundos y varianza
#[derive(Default)]
struct Estimado {
    mapas: usize,
    escenarios: usize,
    segundos: [f64; 4],
    varianza: [f64; 4],
}

impl Estimado {
    fn sumar(&mut self, otro: &Estimado) {
        self.mapas += otro.mapas;
        self.escenarios += otro.escenarios;
        for m in 0..4 {
            self.segundos[m] += otro.segundos[m];
            self.varianza[m] += otro.varianza[m];
        }
    }

    fn imprimir(&self, nombre: &str) {
        print!("{nombre:<16}{:>7}{:>12}", self.mapas, self.escenarios);
        for s in self.segundos {
            print!("{:>16}", duracion(s));
        }
        println!();
    }
}

fn estimar<O: OpenList, C: ClosedSet>(map: &mut CustomMap, args: &Arguments, muestra: usize) {
    let nombre = nombre_combo::<O, C>();
    let salida = format!("{RESULTADOS}/{}", args.salida);
    let carpeta = format!("{salida}/{nombre}");
    let carpetas = carpetas_de(args.mode, &salida);
    let sufijo = args.coleccion.as_ref().map_or(String::new(), |c| format!("_{c}"));
    //dentro de la salida, para escribir en el mismo disco que la corrida real; mapa_pendiente nunca
    //mira esta carpeta
    //lo ya escrito tiene que ser del modo pedido, igual que al relanzar la corrida
    revisar_modo(&carpetas, std::slice::from_ref(&nombre), None);
    let temporal = format!("{salida}/.estimar-{nombre}{sufijo}-{}", std::process::id());
    println!("Estimando {nombre} en {}, con hasta {muestra} escenarios por mapa", nodo());

    //los dos archivos se reescriben enteros y se les agrega una fila por mapa a medida que avanza, así
    //lo estimado hasta ahí queda aunque se corte
    fs::create_dir_all(&carpeta).expect("no se pudo crear la carpeta de la combinación");
    let por_mapa = format!("{carpeta}/estimacion{sufijo}.tsv");
    let de_muestra = format!("{carpeta}/estimacion_muestra{sufijo}.tsv");
    let columnas: Vec<String> = MODOS_ESTIMADOS.iter().map(|m| format!("{m}_s\t{m}_var")).collect();
    fs::write(&por_mapa, format!("coleccion\tmapa\tescenarios\tmuestra\tcarga_s\t{}\n", columnas.join("\t")))
        .expect("no se pudo escribir la estimación");
    fs::write(&de_muestra, "coleccion\tmapa\tescenario\texpansions\tlimpia_ns\treal_ns\tsin_open_ns\tsin_open_ni_closed_ns\tgrabar_traza_ns\ttraza_open_ns\ttraza_closed_ns\tescribir_busqueda_ns\ttotal_ns\n")
        .expect("no se pudo escribir la muestra de la estimación");
    let agregar = |ruta: &str, fila: String| {
        let mut archivo = fs::OpenOptions::new().append(true).open(ruta).expect("no se pudo abrir la estimación");
        std::io::Write::write_all(&mut archivo, fila.as_bytes()).expect("no se pudo escribir la estimación");
    };

    let mut por_coleccion: Vec<(String, Estimado)> = Vec::new();
    let mut completos = 0;
    let mut calentada = false;
    let inicio = Instant::now();
    for MapaScen { coleccion, scen_file, map_name, existe } in listar_mapas(args.coleccion.as_deref()) {
        if !existe {
            println!("No se encontró el mapa {MAPS_DIR}/{coleccion}/{map_name}.");
            continue;
        }
        let paso = paso_de(&coleccion);
        //los mismos escenarios que correría recorrer_escenarios (la primera línea es la versión)
        let escenarios: Vec<(usize, String)> = read_lines(&format!("{SCEN_DIR}/{coleccion}/{scen_file}"))
            .into_iter().skip(1).enumerate().step_by(paso).collect();
        let n = escenarios.len();
        let destino = format!("{coleccion}/{scen_file}");
        if n == 0 || mapa_completo(&carpetas, std::slice::from_ref(&nombre), &destino, n) {
            completos += 1;
            continue;
        }
        let carga = Instant::now();
        *map = [[false; 2048]; 2048];
        read_map(map, &format!("{MAPS_DIR}/{coleccion}/{map_name}"));
        let carga = carga.elapsed().as_secs_f64();

        //el centro de cada uno de k tramos iguales del .scen: distintos entre sí porque n >= k
        let k = muestra.min(n);
        let correr_muestra = |map: &CustomMap, j: usize| {
            let (escenario, linea) = &escenarios[(2 * j + 1) * n / (2 * k)];
            let t = Instant::now();
            let pasadas = run_map_struct_save::<O, C>(map, decode_scen(linea.clone()), &destino, *escenario, &temporal, Modo::Ambos, &nombre);
            (*escenario, pasadas, t.elapsed().as_secs_f64())
        };
        //en el primer mapa pendiente, su muestra una y otra vez hasta que pase el calentamiento
        if !calentada {
            println!("Calentando la CPU {} s...", CALENTAMIENTO.as_secs());
            let t = Instant::now();
            for j in (0..k).cycle() {
                if t.elapsed() >= CALENTAMIENTO {
                    break;
                }
                correr_muestra(map, j);
            }
            calentada = true;
        }

        let mut tiempos: [Vec<f64>; 4] = Default::default();
        for j in 0..k {
            let (escenario, p, total) = correr_muestra(map, j);
            for (m, costo) in costos(&p, total).into_iter().enumerate() {
                tiempos[m].push(costo);
            }
            agregar(&de_muestra, format!("{coleccion}\t{map_name}\t{escenario}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                p.expansiones, p.limpia, p.real, p.sin_open, p.sin_ambas, p.grabar_traza, p.traza_open, p.traza_closed, p.escribir_busqueda, (total * 1e9) as u128));
        }
        let comprimir = medir_compresion(&format!("{temporal}/{nombre}/{destino}"), n);
        //el .tsv de búsquedas lo comprimen los modos que lo escriben: todos menos solo-busqueda (m = 0)
        let comprimir_busqueda = medir_compresion(&format!("{}/{nombre}/{destino}", carpeta_busquedas(Modo::Ambos, &temporal)), n);
        let mut mapa = Estimado { mapas: 1, escenarios: n, ..Estimado::default() };
        for m in 0..4 {
            let promedio = tiempos[m].iter().sum::<f64>() / k as f64;
            mapa.segundos[m] = carga + comprimir + if m > 0 { comprimir_busqueda } else { 0.0 } + promedio * n as f64;
            //varianza de la estimación del mapa: n² · s²/k, con la corrección por población finita
            if k > 1 {
                let s2 = tiempos[m].iter().map(|t| (t - promedio).powi(2)).sum::<f64>() / (k - 1) as f64;
                mapa.varianza[m] = (n * n) as f64 * s2 / k as f64 * (1.0 - k as f64 / n as f64);
            }
        }
        let valores: Vec<String> = (0..4).map(|m| format!("{:.3}\t{:.6}", mapa.segundos[m], mapa.varianza[m])).collect();
        agregar(&por_mapa, format!("{coleccion}\t{map_name}\t{n}\t{k}\t{carga:.4}\t{}\n", valores.join("\t")));

        if por_coleccion.last().is_none_or(|(nombre, _)| *nombre != coleccion) {
            por_coleccion.push((coleccion.clone(), Estimado::default()));
        }
        por_coleccion.last_mut().unwrap().1.sumar(&mapa);
    }
    let _ = fs::remove_dir_all(&temporal);
    let demora = inicio.elapsed().as_secs_f64();

    println!();
    print!("{:<16}{:>7}{:>12}", "colección", "mapas", "escenarios");
    for m in MODOS_ESTIMADOS {
        print!("{m:>16}");
    }
    println!();
    let mut total = Estimado::default();
    for (coleccion, estimado) in &por_coleccion {
        estimado.imprimir(coleccion);
        total.sumar(estimado);
    }
    total.imprimir("total");
    print!("{:<35}", "margen (95 %)");
    for v in total.varianza {
        print!("{:>16}", format!("± {}", duracion(2.0 * v.sqrt())));
    }
    println!();
    if completos > 0 {
        println!("{completos} mapas ya estaban completos y no cuentan");
    }
    println!("La estimación tardó {}. El detalle quedó en {por_mapa} y {de_muestra}.", duracion(demora));
    println!("Es tiempo de una sola copia del programa en esta máquina; en el cluster, córrela en el mismo tipo de nodo.");
}

//"3 h 05 min", "12 min 30 s" o "45 s"
fn duracion(segundos: f64) -> String {
    let s = segundos.round() as u64;
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min {:02} s", s / 60, s % 60),
        _ => format!("{} h {:02} min", s / 3600, s % 3600 / 60),
    }
}
