fn main() {
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args == ["--ui-colour-test"] {
            match scape_local::ui::colour_regression() {
                Ok((matrix, extra)) => println!(
                    "Win32 visual colour regression: PASS ({matrix} theme-language-effect cases; {extra} additional scenarios; hidden/synthetic only)"
                ),
                Err(e) => {
                    eprintln!("Win32 visual colour regression: FAIL: {e}");
                    std::process::exit(1)
                }
            }
            return;
        }
        if args == ["--colour-preview-proof"] {
            match scape_local::ui::colour_preview_proof() {
                Ok(p) => println!("Hidden native lighting panel proof: {}", p.display()),
                Err(e) => {
                    eprintln!("Hidden native lighting panel proof: FAIL: {e}");
                    std::process::exit(1)
                }
            }
            return;
        }
        if args == ["--ui-appearance-test"] {
            match scape_local::ui::appearance_regression() {
                Ok((matrix, extra)) => println!(
                    "Win32 appearance regression: PASS ({matrix} theme-language-page renders; {extra} additional checks; hidden/synthetic only)"
                ),
                Err(e) => {
                    eprintln!("Win32 appearance regression: FAIL: {e}");
                    std::process::exit(1)
                }
            }
            return;
        }
        if args == ["--readme-screenshots"] {
            match scape_local::ui::readme_screenshots() {
                Ok(paths) => {
                    for p in paths {
                        println!("Hidden synthetic README proof: {}",p.display());
                    }
                }
                Err(e) => {
                    eprintln!("Hidden synthetic README proof: FAIL: {e}");
                    std::process::exit(1)
                }
            }
            return;
        }
        if args == ["--theme-screenshots"] {
            match scape_local::ui::theme_screenshots() {
                Ok(paths) => {
                    for p in paths {
                        println!("Hidden native client proof: {}", p.display());
                    }
                }
                Err(e) => {
                    eprintln!("Hidden native client proof: FAIL: {e}");
                    std::process::exit(1)
                }
            }
            return;
        }
        if args == ["--ui-regression-test"] {
            match scape_local::ui::regression_gui() {
                Ok(n) => {
                    println!("Win32 UI regression: PASS ({n} scenarios; hidden/synthetic only)")
                }
                Err(e) => {
                    eprintln!("Win32 UI regression: FAIL: {e}");
                    std::process::exit(1)
                }
            }
            return;
        }
        if args == ["--ui-self-test"] {
            match scape_local::ui::smoke_gui() {
                Ok(n) => println!("Win32 UI smoke: PASS ({n} pages; simulated only)"),
                Err(e) => {
                    eprintln!("Win32 UI smoke: FAIL: {e}");
                    std::process::exit(1)
                }
            }
            return;
        }
        if args == ["--self-test"] {
            let mut s = scape_local::app::AppState::new();
            assert!(s.apply_simulated().is_ok());
            assert!(!s.is_live());
            println!("Scape Local simulation smoke: PASS (no hardware I/O)");
            return;
        }
        if args == ["--diagnostics"] {
            print!("{}", scape_local::app::AppState::new().diagnostics());
            return;
        }
        if !args.is_empty() {
            eprintln!(
                "Opção desconhecida; use --self-test, --ui-self-test, --ui-regression-test ou --diagnostics."
            );
            std::process::exit(2);
        }
        if let Err(e) = scape_local::ui::run() {
            eprintln!("Scape Local: {e}");
            std::process::exit(1);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("Scape Local requer Windows.");
        std::process::exit(1);
    }
}
