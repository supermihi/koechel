fn main() -> anyhow::Result<()> {
    koechel_term::tui::run(std::env::args_os(), koechel::serve::connect)
}
