use std::env;

use crate::errors::ConfigError;
use crate::profile::RollupStack;

/// Describes externally supplied RPC + deployment endpoints for a rollup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollupEndpointConfig {
    pub name: String,
    pub stack: RollupStack,
    pub rpc_endpoint: String,
    pub deployment_url: String,
    pub deployment_notes: Option<String>,
    pub auth_header: Option<String>,
}

impl RollupEndpointConfig {
    /// Attempts to hydrate configuration from environment variables using the given prefix.
    ///
    /// For prefix `ORBIT`, this loader expects `ORBIT_RPC_ENDPOINT` and `ORBIT_DEPLOYMENT_URL`.
    pub fn from_env(
        prefix: &str,
        name: impl Into<String>,
        stack: RollupStack,
    ) -> Result<Self, ConfigError> {
        let rpc_var = format!("{}_RPC_ENDPOINT", prefix);
        let deploy_var = format!("{}_DEPLOYMENT_URL", prefix);
        let notes_var = format!("{}_DEPLOYMENT_NOTES", prefix);
        let auth_var = format!("{}_DEPLOYMENT_AUTH", prefix);
        let rpc_endpoint = env::var(&rpc_var).map_err(|_| ConfigError::MissingEnv(rpc_var))?;
        let deployment_url =
            env::var(&deploy_var).map_err(|_| ConfigError::MissingEnv(deploy_var))?;
        let deployment_notes = env::var(&notes_var).ok();
        let auth_header = env::var(&auth_var).ok();
        Ok(Self {
            name: name.into(),
            stack,
            rpc_endpoint,
            deployment_url,
            deployment_notes,
            auth_header,
        })
    }
}
