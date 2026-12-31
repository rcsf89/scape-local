//! Separate opt-in Windows candidate. This entry point has no command-line
//! hardware operations; the user must explicitly confirm every operation
//! in the native UI. The ordinary scape-local binary never calls run_live.
fn main() {
    #[cfg(target_os = "windows")]
    {
        if std::env::args_os().nth(1).is_some() {
            eprintln!("O candidato real não aceita comandos por linha de comandos.");
            std::process::exit(2);
        }
        if let Err(e) = scape_local::ui::run_live() {
            eprintln!("Scape Local (candidato real): {e}");
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("Scape Local requer Windows.");
        std::process::exit(1);
    }
}
