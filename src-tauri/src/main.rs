#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    // la aplicación de una IA arranca «astro --mcp» para manejar el Astro abierto
    if std::env::args().any(|a| a == "--mcp") {
        astro_lib::mcp::enlace();
        return;
    }
    astro_lib::run()
}
