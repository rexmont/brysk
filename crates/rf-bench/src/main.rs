fn main() {
    if let Err(e) = rf_bench::run() {
        eprintln!("bench error: {e:#}");
        std::process::exit(1);
    }
}
