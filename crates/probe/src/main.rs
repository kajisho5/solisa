mod formats;
mod report;
#[cfg(windows)]
mod wasapi;

fn main() {
    println!("solisa-probe {}", env!("CARGO_PKG_VERSION"));
}
