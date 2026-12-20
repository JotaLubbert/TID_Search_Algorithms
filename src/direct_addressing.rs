use std::mem::size_of;

use crate::a_star::{Coords, SearchNode};
use crate::closed_set::ClosedSet;


const LADO_MAPA: usize = 2048;
const SIN_BLOQUE: u32 = u32::MAX;

type Celda = Option<SearchNode>;

pub struct DirectAddressing<const LADO: usize> {
    directorio: Vec<u32>,
    bloques: Vec<Box<[Celda]>>,
    len: usize,
}

impl<const LADO: usize> DirectAddressing<LADO> {
    const LADO_VALIDO: () = assert!(LADO.is_power_of_two() && LADO <= LADO_MAPA, "LADO debe ser potencia de dos y <= 2048");
    const SHIFT: u32 = LADO.trailing_zeros();
    const MASK: usize = LADO - 1;
    const BLOQUES_POR_FILA: usize = LADO_MAPA / LADO;

    fn nuevo() -> Self {
        let () = Self::LADO_VALIDO;
        DirectAddressing { directorio: vec![SIN_BLOQUE; Self::BLOQUES_POR_FILA * Self::BLOQUES_POR_FILA], bloques: Vec::new(), len: 0 }
    }

    #[inline]
    fn indices(c: Coords) -> (usize, usize) {
        let (x, y) = (c.0 as usize, c.1 as usize);
        let dir = (y >> Self::SHIFT) * Self::BLOQUES_POR_FILA + (x >> Self::SHIFT);
        let celda = ((y & Self::MASK) << Self::SHIFT) | (x & Self::MASK);
        (dir, celda)
    }

    #[inline]
    fn buscar(&self, c: Coords) -> Option<&SearchNode> {
        let (dir, celda) = Self::indices(c);
        let b = self.directorio[dir];
        if b == SIN_BLOQUE {
            return None;
        }
        self.bloques[b as usize][celda].as_ref()
    }

    fn guardar(&mut self, node: SearchNode) {
        let (dir, celda) = Self::indices(node.coords);
        if self.directorio[dir] == SIN_BLOQUE {
            self.directorio[dir] = self.bloques.len() as u32;
            self.bloques.push(vec![None; LADO * LADO].into_boxed_slice());
        }
        let slot = &mut self.bloques[self.directorio[dir] as usize][celda];
        if slot.is_none() {
            self.len += 1;
        }
        *slot = Some(node);
    }


    fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.directorio.capacity() * size_of::<u32>()
            + self.bloques.capacity() * size_of::<Box<[Celda]>>()
            + self.bloques.len() * LADO * LADO * size_of::<Celda>()
    }
}

macro_rules! cerrado_direct {
    ($alias:ident, $lado:expr, $nombre:expr) => {
        pub type $alias = DirectAddressing<$lado>;
        impl ClosedSet for DirectAddressing<$lado> {
            const NAME: &'static str = $nombre;
            fn new() -> Self { DirectAddressing::nuevo() }
            fn get(&self, c: Coords) -> Option<&SearchNode> { self.buscar(c) }
            fn insert(&mut self, node: SearchNode) { self.guardar(node) }
            fn len(&self) -> usize { self.len }
            fn size_in_bytes(&self) -> usize { self.bytes() }
        }
    };
}

cerrado_direct!(Direct, 2048, "direct");
cerrado_direct!(Direct16, 16, "direct16");
cerrado_direct!(Direct32, 32, "direct32");
cerrado_direct!(Direct64, 64, "direct64");
cerrado_direct!(Direct128, 128, "direct128");
