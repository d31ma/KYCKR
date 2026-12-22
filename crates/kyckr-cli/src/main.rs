#![recursion_limit = "256"]

#[tokio::main]
async fn main() {
    kyckr_cli::KyckrCommandLine::run().await;
}
