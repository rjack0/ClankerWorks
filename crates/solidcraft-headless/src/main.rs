//! Headless entry point sharing the existing SolidCraft CLI and MCP implementation.
fn main() -> std::process::ExitCode {
    if std::env::args().len() == 2 && std::env::args().nth(1).as_deref() == Some("--headless-build-id") {
        println!("solidcraft-headless {} (native CLI)", env!("CARGO_PKG_VERSION"));
        return std::process::ExitCode::SUCCESS;
    }
    solidcraft_cli::run()
}
