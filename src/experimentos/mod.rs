//Lo que se llama desde main: recorre mapas y escenarios, corre A* y escribe los resultados.
//- corridas_open: estructuras de la open (y pares open + closed)
//- corridas_closed: estructuras del closed
//- benchmark_closed: comparaciones rápidas del closed, por consola
pub mod benchmark_closed;
pub mod benchmark_open;
pub mod corridas_closed;
pub mod corridas_open;
