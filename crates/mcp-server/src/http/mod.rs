//! HTTP server module — axum + socketioxide for the admin UI.

pub mod routes;
pub mod server;

pub use server::{run_http_server, run_http_server_with_shutdown};
