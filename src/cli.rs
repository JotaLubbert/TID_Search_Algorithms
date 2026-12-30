//Argumentos de línea de comandos, para correr una sola combinación (open, closed) por ejecución, por
//ejemplo en el cluster. Sin argumentos, main hace la corrida de siempre (correr_corridas)
use crate::experimentos::corridas_open::{Modo, nombres_closed, nombres_open};

pub struct Arguments {
    pub open: String,
    pub closed: String,
    pub mode: Modo,
    //subcarpeta dentro de test_result/ donde quedan los resultados
    pub salida: String,
    //si viene, solo se corre esa colección (DragonAges, Starcraft o Mazes); si no, todas menos Mazes
    pub coleccion: Option<String>,
}

pub fn read_args() -> Arguments {
    let (mut open, mut closed, mut salida, mut coleccion) = (None, None, None, None);
    let mut mode = Modo::Resta;
    //el primero es el nombre del ejecutable
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--help" || flag == "-h" {
            ayuda();
            std::process::exit(0);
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
    }
}

//devuelve `!` (nunca vuelve), así se puede usar en cualquier brazo de un match
pub fn error(mensaje: &str) -> ! {
    eprintln!("ERROR: {mensaje}. Usa --help para ver las opciones.");
    std::process::exit(2);
}

fn ayuda() {
    println!("Uso: SearchAlgorithms --open <open> --closed <closed> --salida <carpeta> [--modo <modo>] [--coleccion <colección>]");
    println!();
    println!("Corre A* con esa combinación sobre los escenarios de test_data/ y deja los resultados en");
    println!("test_result/<carpeta>/<open>+<closed>/. Si se corta, al relanzarlo sigue desde el mapa en que iba.");
    println!("Sin argumentos hace la corrida de siempre (todas las opens con el HashMap como closed).");
    println!();
    println!("  --open        {}", nombres_open().join(", "));
    println!("  --closed      {}", nombres_closed().join(", "));
    println!("  --modo        resta (por defecto: tiempo total, de la open y del closed), solo-busqueda, completa");
    println!("  --coleccion   una subcarpeta de test_data/ (DragonAges, Starcraft, Mazes); por defecto todas menos Mazes");
}
