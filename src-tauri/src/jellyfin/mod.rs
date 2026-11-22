//! Jellyfin REST client. 100% server-authoritative: library/item types are
//! read from server fields (`CollectionType`, `Type`) and never inferred here.
pub mod client;
pub mod commands;
pub mod models;
pub mod store;

pub use client::Client;
pub use store::ConfigStore;
