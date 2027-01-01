use std::fs::{self, File, OpenOptions};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::io::{self, Read, Write};
use std::path::Path;

use crate::a_star::{AStarResults, Coords};
use crate::archivos::lectura::read_folders;
use crate::open::OpenList;

//Los resultados van en dos tipos de .tsv, uno por mapa, estructura y tipo (ver correr_corridas en
//experimentos/corridas_open.rs):
//- de búsqueda: lo que no cambia entre corridas (el camino, cuánto trabajó A*, la memoria). Se
//  escribe una vez, en la corrida 1
//- de tiempo: lo que se mide de nuevo en cada corrida
//Los dos empiezan con escenario (la línea del escenario en el .scen, contando desde 0 sin la de
//la versión), el inicio y la meta, que identifican la búsqueda para cruzarlos en Python.
//En los dos, las columnas van en el mismo orden que se escriben las filas.

//path va al final a proposito: es la unica de ancho variable, asi que dejarla ahi evita que el
//resto de las columnas se desalinee
const HEADER_BUSQUEDA: &str = "escenario\tstart_x\tstart_y\tgoal_x\tgoal_y\texpected_distance\tactual_distance\tpath_len\texpansions\tgenerated\topen_bytes\topen_used_bytes\topen_peak_bytes\tclose_bytes\tpath";
//expansions se repite para comprobar que cada corrida hizo la misma búsqueda
const HEADER_TIEMPO: &str = "escenario\tstart_x\tstart_y\tgoal_x\tgoal_y\texpansions\texecution_time";
//la corrida con resta agrega sus tres pasadas, y la con traza sus dos repeticiones; la con ambas, las
//dos cosas en ese orden (ver run_map_struct_save en experimentos/corridas_open.rs)
const COLUMNAS_RESTA: &str = "\treal_ns\tsin_open_ns\tsin_open_ni_closed_ns";
const COLUMNAS_TRAZA: &str = "\ttraza_open_ns\ttraza_closed_ns";

//ruta es la ruta del archivo sin el .tsv, con la carpeta que corresponda
//(ej. "test_result/busquedas/binary-heap/DragonAges/arena.map.scen")
pub fn escribir_busqueda(
    ruta: String,
    escenario: usize,
    start: Coords,
    goal: Coords,
    expected_distance: f64,
    results: &AStarResults<impl OpenList>,
    //máximo que reservó la open en la búsqueda (lo mide Medido, A* no lo conoce)
    open_peak_bytes: usize,
) {
    //el camino completo, horizontal: "(x, y) (x, y) ...". Sin tabs ni saltos de
    //linea, que son los unicos caracteres que romperian el tsv.
    let mut path_str = String::with_capacity(results.path.len() * 12);
    for (i, coord) in results.path.iter().enumerate() {
        if i > 0 {
            path_str.push(' ');
        }
        path_str.push_str(&format!("({}, {})", coord.0, coord.1));
    }

    let fila = format!(
        "{}\t{}\t{}\t{}\t{}\t{:.8}\t{:.8}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        escenario,
        start.0, start.1,
        goal.0, goal.1,
        expected_distance,
        results.final_dis,
        results.path.len(),
        results.expansions,
        results.generated,
        results.open_bytes,
        results.open_used_bytes,
        open_peak_bytes,
        results.close_bytes,
        path_str
    );
    agregar_fila(ruta, HEADER_BUSQUEDA, &fila);
}

//ruta como en escribir_busqueda (ej. "test_result/corrida_2/binary-heap/DragonAges/arena.map.scen")
pub fn escribir_tiempo(
    ruta: String,
    escenario: usize,
    start: Coords,
    goal: Coords,
    expansions: u64,
    //la búsqueda limpia completa, en ns
    execution_time: u128,
    //con resta: el tiempo en ns de las pasadas real, sin open y sin open ni closed.
    //Tiempo de la open = real_ns - sin_open_ns; del closed = sin_open_ns - sin_open_ni_closed_ns
    resta: Option<(u128, u128, u128)>,
    //con traza: el tiempo en ns de repetir la traza de la open y la del closed (ver medicion/traza.rs)
    traza: Option<(u128, u128)>,
) {
    let header = encabezado_tiempo(resta.is_some(), traza.is_some());
    let mut fila = format!("{escenario}\t{}\t{}\t{}\t{}\t{expansions}\t{execution_time}", start.0, start.1, goal.0, goal.1);
    if let Some((real, sin_open, sin_ambas)) = resta {
        fila.push_str(&format!("\t{real}\t{sin_open}\t{sin_ambas}"));
    }
    if let Some((open, closed)) = traza {
        fila.push_str(&format!("\t{open}\t{closed}"));
    }
    agregar_fila(ruta, &header, &fila);
}

//el encabezado de los .tsv de tiempo, según qué mediciones lleva. Lo usa también el reinicio para
//comprobar que una corrida se relanza con el mismo modo con que empezó
pub fn encabezado_tiempo(resta: bool, traza: bool) -> String {
    let mut header = HEADER_TIEMPO.to_string();
    if resta {
        header.push_str(COLUMNAS_RESTA);
    }
    if traza {
        header.push_str(COLUMNAS_TRAZA);
    }
    header
}

pub fn encabezado_busqueda() -> String {
    HEADER_BUSQUEDA.to_string()
}

//agrega una fila al .tsv; si el archivo no existe, lo crea con su encabezado (y su carpeta).
//Si no puede escribir (disco lleno, por ejemplo) detiene el programa en vez de perder filas sin
//avisar; al relanzarlo, la corrida rehace el mapa que quedó incompleto
fn agregar_fila(mut ruta: String, header: &str, fila: &str) {
    ruta.push_str(".tsv");
    if let Some(carpeta) = Path::new(&ruta).parent() {
        fs::create_dir_all(carpeta).expect("no se pudo crear la carpeta de resultados");
    }
    if !Path::new(&ruta).exists() {
        fs::write(&ruta, format!("{}\n", header)).unwrap_or_else(|e| panic!("no se pudo crear {ruta}: {e}"));
    }
    let mut file = OpenOptions::new()
        .append(true)
        .open(&ruta)
        .unwrap_or_else(|e| panic!("no se pudo abrir {ruta}: {e}"));
    writeln!(file, "{}", fila).unwrap_or_else(|e| panic!("no se pudo escribir en {ruta}: {e}"));
}

// ---- pipeline del closed (create_stat_file, usada por test_astar_correctnes y test_one_map)
// columnas del .tsv, en el mismo orden que se escriben las filas.
// path va al final a proposito: es la unica de ancho variable.
const HEADER_CLOSED: &str = "start_x\tstart_y\tgoal_x\tgoal_y\texpected_distance\tactual_distance\tpath_len\texpansions\tgenerated\topen_nodes\tclose_nodes\topen_node_bytes\tclose_node_bytes\topen_bytes\tclose_bytes\texecution_time\tpath";

pub fn create_stat_file(
    label: &str,
    mut file_name: String,
    start: Coords,
    goal: Coords,
    expected_distance: f64,
    results: &AStarResults<impl OpenList>,
    execution_time: u128,
) {
    file_name.push_str(".tsv");
    let dir = format!("test_result/{}", label);
    fs::create_dir_all(&dir).unwrap();
    let files = read_folders(&dir);

    let mut path_str = String::with_capacity(results.path.len() * 12);
    for (i, coord) in results.path.iter().enumerate() {
        if i > 0 {
            path_str.push(' ');
        }
        path_str.push_str(&format!("({}, {})", coord.0, coord.1));
    }

    let text_to_write = format!(
        "{}\t{}\t{}\t{}\t{:.8}\t{:.8}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        start.0, start.1,
        goal.0, goal.1,
        expected_distance,
        results.final_dis,
        results.path.len(),
        results.expansions,
        results.generated,
        results.open_nodes,
        results.close_nodes,
        results.open_node_bytes,
        results.close_node_bytes,
        results.open_bytes,
        results.close_bytes,
        execution_time,
        path_str
    );

    let rout_file = format!("{}/{}", dir, file_name);
    if !files.contains(&file_name) {
        fs::write(&rout_file, format!("{}\n", HEADER_CLOSED)).unwrap();
    }
    let mut file = OpenOptions::new().append(true).open(&rout_file).unwrap();
    let _ = writeln!(file, "{}", text_to_write);
}

//---- compresión de los .tsv ----
//Los .tsv se escriben planos mientras corre cada mapa (así un corte no deja un gzip corrupto y se puede
//seguir agregando filas). Al terminar el mapa se pasan a .tsv.gz y se borra el plano. `base` es la ruta
//sin el .tsv (igual que `ruta` en escribir_busqueda). Los scripts de Python leen el .gz directo.

//comprime base.tsv en base.tsv.gz. Escribe primero un .tmp y lo renombra, así que si se corta a la mitad
//el .tsv plano sigue intacto. Si no puede, detiene el programa en vez de perder filas sin avisar
pub fn comprimir_tsv(base: &str) {
    let plano = format!("{base}.tsv");
    if !Path::new(&plano).is_file() {
        return;
    }
    let gz = format!("{plano}.gz");
    let tmp = format!("{gz}.tmp");
    let mut entrada = File::open(&plano).unwrap_or_else(|e| panic!("no se pudo abrir {plano}: {e}"));
    let salida = File::create(&tmp).unwrap_or_else(|e| panic!("no se pudo crear {tmp}: {e}"));
    let mut codificador = GzEncoder::new(salida, Compression::default());
    io::copy(&mut entrada, &mut codificador).unwrap_or_else(|e| panic!("no se pudo comprimir {plano}: {e}"));
    let archivo = codificador.finish().unwrap_or_else(|e| panic!("no se pudo terminar {tmp}: {e}"));
    //en un disco de red, un error de escritura (cuota, disco lleno) puede aparecer recién al cerrar, y
    //Rust ignora los errores al cerrar: sync_all los hace aparecer antes de borrar el plano
    archivo.sync_all().unwrap_or_else(|e| panic!("no se pudo guardar {tmp}: {e}"));
    drop(archivo);
    fs::rename(&tmp, &gz).unwrap_or_else(|e| panic!("no se pudo renombrar {tmp}: {e}"));
    fs::remove_file(&plano).unwrap_or_else(|e| panic!("no se pudo borrar {plano}: {e}"));
}

//cuántos saltos de línea tiene base.tsv (o base.tsv.gz si ya se comprimió); None si no existe ninguno
pub fn lineas_tsv(base: &str) -> Option<usize> {
    let plano = format!("{base}.tsv");
    let contar = |bytes: &[u8]| bytes.iter().filter(|&&c| c == b'\n').count();
    if let Ok(bytes) = fs::read(&plano) {
        return Some(contar(&bytes));
    }
    let archivo = File::open(format!("{plano}.gz")).ok()?;
    let mut bytes = Vec::new();
    //un gz cortado no se puede leer entero: cuenta como incompleto
    GzDecoder::new(archivo).read_to_end(&mut bytes).ok()?;
    Some(contar(&bytes))
}

//la primera línea (el encabezado) de base.tsv o base.tsv.gz; None si no existe o no se puede leer.
//Del .gz descomprime solo lo necesario
pub fn encabezado_tsv(base: &str) -> Option<String> {
    let mut linea = String::new();
    if let Ok(archivo) = File::open(format!("{base}.tsv")) {
        io::BufRead::read_line(&mut io::BufReader::new(archivo), &mut linea).ok()?;
    } else {
        let archivo = File::open(format!("{base}.tsv.gz")).ok()?;
        io::BufRead::read_line(&mut io::BufReader::new(GzDecoder::new(archivo)), &mut linea).ok()?;
    }
    Some(linea.trim_end_matches(['\n', '\r']).to_string())
}

//borra base.tsv y base.tsv.gz (y un .tmp huérfano), para rehacer un mapa
pub fn borrar_tsv(base: &str) {
    for ext in ["tsv", "tsv.gz", "tsv.gz.tmp"] {
        let _ = fs::remove_file(format!("{base}.{ext}"));
    }
}
