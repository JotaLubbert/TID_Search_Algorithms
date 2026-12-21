//Heurísticas para A* en grillas de 8 vecinos. Las corridas usan la octil, que es exacta en un mapa sin
//obstáculos; la euclidiana queda como alternativa admisible (ver el comentario de open_key en open/mod.rs)
use crate::a_star::{Coords, Distance};

#[allow(dead_code)]
pub fn euclidean_distance(tup1: Coords, tup2: Coords) -> Distance {
    let dx = tup1.0 as f64 - tup2.0 as f64;
    let dy = tup1.1 as f64 - tup2.1 as f64;
    return (dx * dx + dy * dy).sqrt();
}

pub fn octile_distance(tup1: Coords, tup2: Coords) -> Distance {
    let dx = (tup1.0 as f64 - tup2.0 as f64).abs();
    let dy = (tup1.1 as f64 - tup2.1 as f64).abs();
    return dx.max(dy) + (std::f64::consts::SQRT_2 - 1.0) * dx.min(dy);
}
