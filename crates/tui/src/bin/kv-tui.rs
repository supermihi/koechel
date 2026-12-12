fn main() -> anyhow::Result<()> {
    koechel_tui::run(std::env::args_os(), koechel::serve::connect)
}
