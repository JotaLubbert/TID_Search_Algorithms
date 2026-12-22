mod a_star;
mod archivos;
mod closed;
mod experimentos;
mod heuristicas;
mod medicion;
mod open;
mod visualizacion;

//Lo de abajo solo lo usan las corridas comentadas en main: se deja importado para poder
//descomentarlas sin tocar nada más
#[allow(unused_imports)]
use std::collections::HashMap;
#[allow(unused_imports)]
use crate::a_star::{Coords, CustomMap, SearchNode};
#[allow(unused_imports)]
use crate::closed::{hasher::CoordBuild, judy::Judy, judy_rapido::JudyRapido, robin_hood::RobinHood};
#[allow(unused_imports)]
use crate::experimentos::{benchmark_closed, benchmark_open, corridas_closed::{self, test_astar_correctnes}, corridas_open};

fn main() {
    // Sin --release los tiempos no son comparables.
    if cfg!(debug_assertions) {
        eprintln!("ERROR: compilado sin optimizaciones. Ejecuta con `cargo run --release`: en debug los tiempos no son comparables.");
        std::process::exit(1);
    }

    let mut array: Box<CustomMap> = vec![[false; a_star::LADO_MAPA]; a_star::LADO_MAPA].into_boxed_slice().try_into().unwrap();

    //################################ RECORDAR CAMBIAR ITERACIÓN AL CORRER ######################################

    // ---------------- open (corridas de las estructuras de la open) ----------------
    corridas_open::correr_corridas(&mut array);
    // corridas_open::correr_combinaciones(&mut array, "combinaciones", corridas_open::Modo::Cronometrada);
    // radix heap contra bucket queue, con escenarios al azar (no necesita test_data/)
    // benchmark_open::comparar(&mut array, &["DragonAges", "Starcraft", "Mazes"], 10, 5, 5, "bench_open.tsv");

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

    // benchmark_closed::micro_directo();
    // benchmark_closed::bench_directo(&mut array, "tradicionales", "brc201d.map.scen", 5, 100);

    // corridas_closed::test_one_map::<HashMap<Coords, SearchNode>>(&mut array, "hashmap", "tradicionales", "brc201d.map.scen");
    // corridas_closed::test_one_map::<HashMap<Coords, SearchNode, CoordBuild>>(&mut array, "hashmap_hash_robin", "tradicionales", "brc201d.map.scen");
    // corridas_closed::test_one_map::<RobinHood>(&mut array, "robin_hood", "tradicionales", "Crossroads.map.scen");
    // corridas_closed::test_one_map::<Judy>(&mut array, "judy", "tradicionales", "brc201d.map.scen");
}
