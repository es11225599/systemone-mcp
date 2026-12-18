use std::process::ExitCode;

use rmcp::ServiceExt;
use systemone_mcp::client::SystemOneClient;
use systemone_mcp::config::get_config;
use systemone_mcp::server::SystemOneServer;

#[tokio::main]
async fn main() -> ExitCode {
    let cfg = match get_config() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("Error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let server = SystemOneServer::new(SystemOneClient::new(cfg));
    let service = match server.serve(rmcp::transport::stdio()).await {
        Ok(service) => service,
        Err(err) => {
            eprintln!("Error: {err}");
            return ExitCode::FAILURE;
        }
    };
    match service.waiting().await {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}
