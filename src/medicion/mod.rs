//Instrumentos de medición: envoltorios que se ponen alrededor de la open o del closed sin cambiarlos.
//- memoria: allocator que cuenta bytes, Medido (máximo de memoria de la open), SinTamanos y el tamaño de un HashMap
//- tiempo_open: Cronometrado (cronómetro en cada operación de la open) y la medición por resta (Grabado, Repeticion)
//- tiempo_closed: Timed (cronómetro en cada get e insert del closed)
pub mod memoria;
pub mod tiempo_closed;
pub mod tiempo_open;
