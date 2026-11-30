mod app;
mod config;
mod device;
mod engine;
mod face;
mod protocol;
mod sensors;

use std::sync::mpsc;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("run") => run_service(),
        Some("-h") | Some("--help") | Some("help") => print_help(),
        Some(other) => {
            eprintln!("comando desconhecido: {other}");
            print_help();
            std::process::exit(2);
        }
        None => {
            if let Err(err) = app::launch() {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
    }
}

fn print_help() {
    println!(
        "\
gamdias          abre a tela interativa
gamdias run      grava no visor até Ctrl+C (para o serviço systemd)

O visor do Aura FL240 só aceita temperatura e os dois anéis.
A tela escolhe qual sensor entra em cada um."
    );
}

fn run_service() {
    if engine::python_service_active() {
        eprintln!("O serviço gamdias-display ainda está no controle do visor.");
        eprintln!("Pare ele antes:  sudo systemctl stop gamdias-display");
        std::process::exit(1);
    }
    let mut config = config::Config::load();
    config.drive = true;
    let engine = engine::Engine::start(config);
    let (tx, rx) = mpsc::channel();
    if let Err(err) = ctrlc::set_handler(move || {
        let _ = tx.send(());
    }) {
        eprintln!("não registrei o sinal de parada: {err}");
        std::process::exit(1);
    }
    let _ = rx.recv();
    drop(engine);
}
