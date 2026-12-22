mod a_star;
mod archivos;
mod closed;
mod experimentos;
mod heuristicas;
mod medicion;
mod open;
mod visualizacion;
mod cli;

//Lo de abajo solo lo usan las corridas comentadas en main: se deja importado para poder
//descomentarlas sin tocar nada más
#[allow(unused_imports)]
use std::collections::HashMap;
#[allow(unused_imports)]
use crate::a_star::{Coords, CustomMap, SearchNode};
#[allow(unused_imports)]
use crate::closed::{hasher::CoordBuild, judy::Judy, judy_rapido::JudyRapido, robin_hood::RobinHood};
#[allow(unused_imports)]
use crate::experimentos::{benchmark_closed, corridas_closed::{self, test_astar_correctnes}, corridas_open};

fn main() {
    // Sin --release los tiempos no son comparables.
    if cfg!(debug_assertions) {
        eprintln!("ERROR: compilado sin optimizaciones. Ejecuta con `cargo run --release`: en debug los tiempos no son comparables.");
        std::process::exit(1);
    }

    //Compilado con AVX-512 (target-cpu de una CPU que lo tiene): si esta CPU no lo tiene, el programa
    //se caería con "illegal instruction" sin decir por qué
    #[cfg(target_feature = "avx512f")]
    {
        let faltan = avx512_faltantes();
        if !faltan.is_empty() {
            eprintln!("ERROR: el programa se compiló con AVX-512 y esta CPU no tiene {}. Compílalo en esta máquina (target-cpu=native).", faltan.join(", "));
            std::process::exit(1);
        }
    }

    //con argumentos se corre una sola combinación (open, closed): así se usa en el cluster (ver cli.rs).
    //Se leen antes de reservar el mapa para que --help y los errores salgan de inmediato
    let argumentos = (std::env::args().len() > 1).then(cli::read_args);

    let mut array: Box<CustomMap> = vec![[false; a_star::LADO_MAPA]; a_star::LADO_MAPA].into_boxed_slice().try_into().unwrap();

    if let Some(argumentos) = argumentos {
        corridas_open::correr_combo(&mut array, &argumentos);
        return;
    }

    //################################ RECORDAR CAMBIAR ITERACIÓN AL CORRER ######################################

    // ---------------- open (corridas de las estructuras de la open) ----------------
    corridas_open::correr_corridas(&mut array);
    // corridas_open::correr_combinaciones(&mut array, "combinaciones", corridas_open::Modo::Cronometrada);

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

//Extensiones de AVX-512 con que se compiló el programa y que esta CPU (o el sistema operativo) no tiene.
//No usa is_x86_feature_detected!: si la extensión está activada al compilar, esa macro responde true
//sin preguntarle a la CPU, que es justo el caso que hay que revisar. Por eso le pregunta con cpuid
#[cfg(target_feature = "avx512f")]
#[allow(unused_unsafe)] //según la versión de Rust, __cpuid y __cpuid_count son o no unsafe
fn avx512_faltantes() -> Vec<&'static str> {
    use std::arch::x86_64::{__cpuid, __cpuid_count, _xgetbv};

    let max_hoja = unsafe { __cpuid(0) }.eax;
    let hoja1 = unsafe { __cpuid(1) };
    //el sistema operativo tiene que guardar los registros de AVX-512 al cambiar de proceso: XCR0 con
    //los bits de SSE, AVX, máscaras y los ZMM (0xE6). XCR0 solo se puede leer si OSXSAVE está encendido
    let osxsave = hoja1.ecx & (1 << 27) != 0;
    let so_ok = osxsave && unsafe { _xgetbv(0) } & 0xE6 == 0xE6;
    let ebx7 = if max_hoja >= 7 { unsafe { __cpuid_count(7, 0) }.ebx } else { 0 };

    //(extensión, si se compiló con ella, su bit en cpuid hoja 7 EBX)
    let extensiones = [
        ("avx512f", cfg!(target_feature = "avx512f"), 16),
        ("avx512dq", cfg!(target_feature = "avx512dq"), 17),
        ("avx512cd", cfg!(target_feature = "avx512cd"), 28),
        ("avx512bw", cfg!(target_feature = "avx512bw"), 30),
        ("avx512vl", cfg!(target_feature = "avx512vl"), 31),
    ];
    extensiones
        .iter()
        .filter(|&&(_, compilada, bit)| compilada && !(so_ok && ebx7 & (1 << bit) != 0))
        .map(|&(nombre, _, _)| nombre)
        .collect()
}
