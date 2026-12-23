use std::path::Path;
use yckr_contracts::BuildCommit;

fn main() {
    for line in BuildCommit::cargo_lines(Path::new(env!("CARGO_MANIFEST_DIR"))) {
        println!("{line}");
    }
}
