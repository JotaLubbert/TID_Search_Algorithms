use std::collections::HashMap;
use std::mem::size_of;

use crate::a_star::{Coords, SearchNode};
use crate::medicion::memoria::hashmap_heap_bytes;
use hasher::CoordBuild;

pub mod direct_addressing;
pub mod hasher;
pub mod judy;
pub mod judy_rapido;
pub mod robin_hood;

//Interfaz del closed: guarda el mejor nodo encontrado para cada casilla. A* lo usa para descartar
//los duplicados de la open y para reconstruir el camino.
pub trait ClosedSet {
    //nombre que usa en las carpetas de resultados (ver nombre_combo en experimentos/corridas_open.rs)
    const NAME: &'static str;
    fn new() -> Self;
    fn get(&self, c: Coords) -> Option<&SearchNode>;
    fn insert(&mut self, node: SearchNode);
    fn size_in_bytes(&self) -> usize;
    fn len(&self) -> usize;
}

impl ClosedSet for HashMap<Coords, SearchNode> {
    const NAME: &'static str = "hashmap";
    fn new() -> Self {HashMap::new()}
    fn get(&self, c: Coords) -> Option<&SearchNode> {HashMap::get(self, &c)}
    fn insert(&mut self, node: SearchNode) {HashMap::insert(self, node.coords, node);}
    fn len(&self) -> usize {HashMap::len(self)}
    fn size_in_bytes(&self) -> usize { close_size_in_bytes(self)}
}

impl ClosedSet for HashMap<Coords, SearchNode, CoordBuild> {
    const NAME: &'static str = "hashmap_hash_robin";
    fn new() -> Self {HashMap::with_hasher(CoordBuild::default())}
    fn get(&self, c: Coords) -> Option<&SearchNode> {HashMap::get(self, &c)}
    fn insert(&mut self, node: SearchNode) {HashMap::insert(self, node.coords, node);}
    fn len(&self) -> usize {HashMap::len(self)}
    fn size_in_bytes(&self) -> usize {close_size_in_bytes(self)}
}

//la usan los dos impl de HashMap de arriba (con SipHash y con CoordBuild)
fn close_size_in_bytes<S>(close: &HashMap<Coords, SearchNode, S>) -> usize {
    size_of::<HashMap<Coords, SearchNode, S>>() + hashmap_heap_bytes(close)
}
