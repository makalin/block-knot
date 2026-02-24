//! Block Knot 🪢
//!
//! A minimalist multi-chain orchestrator. The crate exposes three main
//! primitives:
//!
//! * [`Block`] — the atomic, hashed data structure
//! * [`Blockchain`] — an isolated ledger that owns a sequence of [`Block`]s
//! * [`ChainRegistry`] — a manager capable of hosting multiple chains at once
//!
//! See `src/bin/demo.rs` for a runnable example that mirrors the README.

mod block;
mod blockchain;
mod config;
mod errors;
mod metrics;
mod ops;
mod profile;
mod registry;
mod storage;

pub use block::Block;
pub use blockchain::Blockchain;
pub use config::RollupEndpointConfig;
pub use errors::{
    BlockValidationError, ConfigError, DeploymentError, HealthCheckError, RegistryError,
};
pub use metrics::{ChainStatus, RegistryMetrics};
#[cfg(feature = "async-ops")]
pub use ops::{AsyncHttpDeploymentAutomator, AsyncHttpRpcHealthClient};
pub use ops::{
    DeploymentAutomator, DeploymentReport, HealthStatus, HttpDeploymentAutomator,
    HttpRpcHealthClient, RpcHealthClient,
};
pub use profile::{
    ChainKind, ChainProfile, DeploymentHelper, HealthSnapshot, RollupConfig, RollupStack,
    RollupState,
};
pub use registry::ChainRegistry;
pub use storage::{ChainStorage, MemoryStorage};
