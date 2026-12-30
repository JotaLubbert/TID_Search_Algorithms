//Instrumentos de medición: envoltorios que se ponen alrededor de la open o del closed sin cambiarlos.
//- memoria: allocator que cuenta bytes, Medido (máximo de memoria de la open), SinTamanos y el tamaño de un HashMap
//- tiempo_open: la medición por resta del tiempo de la open (Grabado, Repeticion)
//- tiempo_closed: la medición por resta del tiempo del closed (GrabadoClosed, RepeticionClosed)
pub mod memoria;
pub mod tiempo_open;
pub mod tiempo_closed;
