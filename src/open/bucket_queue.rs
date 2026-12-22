use std::mem::size_of;

use crate::a_star::SearchNode;
use crate::open::{OpenList, open_key};

//Bucket queue de Dial, para contrastar con el radix heap. Un bucket por cada clave entera posible,
//en un arreglo circular, y un cursor que solo avanza: pop_min revisa bucket por bucket desde el
//cursor hasta encontrar uno con nodos.
//
//La clave es la misma open_key(f) de las demás estructuras (f en segmentos de 2^-18), así que la
//búsqueda es exacta y hace las mismas expansiones. El arreglo puede ser circular porque con la
//heurística octil (consistente) un hijo tiene f entre la de su padre y la de su padre + 2·√2, así que
//todas las claves de la open caben en [cursor, cursor + 2·√2·2^18], unas 741.456 claves: con 2^20
//buckets no hay dos claves distintas de la open en el mismo bucket.
//El costo es justamente ese: 2^20 buckets aunque la open tenga pocos nodos, y el cursor recorre
//2^18 buckets por cada unidad que sube f.
const BUCKET_BITS: u32 = 20;
const NUM_BUCKETS: usize = 1 << BUCKET_BITS;
const MASK: u64 = NUM_BUCKETS as u64 - 1;

//la clave de un nodo nuevo, con el mismo ajuste que los radix: el redondeo puede dejar la f de un
//hijo un segmento por debajo de la de su padre, y el cursor no puede retroceder.
//El cursor es la clave del último nodo sacado (como top en los radix); antes de la primera inserción
//no hay ninguno, y entonces arranca en la clave de ese nodo para no recorrer desde 0
fn clave(node: &SearchNode, cursor: &mut Option<u64>) -> u64 {
    let base = *cursor.get_or_insert(open_key(node.f));
    let key = open_key(node.f).max(base);
    assert!(key - base < NUM_BUCKETS as u64, "f = {} se sale de la ventana de buckets", node.f);
    key
}

//Versión de manual en Rust: un Vec por bucket. Entre claves iguales sale el último insertado (LIFO),
//igual que las demás. Cada bucket se queda con su capacidad aunque se vacíe
pub struct BucketQueueOpen {
    buckets: Vec<Vec<SearchNode>>,
    cursor: Option<u64>,
    len: usize,
}

impl Default for BucketQueueOpen {
    fn default() -> Self {
        Self { buckets: (0..NUM_BUCKETS).map(|_| Vec::new()).collect(), cursor: None, len: 0 }
    }
}

impl OpenList for BucketQueueOpen {
    const NAME: &'static str = "bucket-queue";

    fn insert(&mut self, node: SearchNode) {
        let key = clave(&node, &mut self.cursor);
        self.buckets[(key & MASK) as usize].push(node);
        self.len += 1;
    }

    fn pop_min(&mut self) -> Option<SearchNode> {
        if self.len == 0 {
            return None;
        }
        //con len > 0 ya hubo una inserción, así que el cursor existe
        let cursor = self.cursor.as_mut()?;
        loop {
            if let Some(node) = self.buckets[(*cursor & MASK) as usize].pop() {
                self.len -= 1;
                return Some(node);
            }
            *cursor += 1;
        }
    }

    fn size_in_bytes(&self) -> usize {
        size_of::<Self>()
            + self.buckets.capacity() * size_of::<Vec<SearchNode>>()
            + self.buckets.iter().map(|b| b.capacity() * size_of::<SearchNode>()).sum::<usize>()
    }

    fn used_bytes(&self) -> usize {
        self.len * size_of::<SearchNode>()
    }

    fn nodes(&self) -> impl Iterator<Item = &SearchNode> {
        self.buckets.iter().flatten()
    }
}

//Versión clásica de Dial: cada bucket es una lista enlazada. El arreglo de buckets es solo la cabeza
//de cada lista (un u32, 0 = vacía), y los nodos viven en un pool con el índice del siguiente.
//Los espacios del pool que se liberan quedan en una lista de libres y se reutilizan.
//Como 0 significa vacío, el arreglo se pide en ceros y el sistema no lo toca hasta que se usa
pub struct BucketQueueListaOpen {
    //índice + 1 en pool del primer nodo de cada bucket
    heads: Vec<u32>,
    //cada nodo con el índice + 1 del siguiente de su lista (0 = fin)
    pool: Vec<(SearchNode, u32)>,
    //índice + 1 del primer espacio libre de pool (0 = ninguno)
    free: u32,
    cursor: Option<u64>,
    len: usize,
}

impl Default for BucketQueueListaOpen {
    fn default() -> Self {
        Self { heads: vec![0; NUM_BUCKETS], pool: Vec::new(), free: 0, cursor: None, len: 0 }
    }
}

impl OpenList for BucketQueueListaOpen {
    const NAME: &'static str = "bucket-queue-lista";

    fn insert(&mut self, node: SearchNode) {
        let key = clave(&node, &mut self.cursor);
        let head = &mut self.heads[(key & MASK) as usize];
        //el nodo entra al principio de la lista, así sale primero (LIFO)
        let slot = if self.free != 0 {
            let slot = self.free;
            let entry = &mut self.pool[(slot - 1) as usize];
            self.free = entry.1;
            *entry = (node, *head);
            slot
        } else {
            self.pool.push((node, *head));
            u32::try_from(self.pool.len()).expect("más de u32::MAX nodos en la open")
        };
        *head = slot;
        self.len += 1;
    }

    fn pop_min(&mut self) -> Option<SearchNode> {
        if self.len == 0 {
            return None;
        }
        let cursor = self.cursor.as_mut()?;
        let mut bucket = (*cursor & MASK) as usize;
        while self.heads[bucket] == 0 {
            *cursor += 1;
            bucket = (*cursor & MASK) as usize;
        }
        let slot = self.heads[bucket];
        let (node, next) = self.pool[(slot - 1) as usize];
        self.heads[bucket] = next;
        self.pool[(slot - 1) as usize].1 = self.free;
        self.free = slot;
        self.len -= 1;
        Some(node)
    }

    fn size_in_bytes(&self) -> usize {
        size_of::<Self>()
            + self.heads.capacity() * size_of::<u32>()
            + self.pool.capacity() * size_of::<(SearchNode, u32)>()
    }

    fn used_bytes(&self) -> usize {
        self.len * size_of::<(SearchNode, u32)>()
    }

    fn nodes(&self) -> impl Iterator<Item = &SearchNode> {
        self.heads.iter().flat_map(move |&head| {
            let mut slot = head;
            std::iter::from_fn(move || {
                if slot == 0 {
                    return None;
                }
                let (ref node, next) = self.pool[(slot - 1) as usize];
                slot = next;
                Some(node)
            })
        })
    }
}
