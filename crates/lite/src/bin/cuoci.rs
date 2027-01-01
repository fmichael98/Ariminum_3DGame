//! `cuoci PACCHETTO CARTELLA`: makes the light city from the package of the map.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let folders: Vec<String> = std::env::args().skip(1).collect();
    let [package, folder] = folders.as_slice() else {
        eprintln!("uso: cuoci CARTELLA-DEL-PACCHETTO CARTELLA-DI-USCITA");
        return ExitCode::FAILURE;
    };
    let mut say = |words: &str| eprintln!("cuoci: {words}");
    match game_lite::cook::cook(Path::new(package), Path::new(folder), &mut say) {
        Ok(_) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("cuoci: {problem}");
            ExitCode::FAILURE
        }
    }
}
