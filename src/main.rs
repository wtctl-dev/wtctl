mod cli;
mod orchestrator;
mod protocol;
mod server;

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().collect();
    cli::run(&args)
}
