//Argumentos de línea de comandos, para correr una sola combinación (open, closed) por ejecución, por
//ejemplo en el cluster. Sin argumentos, main hace la corrida de siempre (correr_corridas)
use crate::experimentos::corridas_open::{Modo, nombres_closed, nombres_open};

pub struct Arguments {
    pub open: String,
    pub closed: String,
    pub mode: Modo,
    //subcarpeta dentro de test_result/ donde quedan los resultados
    pub salida: String,
    //si viene, solo se corre esa colección (una subcarpeta de test_data/); si no, todas
    pub coleccion: Option<String>,
    //con --estimar no se corre nada: se corren estos escenarios de cada mapa pendiente y se estima
    //cuánto tardaría la corrida (ver corridas_open::estimar)
    pub estimar: Option<usize>,
}

//escenarios por mapa de --estimar cuando no se le da un número
const MUESTRA_POR_DEFECTO: usize = 10;

pub fn read_args() -> Arguments {
    let (mut open, mut closed, mut salida, mut coleccion, mut estimar) = (None, None, None, None, None);
    let mut mode = Modo::Resta;
    //el primero es el nombre del ejecutable
    let mut args = std::env::args().skip(1).peekable();
    while let Some(flag) = args.next() {
        if flag == "--help" || flag == "-h" {
            ayuda();
            std::process::exit(0);
        }
        //--estimar es la única flag con valor opcional: el número solo se toma si lo que sigue es un número
        if flag == "--estimar" {
            let muestra = args.next_if(|valor| valor.parse::<usize>().is_ok())
                .map_or(MUESTRA_POR_DEFECTO, |valor| valor.parse().unwrap());
            //con uno solo no hay cómo calcular el margen
            if muestra < 2 {
                error("--estimar necesita al menos 2 escenarios por mapa");
            }
            estimar = Some(muestra);
            continue;
        }
        let Some(valor) = args.next() else { error(&format!("falta el valor de {flag}")) };
        match flag.as_str() {
            "--open" => open = Some(valor),
            "--closed" => closed = Some(valor),
            "--salida" => salida = Some(valor),
            "--coleccion" => coleccion = Some(valor),
            "--modo" => {
                mode = match valor.as_str() {
                    "resta" => Modo::Resta,
                    "completa" => Modo::Completa,
                    "solo-busqueda" => Modo::SoloBusqueda,
                    "traza" => Modo::Traza,
                    "ambos" => Modo::Ambos,
                    otro => error(&format!("modo desconocido: {otro}")),
                }
            }
            otro => error(&format!("argumento desconocido: {otro}")),
        }
    }
    let salida = salida.unwrap_or_else(|| error("falta --salida"));
    //la salida es una sola carpeta dentro de test_result/: con / o .. podría escribir en cualquier lado
    if salida.is_empty() || salida.contains('/') || salida == "." || salida == ".." {
        error(&format!("--salida debe ser el nombre de una carpeta, sin /: {salida}"));
    }
    Arguments {
        open: open.unwrap_or_else(|| error("falta --open")),
        closed: closed.unwrap_or_else(|| error("falta --closed")),
        mode,
        salida,
        coleccion,
        estimar,
    }
}

//devuelve `!` (nunca vuelve), así se puede usar en cualquier brazo de un match
pub fn error(mensaje: &str) -> ! {
    eprintln!("ERROR: {mensaje}. Usa --help para ver las opciones.");
    std::process::exit(2);
}

fn ayuda() {
    println!("Uso: SearchAlgorithms --open <open> --closed <closed> --salida <carpeta> [--modo <modo>] [--coleccion <colección>] [--estimar [n]]");
    println!();
    println!("Corre A* con esa combinación sobre los escenarios de test_data/ y deja los resultados en");
    println!("test_result/<carpeta>/<open>+<closed>/. Si se corta, al relanzarlo sigue desde el mapa en que iba.");
    println!("Sin argumentos hace la corrida de siempre (todas las opens con el HashMap como closed).");
    println!();
    println!("  --open        {}", nombres_open().join(", "));
    println!("  --closed      {}", nombres_closed().join(", "));
    println!("  --modo        resta (por defecto: tiempo total, de la open y del closed por resta), traza (lo mismo por");
    println!("                traza), ambos (resta y traza), solo-busqueda (solo el tiempo total), completa. Todos");
    println!("                menos solo-busqueda guardan también la búsqueda: camino, expansiones y memoria");
    println!("  --coleccion   una subcarpeta de test_data/ (ej. Starcraft); por defecto todas");
    println!("  --estimar     no corre la corrida: corre n escenarios de cada mapa pendiente (por defecto {MUESTRA_POR_DEFECTO}) con todas");
    println!("                las pasadas y estima cuánto tardaría cada modo en esta máquina. Deja el detalle en");
    println!("                test_result/<carpeta>/<open>+<closed>/estimacion*.tsv; no escribe resultados ni toma el candado");
}
