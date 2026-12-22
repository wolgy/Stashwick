//! `cargo run --features screenshots --bin ipc-bridge [addr]`: the app's commands over HTTP, for
//! scripts/media. See src/bridge.rs.
fn main() {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:7091".into());
    stashwick_lib::ipc_bridge(&addr);
}
