//! `cargo run -p engine --example download -- <folder>`
fn main() -> anyhow::Result<()> {
    let dir = std::env::args().nth(1).expect("a folder");
    println!("{}", engine::download(dir.as_ref())?.display());
    Ok(())
}
