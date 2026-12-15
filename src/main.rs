mod a_star;
mod benchmark;
mod closed_set;
mod distances_types;
mod hasher;
mod judy;
mod judy_rapido;
mod map_visualization;
mod memory_counter;
mod open_list;
mod open_time;
mod radix_alt;
mod read_files;
mod robin_hood;
mod search_functions;
mod testing_functions;
mod timed;
mod veb;
mod write_files;

use std::collections::HashMap;

use crate::a_star::{Coords, SearchNode};
use crate::a_star::a_star;
use crate::hasher::CoordBuild;
use crate::judy::Judy;
use crate::judy_rapido::JudyRapido;
use crate::robin_hood::RobinHood;
use crate::testing_functions::test_astar_correctnes;
use crate::distances_types::octile_distance;
use crate::open_list::QuickHeapOpen;
use crate::read_files::read_map;


type CustomMap = [[bool; 2048]; 2048];

fn main() {
    // Sin --release los tiempos no son comparables.
    if cfg!(debug_assertions) {
        eprintln!("ERROR: compilado sin optimizaciones. Ejecuta con `cargo run --release`: en debug los tiempos no son comparables.");
        std::process::exit(1);
    }

    let mut array: Box<CustomMap> = vec![[false; 2048]; 2048].into_boxed_slice().try_into().unwrap();

    //################################ RECORDAR CAMBIAR ITERACIÓN AL CORRER ######################################

    // ---------------- open (corridas de las estructuras de la open) ----------------
    // read_files::read_map(&mut array, "maps/arena2.map");
    // let star_time = Instant::now();
    // let _ = testing_functions::test_visualizer(&mut array);
    // let finish = star_time.elapsed().as_millis();
    // print!("{}ms", finish)
    // testing_functions::correr_corridas(&mut array);

    let (alto, ancho) = read_map(&mut array, "maps/DragonAges/arena.map");
    let (start, goal) = ((10, 10), (19, 10));
    println!("mapa {ancho}x{alto}");

    match a_star::<QuickHeapOpen, RobinHood, _>(start, goal, &array, octile_distance) {
        Some(r) => println!(
            "distancia {:.4}, camino {} celdas, expansiones {}, generados {}",
            r.final_dis, r.path.len(), r.expansions, r.generated
        ),
        None => println!("sin camino (¿start o goal fuera del mapa o sobre un obstáculo?)"),
    }


}
