mod a_star;
mod benchmark;
mod direct_addressing;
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

#[allow(unused_imports)]
use std::collections::HashMap;

#[allow(unused_imports)]
use crate::a_star::{Coords, SearchNode};
#[allow(unused_imports)]
use crate::hasher::CoordBuild;
#[allow(unused_imports)]
use crate::judy::Judy;
#[allow(unused_imports)]
use crate::judy_rapido::JudyRapido;
#[allow(unused_imports)]
use crate::robin_hood::RobinHood;
#[allow(unused_imports)]
use crate::testing_functions::test_astar_correctnes;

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
    testing_functions::correr_corridas(&mut array);

    // ---------------- closed (corridas de las estructuras del closed) ----------------
    // tradicionales
    // test_astar_correctnes::<JudyRapido>(&mut array, "judy_rapido", "tradicionales", 5, false);
    // test_astar_correctnes::<Judy>(&mut array, "judy", "tradicionales", 5, false);
    // test_astar_correctnes::<HashMap<Coords, SearchNode>>(&mut array, "hashmap", "tradicionales", 5, false);
    // test_astar_correctnes::<RobinHood>(&mut array, "robin_hood", "tradicionales", 5, false);
    // test_astar_correctnes::<HashMap<Coords, SearchNode, CoordBuild>>(&mut array, "hashmap_hash_robin", "tradicionales", 5, false);

    // laberintos
    // test_astar_correctnes::<HashMap<Coords, SearchNode>>(&mut array, "hashmap", "laberintos", 1, true);
    // test_astar_correctnes::<HashMap<Coords, SearchNode, CoordBuild>>(&mut array, "hashmap_hash_robin", "laberintos", 1, true);
    // test_astar_correctnes::<RobinHood>(&mut array, "robin_hood", "laberintos", 1, true);
    // test_astar_correctnes::<Judy>(&mut array, "judy", "laberintos", 1, true);
    // test_astar_correctnes::<JudyRapido>(&mut array, "judy_rapido", "laberintos", 1, true);

    // terrain
    // test_astar_correctnes::<HashMap<Coords, SearchNode>>(&mut array, "hashmap", "terrain", 1, true);
    // test_astar_correctnes::<HashMap<Coords, SearchNode, CoordBuild>>(&mut array, "hashmap_hash_robin", "terrain", 1, true);
    // test_astar_correctnes::<RobinHood>(&mut array, "robin_hood", "terrain", 1, true);
    // test_astar_correctnes::<Judy>(&mut array, "judy", "terrain", 1, true);

    // benchmark::micro_directo();
    // benchmark::bench_directo(&mut array, "tradicionales", "brc201d.map.scen", 5, 100);

    // testing_functions::test_one_map::<HashMap<Coords, SearchNode>>(&mut array, "hashmap", "tradicionales", "brc201d.map.scen");
    // testing_functions::test_one_map::<HashMap<Coords, SearchNode, CoordBuild>>(&mut array, "hashmap_hash_robin", "tradicionales", "brc201d.map.scen");
    // testing_functions::test_one_map::<RobinHood>(&mut array, "robin_hood", "tradicionales", "Crossroads.map.scen");
    // testing_functions::test_one_map::<Judy>(&mut array, "judy", "tradicionales", "brc201d.map.scen");
}
