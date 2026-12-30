//! A dashboard with made-up data: `cargo run -p agent-graph-topology --example dashboard`.

use std::io;

fn main() -> io::Result<()> {
    agent_graph_topology::show_dashboard()
}
