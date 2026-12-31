use std::fs;
use std::io::Read;
use std::collections::HashSet;
use flate2::read::GzDecoder;

use crate::a_star::CustomMap;
#[derive(Clone, Copy, Debug)]
pub struct MapStats{
    pub start: (u32, u32),
    pub goal: (u32, u32),
    pub distance: f64,
}

pub fn is_travesable(c: u8)->bool{
    return matches!(c, b'.' | b'G' | b'S');
}

//Lee un texto plano o comprimido: si `path` no existe pero existe `path.gz`, lo descomprime.
//Así el resto del programa usa siempre el nombre sin .gz (ej. arena.map aunque esté arena.map.gz)
fn read_text(path: &str) -> String {
    let gz_path = if path.ends_with(".gz") { path.to_string() } else { format!("{path}.gz") };
    if !path.ends_with(".gz") && std::path::Path::new(path).is_file() {
        return fs::read_to_string(path).unwrap_or_else(|e| panic!("no se pudo leer {path}: {e}"));
    }
    let file = fs::File::open(&gz_path).unwrap_or_else(|e| panic!("no se pudo abrir {path} ni {gz_path}: {e}"));
    let mut text = String::new();
    GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("no se pudo descomprimir {gz_path}: {e}"));
    text
}

pub fn read_lines(path:&str)-> Vec<String>{
    read_text(path)
        .lines()  // split the string into an iterator of string slices
        .map(String::from)  // make each slice into a string
        .collect()  // gather them together into a vector
}

pub fn read_map(arr: &mut CustomMap, file_directory: &str) -> (u32, u32) {
    for fila in arr.iter_mut() {
        fila.fill(false);
    }
    let lines: Vec<String> = read_lines(file_directory);
    let height: u32 = lines[1][7..].trim().parse().unwrap();
    let width: u32 = lines[2][6..].trim().parse().unwrap();
    assert!(
        height <= 2048 && width <= 2048,
        "mapa {} de {}x{}: excede el máximo soportado (2048x2048)",
        file_directory, width, height
    );
    for (row, text) in lines.iter().skip(4).take(height as usize).enumerate() {
        for (col, ch) in text.chars().take(width as usize).enumerate() {
            arr[row][col] = is_travesable(ch as u8);
        }
    }
    (height, width)
}

pub fn decode_scen(line: String)->MapStats{
    let fields: Vec<&str> = line.split('\t').map(|f| f.trim()).collect();

    let start_x = fields[4].parse::<u32>().unwrap();
    let start_y = fields[5].parse::<u32>().unwrap();
    let goal_x = fields[6].parse::<u32>().unwrap();
    let goal_y= fields[7].parse::<u32>().unwrap();
    let distance: f64 = fields[8].parse::<f64>().unwrap();

    return MapStats{
        start: (start_x, start_y),
        goal: (goal_x, goal_y),
        distance: distance
    };
}

pub fn read_folders(folder: &str)->HashSet<String>{
    let paths = fs::read_dir(folder).unwrap();
    let mut files_found: HashSet<String> = HashSet::new();
    for file in paths{
        let name = file.unwrap();
        let name = name.file_name().to_str().unwrap().to_string();
        //un archivo comprimido se lista con su nombre sin .gz (ver read_text)
        let name = name.strip_suffix(".gz").map(String::from).unwrap_or(name);
        files_found.insert(name);
    }
    return files_found;
}