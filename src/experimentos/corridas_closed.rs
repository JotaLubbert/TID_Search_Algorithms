//Corridas del closed: A* con BinaryHeapOpen y la heurística octil, cambiando solo la estructura del
//closed. Cada búsqueda se corre dos veces: una limpia para el tiempo total y otra con el closed
//envuelto en Timed (ver medicion/tiempo_closed.rs) para el tiempo de sus get e insert.
//Los resultados van a test_result/<estructura>/<grupo>/<mapa>.scen.tsv (ver archivos::escritura::create_stat_file)
use std::collections::HashSet;
use std::io::Write;
use std::time::Instant;

use crate::a_star::CustomMap;
use crate::a_star::a_star;
use crate::archivos::escritura;
use crate::archivos::lectura::{decode_scen, read_folders, read_lines, read_map};
use crate::closed::ClosedSet;
use crate::heuristicas::octile_distance;
use crate::medicion::tiempo_closed::{self as timed, Timed};
use crate::open::BinaryHeapOpen;

pub const GRUPOS: [(&str, &str, &str); 3] = [
    ("tradicionales", "test_data", "maps/DragonAges"),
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
        escritura::borrar_tsv(&format!("test_result/{}/{}", destino, scen_files));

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

            escritura::create_stat_file(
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
        //el mapa terminó: su .tsv pasa a .tsv.gz
        escritura::comprimir_tsv(&format!("test_result/{}/{}", destino, scen_files));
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
    escritura::borrar_tsv(&format!("test_result/{}/{}", destino, scen_name));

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

        escritura::create_stat_file(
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
    // el mapa terminó: su .tsv pasa a .tsv.gz
    escritura::comprimir_tsv(&format!("test_result/{}/{}", destino, scen_name));
}
