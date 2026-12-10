fn main() -> anyhow::Result<()> {
    koechel::cli::run(std::env::args_os())
}
