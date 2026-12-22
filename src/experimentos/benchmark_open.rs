//Comparación rápida de la open: radix heap contra bucket queue (y BinaryHeap y el radix del crate como
//referencia). No necesita test_data/: genera sus propios escenarios al azar (con semilla fija) sobre
//los mapas de maps/, con inicio y meta en la misma componente conexa.
//
//Por cada escenario y estructura:
//- una búsqueda con Medido, para el máximo de memoria que reservó la open
//- una con Cronometrado, para el tiempo de la open sola (descontando lo que cuesta leer el reloj)
//- `reps` búsquedas limpias, intercaladas entre estructuras, de las que se guarda la mediana
//Todas tienen que hacer las mismas expansiones y llegar a la misma distancia; si no, se detiene.
//Escribe un TSV con una fila por escenario y estructura.
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::Write;
use std::time::Instant;

use crate::a_star::{Coords, CustomMap, SearchNode, a_star};
use crate::archivos::lectura::{read_folders, read_map};
use crate::heuristicas::octile_distance;
use crate::medicion::memoria::{Medido, SinTamanos};
use crate::medicion::tiempo_open::{Cronometrado, calibrar_reloj};
use crate::open::{BinaryHeapOpen, BucketQueueListaOpen, BucketQueueOpen, OpenList, RadixAltRoundOpen, RadixHeapOpen};

type Close = HashMap<Coords, SearchNode>;

struct Estructura {
    nombre: &'static str,
    //(expansiones, distancia, máximo de bytes de la open)
    memoria: fn(&CustomMap, Coords, Coords) -> (u64, f64, usize),
    //ns de la open sola, ya sin el costo del reloj
    open_ns: fn(&CustomMap, Coords, Coords) -> f64,
    //ns de la búsqueda completa
    total_ns: fn(&CustomMap, Coords, Coords) -> u128,
}

fn memoria<O: OpenList>(map: &CustomMap, s: Coords, g: Coords) -> (u64, f64, usize) {
    let r = a_star::<SinTamanos<Medido<O>>, Close, _>(s, g, map, octile_distance).unwrap();
    (r.expansions, r.final_dis, r.open.inner().peak_bytes())
}

fn open_ns<O: OpenList>(map: &CustomMap, s: Coords, g: Coords) -> f64 {
    let reloj = calibrar_reloj();
    let r = a_star::<SinTamanos<Cronometrado<O>>, Close, _>(s, g, map, octile_distance).unwrap();
    let c = r.open.inner();
    c.ns() as f64 - c.intervalos() as f64 * reloj
}

fn total_ns<O: OpenList>(map: &CustomMap, s: Coords, g: Coords) -> u128 {
    let inicio = Instant::now();
    let r = a_star::<SinTamanos<O>, Close, _>(s, g, map, octile_distance);
    let ns = inicio.elapsed().as_nanos();
    std::hint::black_box(r);
    ns
}

fn estructura<O: OpenList>() -> Estructura {
    Estructura { nombre: O::NAME, memoria: memoria::<O>, open_ns: open_ns::<O>, total_ns: total_ns::<O> }
}

//splitmix64: basta para elegir escenarios y no agrega dependencias
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

//casillas alcanzables desde `start` moviéndose en 4 direcciones (todo lo que se alcanza así también
//lo alcanza A* con 8 vecinos sin corner cutting)
fn componente(map: &CustomMap, start: Coords, alto: u32, ancho: u32) -> Vec<Coords> {
    let mut visto = vec![false; (alto * ancho) as usize];
    let mut cola = VecDeque::from([start]);
    visto[(start.1 * ancho + start.0) as usize] = true;
    let mut todas = Vec::new();
    while let Some((x, y)) = cola.pop_front() {
        todas.push((x, y));
        let vecinos = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
        for (nx, ny) in vecinos {
            if nx < ancho && ny < alto && map[ny as usize][nx as usize] && !visto[(ny * ancho + nx) as usize] {
                visto[(ny * ancho + nx) as usize] = true;
                cola.push_back((nx, ny));
            }
        }
    }
    todas
}

//escenarios al azar: inicio cualquiera transitable cuya componente tenga al menos 1.000 casillas,
//meta al azar dentro de esa componente
fn escenarios(map: &CustomMap, alto: u32, ancho: u32, n: usize, rng: &mut Rng) -> Vec<(Coords, Coords)> {
    let libres: Vec<Coords> = (0..alto)
        .flat_map(|y| (0..ancho).map(move |x| (x, y)))
        .filter(|&(x, y)| map[y as usize][x as usize])
        .collect();
    let mut out = Vec::new();
    let mut intentos = 0;
    while out.len() < n && intentos < 50 * n {
        intentos += 1;
        let start = libres[rng.below(libres.len())];
        let comp = componente(map, start, alto, ancho);
        if comp.len() < 1000 {
            continue;
        }
        let goal = comp[rng.below(comp.len())];
        if goal != start {
            out.push((start, goal));
        }
    }
    out
}

fn mediana(v: &mut [u128]) -> u128 {
    v.sort_unstable();
    v[v.len() / 2]
}

//`mapas_por_coleccion` mapas repartidos parejo en el orden alfabético de cada colección,
//`por_mapa` escenarios en cada uno y `reps` búsquedas limpias por estructura
pub fn comparar(map: &mut CustomMap, colecciones: &[&str], mapas_por_coleccion: usize, por_mapa: usize, reps: usize, salida: &str) {
    let estructuras = [
        estructura::<BinaryHeapOpen>(),
        estructura::<RadixHeapOpen>(),
        estructura::<RadixAltRoundOpen>(),
        estructura::<BucketQueueOpen>(),
        estructura::<BucketQueueListaOpen>(),
    ];
    let mut tsv = fs::File::create(salida).expect("no se pudo crear el TSV");
    writeln!(tsv, "coleccion\tmapa\tescenario\tsx\tsy\tgx\tgy\testructura\texpansiones\tdistancia\tpeak_bytes\topen_ns\ttotal_ns").unwrap();
    let mut rng = Rng(0x5EED_2026);

    for coleccion in colecciones {
        let mut mapas: Vec<String> = read_folders(&format!("maps/{coleccion}")).into_iter().collect();
        mapas.sort();
        let paso = (mapas.len() / mapas_por_coleccion).max(1);
        for nombre in mapas.iter().step_by(paso).take(mapas_por_coleccion) {
            let (alto, ancho) = read_map(map, &format!("maps/{coleccion}/{nombre}"));
            let lista = escenarios(map, alto, ancho, por_mapa, &mut rng);
            let inicio_mapa = Instant::now();
            for (i, &(s, g)) in lista.iter().enumerate() {
                let medidas: Vec<_> = estructuras.iter().map(|e| ((e.memoria)(map, s, g), (e.open_ns)(map, s, g))).collect();
                let ((exp0, dis0, _), _) = medidas[0];
                for (e, ((exp, dis, _), _)) in estructuras.iter().zip(&medidas) {
                    //BinaryHeap ordena por clave y luego seq igual que las demás, así que todas expanden lo mismo
                    assert!(*exp == exp0 && (dis - dis0).abs() < 1e-6,
                        "{} en {coleccion}/{nombre} {s:?}->{g:?}: {exp} expansiones y d = {dis}, el binary heap dio {exp0} y {dis0}",
                        e.nombre);
                }
                let mut tiempos = vec![Vec::with_capacity(reps); estructuras.len()];
                for _ in 0..reps {
                    for (e, t) in estructuras.iter().zip(&mut tiempos) {
                        t.push((e.total_ns)(map, s, g));
                    }
                }
                for ((e, ((exp, dis, peak), open)), t) in estructuras.iter().zip(&medidas).zip(&mut tiempos) {
                    writeln!(tsv, "{coleccion}\t{nombre}\t{i}\t{}\t{}\t{}\t{}\t{}\t{exp}\t{dis}\t{peak}\t{open:.0}\t{}",
                        s.0, s.1, g.0, g.1, e.nombre, mediana(t)).unwrap();
                }
            }
            println!("{coleccion}/{nombre}: {} escenarios en {:.1} s", lista.len(), inicio_mapa.elapsed().as_secs_f64());
        }
    }
}
