use std::cell::RefCell;
use std::hint::black_box;
use std::time::Instant;

use crate::a_star::{Coords, SearchNode};
use crate::closed::ClosedSet;
use crate::open::OpenList;

//Medición por traza del tiempo de la open y del closed: la otra forma de medir, además de la resta
//(tiempo_open.rs y tiempo_closed.rs). Se corre la búsqueda una vez con la open envuelta en GrabaOpen y
//el closed en GrabaClosed, que anotan cada operación que les hace A* y en qué orden (la traza). Después
//se repiten esas operaciones sobre una open nueva (reproducir_open) y sobre un closed nuevo
//(reproducir_closed), sin A*, cronometrando cada repetición entera.
//Comparada con la resta es más barata (Modo::Traza en run_map_struct_save), pero mide la estructura
//sola, con la caché para ella: no captura lo que su uso de la caché le cuesta al resto de A*, y por eso
//da menos tiempo que la resta, sobre todo en la open (probado en el scratchpad: entre 10 % y 28 %
//menos en la open, y entre 0 % y 22 % en el closed, según la estructura).
//Como el desempate es LIFO, todas las estructuras hacen la misma búsqueda: la traza es la misma para
//cualquier combinación de open y closed

#[derive(Clone, Copy)]
pub enum OpOpen {
    Insert(SearchNode),
    Pop,
}

#[derive(Clone, Copy)]
pub enum OpClosed {
    Get(Coords),
    Insert(SearchNode),
}

thread_local! {
    //guardan la capacidad de las trazas entre búsquedas, así grabar no pide memoria durante la búsqueda.
    //El closed además entrega aquí su traza, porque A* lo destruye antes de volver
    static TRAZA_OPEN: RefCell<Vec<OpOpen>> = const { RefCell::new(Vec::new()) };
    static TRAZA_CLOSED: RefCell<Vec<OpClosed>> = const { RefCell::new(Vec::new()) };
}

//Envoltorio que deja pasar todo a la open real y anota cada insert y pop_min
pub struct GrabaOpen<Open> {
    open: Open,
    ops: Vec<OpOpen>,
}

impl<Open: OpenList> Default for GrabaOpen<Open> {
    fn default() -> Self {
        let mut ops = TRAZA_OPEN.with(|traza| std::mem::take(&mut *traza.borrow_mut()));
        ops.clear();
        Self { open: Open::default(), ops }
    }
}

impl<Open: OpenList> OpenList for GrabaOpen<Open> {
    const NAME: &'static str = Open::NAME;

    fn insert(&mut self, node: SearchNode) {
        self.ops.push(OpOpen::Insert(node));
        self.open.insert(node);
    }

    fn pop_min(&mut self) -> Option<SearchNode> {
        self.ops.push(OpOpen::Pop);
        self.open.pop_min()
    }

    fn size_in_bytes(&self) -> usize {
        self.open.size_in_bytes()
    }

    fn used_bytes(&self) -> usize {
        self.open.used_bytes()
    }

    fn nodes(&self) -> impl Iterator<Item = &SearchNode> {
        self.open.nodes()
    }
}

//Envoltorio que deja pasar todo al closed real y anota cada get e insert. get recibe &self, así que la
//traza va en un RefCell
pub struct GrabaClosed<C> {
    closed: C,
    ops: RefCell<Vec<OpClosed>>,
}

impl<C: ClosedSet> ClosedSet for GrabaClosed<C> {
    const NAME: &'static str = C::NAME;

    fn new() -> Self {
        let mut ops = TRAZA_CLOSED.with(|traza| std::mem::take(&mut *traza.borrow_mut()));
        ops.clear();
        Self { closed: C::new(), ops: RefCell::new(ops) }
    }

    fn get(&self, coords: Coords) -> Option<&SearchNode> {
        self.ops.borrow_mut().push(OpClosed::Get(coords));
        self.closed.get(coords)
    }

    fn insert(&mut self, node: SearchNode) {
        self.ops.get_mut().push(OpClosed::Insert(node));
        self.closed.insert(node);
    }

    fn size_in_bytes(&self) -> usize {
        self.closed.size_in_bytes()
    }

    fn len(&self) -> usize {
        self.closed.len()
    }
}

impl<C> Drop for GrabaClosed<C> {
    fn drop(&mut self) {
        let ops = std::mem::take(self.ops.get_mut());
        TRAZA_CLOSED.with(|traza| *traza.borrow_mut() = ops);
    }
}

//Las dos trazas de una búsqueda. Al destruirse devuelve sus Vec, para reutilizar su capacidad
pub struct Traza {
    pub open: Vec<OpOpen>,
    pub closed: Vec<OpClosed>,
}

impl Traza {
    //se llama después de la búsqueda con GrabaOpen y GrabaClosed: la open viene en el resultado de A*,
    //y el closed ya dejó su traza al destruirse
    pub fn tomar<Open>(open: &mut GrabaOpen<Open>) -> Self {
        Self {
            open: std::mem::take(&mut open.ops),
            closed: TRAZA_CLOSED.with(|traza| std::mem::take(&mut *traza.borrow_mut())),
        }
    }
}

impl Drop for Traza {
    fn drop(&mut self) {
        let (open, closed) = (std::mem::take(&mut self.open), std::mem::take(&mut self.closed));
        TRAZA_OPEN.with(|traza| *traza.borrow_mut() = open);
        TRAZA_CLOSED.with(|traza| *traza.borrow_mut() = closed);
    }
}

//Repite las operaciones de la open sobre una nueva y devuelve los ns. Cuenta crearla pero no
//destruirla, como en A*, que la devuelve en el resultado y se destruye fuera del cronómetro.
//black_box impide que el compilador se salte operaciones cuyo resultado no se usa
pub fn reproducir_open<Open: OpenList>(ops: &[OpOpen]) -> u128 {
    let inicio = Instant::now();
    let mut open = Open::default();
    for op in ops {
        match *op {
            OpOpen::Insert(node) => open.insert(black_box(node)),
            OpOpen::Pop => {
                black_box(open.pop_min());
            }
        }
    }
    black_box(&open);
    let ns = inicio.elapsed().as_nanos();
    drop(open);
    ns
}

//Repite las operaciones del closed sobre uno nuevo y devuelve los ns. Cuenta crearlo y destruirlo,
//como en A*, que lo destruye antes de volver
pub fn reproducir_closed<C: ClosedSet>(ops: &[OpClosed]) -> u128 {
    let inicio = Instant::now();
    let mut closed = C::new();
    for op in ops {
        match *op {
            OpClosed::Get(coords) => {
                black_box(closed.get(black_box(coords)).map(|node| node.g));
            }
            OpClosed::Insert(node) => closed.insert(black_box(node)),
        }
    }
    black_box(&closed);
    drop(closed);
    inicio.elapsed().as_nanos()
}
