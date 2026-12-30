//! Shows all mascots: `cargo run -p agent-graph-topology --example mascots`.

use std::io;

fn main() -> io::Result<()> {
    agent_graph_topology::show_mascots()
}
