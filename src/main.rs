// @moasis-feature:chat-first-release-mcp
// @provenance:rogan-core
mod server;
mod state;

use rmcp::{transport::stdio, ServiceExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = server::ReleaseMcp::new()?;
    let service = server.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
