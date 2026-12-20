//! The acceptance tests (in `tests/`) and their fixture: the `reference` test
//! instance, rebuilt and served over HTTP.

pub use testdata::workspace_root;
use testdata::Instance;

/// Rebuild the `reference` instance into `target/instances/<db_name>/` (an own path
/// per test binary: they run in parallel) and serve it in-process on a random
/// port. Returns the base URL.
pub fn serve_reference(db_name: &str) -> String {
    let db = workspace_root().join("target/instances").join(db_name).join("kv.sqlite");
    Instance::new("reference").rebuild(&db).expect("rebuilding the reference instance");
    let dbs = koechel::serve::Databases { db: Some(db), ..Default::default() };
    let addr = koechel::serve::spawn(&dbs, "127.0.0.1:0".parse().unwrap()).expect("starting the server");
    format!("http://{addr}")
}
