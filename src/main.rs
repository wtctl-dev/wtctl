mod cli;
mod orchestrator;
mod protocol;
mod server;

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().collect();
    match cli::run(&args).await {
        cli::Outcome::Exit(status) => status,
        cli::Outcome::RunServer(format) => {
            let ended = server::run().await;
            cli::server_ended(ended.map_err(|e| (e.code(), e.to_string())), format)
        }
    }
}
