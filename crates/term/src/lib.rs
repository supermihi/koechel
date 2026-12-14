//! Köchel's terminal clients: the commands of `kv` that query, among them
//! `kv repl` and `kv tui`. They are API clients (D27): the caller connects them to a
//! server, so this crate knows no engine.

pub mod cli;
pub mod display;
pub mod outline;
pub mod repl;
pub mod tui;
