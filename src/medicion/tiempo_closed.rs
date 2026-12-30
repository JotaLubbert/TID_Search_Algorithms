use std::cell::{Cell, RefCell};

use crate::a_star::{Coords, SearchNode};
use crate::closed::ClosedSet;

//Medición por resta del tiempo que usa el closed.
//Es la misma idea que en tiempo_open.rs, aplicada al closed. Las dos pasadas usan la open falsa
//(Repeticion de tiempo_open.rs), así que lo único que cambia entre ellas es el closed:
//1. con el closed envuelto en GrabadoClosed, que anota qué respondió cada get y en qué orden
//2. con RepeticionClosed, un closed falso que devuelve esas mismas respuestas en el mismo orden sin
//   buscar nada y no guarda lo que A* le inserta
//A* toma las mismas decisiones en las dos (los mismos g para comparar), así que la diferencia de
//tiempo es lo que costó el closed, incluido lo que su uso de la caché le cuesta al resto de A*.
//Anotar una respuesta (un push en un Vec) cuesta lo mismo que leerla en la repetición, así que ese
//costo se cancela en la resta.
//Orden de las pasadas: la open real envuelta en Grabado (deja lista la cinta de la open), luego las
//dos de aquí. Repeticion devuelve su cinta intacta al terminar, así que sirve para las dos.

thread_local! {
    //la grabación pasa por aquí porque A* crea el closed con new() y lo destruye antes de volver (no
    //viaja en el resultado): no hay otra forma de darle datos ni de sacárselos. Además guarda la
    //capacidad entre búsquedas: así grabar no pide memoria durante la búsqueda real
    static CINTA_CLOSED: RefCell<Vec<Option<SearchNode>>> = const { RefCell::new(Vec::new()) };
}

//Envoltorio que deja pasar todo al closed real y anota la respuesta de cada get
pub struct GrabadoClosed<C> {
    closed: C,
    //RefCell porque get recibe &self
    respuestas: RefCell<Vec<Option<SearchNode>>>,
}

impl<C: ClosedSet> ClosedSet for GrabadoClosed<C> {
    const NAME: &'static str = C::NAME;

    fn new() -> Self {
        //reutiliza el Vec (y su capacidad) de la búsqueda anterior
        let mut respuestas = CINTA_CLOSED.with(|cinta| std::mem::take(&mut *cinta.borrow_mut()));
        respuestas.clear();
        Self { closed: C::new(), respuestas: RefCell::new(respuestas) }
    }

    fn get(&self, c: Coords) -> Option<&SearchNode> {
        let node = self.closed.get(c);
        self.respuestas.borrow_mut().push(node.copied());
        node
    }

    fn insert(&mut self, node: SearchNode) {
        self.closed.insert(node);
    }

    //A* los pide al llegar a la meta y entran en el tiempo de esta pasada: es parte de lo que cuesta
    //el closed (RepeticionClosed devuelve 0)
    fn size_in_bytes(&self) -> usize {
        self.closed.size_in_bytes()
    }

    fn len(&self) -> usize {
        self.closed.len()
    }
}

impl<C> Drop for GrabadoClosed<C> {
    //A* destruye el closed al terminar: aquí la grabación queda lista para la próxima RepeticionClosed
    fn drop(&mut self) {
        let respuestas = std::mem::take(self.respuestas.get_mut());
        CINTA_CLOSED.with(|cinta| *cinta.borrow_mut() = respuestas);
    }
}

//Closed falso: devuelve la grabación en orden y no guarda lo que A* le inserta
pub struct RepeticionClosed {
    respuestas: Vec<Option<SearchNode>>,
    //Cell porque get recibe &self
    siguiente: Cell<usize>,
}

impl ClosedSet for RepeticionClosed {
    const NAME: &'static str = "repeticion";

    fn new() -> Self {
        Self { respuestas: CINTA_CLOSED.with(|cinta| std::mem::take(&mut *cinta.borrow_mut())), siguiente: Cell::new(0) }
    }

    fn get(&self, _c: Coords) -> Option<&SearchNode> {
        let i = self.siguiente.get();
        self.siguiente.set(i + 1);
        //si A* pide más get que en la búsqueda grabada, no es la misma búsqueda y la resta no vale
        self.respuestas.get(i).expect("RepeticionClosed: más get que en la búsqueda grabada").as_ref()
    }

    fn insert(&mut self, _node: SearchNode) {}

    fn size_in_bytes(&self) -> usize {
        0
    }

    fn len(&self) -> usize {
        0
    }
}

impl Drop for RepeticionClosed {
    //devuelve el Vec para que el próximo GrabadoClosed reutilice su capacidad
    fn drop(&mut self) {
        CINTA_CLOSED.with(|cinta| *cinta.borrow_mut() = std::mem::take(&mut self.respuestas));
    }
}
