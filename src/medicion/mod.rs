//Instrumentos de medición: envoltorios que se ponen alrededor de la open o del closed sin cambiarlos.
//- memoria: allocator que cuenta bytes, Medido (máximo de memoria de la open), SinTamanos y el tamaño de un HashMap
//- tiempo_open: la medición por resta del tiempo de la open (Grabado, Repeticion)
//- tiempo_closed: la medición por resta del tiempo del closed (GrabadoClosed, RepeticionClosed)
//- traza: la medición por traza del tiempo de la open y del closed (GrabaOpen, GrabaClosed, reproducir_*)
pub mod memoria;
pub mod tiempo_open;
pub mod tiempo_closed;
pub mod traza;
