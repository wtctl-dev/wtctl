mod cli;
mod orchestrator;
mod protocol;
mod server;

#[tokio::main]
#[expect(
    clippy::print_stdout,
    reason = "placeholder until the CLI's output code exists"
)]
async fn main() {
    println!("Hello, world!");
}
