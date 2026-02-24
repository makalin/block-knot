use thiserror::Error;

/// Describes why a block failed integrity validation.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum BlockValidationError {
    #[error("block index mismatch (expected {expected}, found {found})")]
    MismatchedIndex { expected: u64, found: u64 },
    #[error("previous hash does not match chain state")]
    MismatchedPreviousHash,
    #[error("block hash does not match its content")]
    CorruptedHash,
}

/// Registry-specific failures when mutating chain metadata.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RegistryError {
    #[error("chain `{0}` does not exist")]
    ChainNotFound(String),
    #[error("chain `{0}` is not configured as an EVM rollup")]
    NotARollup(String),
}

/// Errors surfaced by RPC health checks.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum HealthCheckError {
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error("rollup `{0}` has no RPC endpoint configured")]
    MissingEndpoint(String),
    #[error("request failed: {0}")]
    RequestFailed(String),
}

/// Failures while invoking deployment automation hooks.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DeploymentError {
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error("rollup `{0}` has no deployment helper configured")]
    MissingHelper(String),
    #[error("request failed: {0}")]
    RequestFailed(String),
}

/// Configuration loading issues.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("missing environment variable `{0}`")]
    MissingEnv(String),
    #[error("invalid configuration: {0}")]
    Invalid(String),
    #[error("io error: {0}")]
    Io(String),
}
