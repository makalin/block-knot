use std::fmt;

use crate::blockchain::Blockchain;
use crate::ops::HealthStatus;

/// Extra context stored alongside each managed chain.
#[derive(Clone, Debug)]
pub struct ChainProfile {
    kind: ChainKind,
    blockchain: Blockchain,
}

impl ChainProfile {
    pub fn new(kind: ChainKind, blockchain: Blockchain) -> Self {
        Self { kind, blockchain }
    }

    /// Metadata describing how the chain is orchestrated.
    pub fn kind(&self) -> &ChainKind {
        &self.kind
    }

    /// Mutable metadata access for orchestration tweaks.
    pub fn kind_mut(&mut self) -> &mut ChainKind {
        &mut self.kind
    }

    /// Immutable access to the underlying blockchain.
    pub fn blockchain(&self) -> &Blockchain {
        &self.blockchain
    }

    /// Mutable access to the underlying blockchain.
    pub fn blockchain_mut(&mut self) -> &mut Blockchain {
        &mut self.blockchain
    }

    /// Consumes the profile, returning the owned blockchain.
    pub fn into_blockchain(self) -> Blockchain {
        self.blockchain
    }

    /// Returns the rollup config if the profile represents a rollup.
    pub fn rollup_config(&self) -> Option<&RollupConfig> {
        match &self.kind {
            ChainKind::EvmRollup(cfg) => Some(cfg),
            _ => None,
        }
    }

    /// Mutable rollup config access.
    pub fn rollup_config_mut(&mut self) -> Option<&mut RollupConfig> {
        match &mut self.kind {
            ChainKind::EvmRollup(cfg) => Some(cfg),
            _ => None,
        }
    }
}

/// Identifies the orchestration strategy for a chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainKind {
    /// A native, in-process blockchain managed entirely by Block Knot.
    Native,
    /// An EVM rollup leveraging a popular stack and optional deployment metadata.
    EvmRollup(RollupConfig),
}

/// Supported EVM rollup technology stacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RollupStack {
    OpStack,
    ArbitrumOrbit,
}

/// Operational data associated with an EVM rollup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollupConfig {
    stack: RollupStack,
    rpc_endpoint: Option<String>,
    deployment: Option<DeploymentHelper>,
    state: RollupState,
    health_history: Vec<HealthSnapshot>,
}

impl RollupConfig {
    pub fn new(stack: RollupStack) -> Self {
        Self {
            stack,
            rpc_endpoint: None,
            deployment: None,
            state: RollupState::Provisioning,
            health_history: Vec::new(),
        }
    }

    pub fn stack(&self) -> &RollupStack {
        &self.stack
    }

    pub fn rpc_endpoint(&self) -> Option<&str> {
        self.rpc_endpoint.as_deref()
    }

    pub fn deployment(&self) -> Option<&DeploymentHelper> {
        self.deployment.as_ref()
    }

    pub fn set_rpc_endpoint(&mut self, endpoint: impl Into<String>) {
        self.rpc_endpoint = Some(endpoint.into());
    }

    pub fn set_deployment_helper(&mut self, helper: DeploymentHelper) {
        self.deployment = Some(helper);
    }

    pub fn state(&self) -> RollupState {
        self.state
    }

    pub fn set_state(&mut self, state: RollupState) {
        self.state = state;
    }

    pub fn last_health(&self) -> Option<&HealthSnapshot> {
        self.health_history.last()
    }

    pub fn health_history(&self) -> &[HealthSnapshot] {
        &self.health_history
    }

    pub fn record_health(&mut self, status: HealthStatus, timestamp: std::time::SystemTime) {
        if self.health_history.len() == HEALTH_HISTORY_LIMIT {
            self.health_history.remove(0);
        }
        self.health_history
            .push(HealthSnapshot { status, timestamp });
    }
}

/// Simple cached record of the last RPC health check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthSnapshot {
    pub status: HealthStatus,
    pub timestamp: std::time::SystemTime,
}

const HEALTH_HISTORY_LIMIT: usize = 8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_history_caps_entries() {
        let mut cfg = RollupConfig::new(RollupStack::OpStack);
        for _ in 0..(HEALTH_HISTORY_LIMIT + 2) {
            cfg.record_health(HealthStatus::new(true), std::time::SystemTime::now());
        }
        assert_eq!(cfg.health_history().len(), HEALTH_HISTORY_LIMIT);
    }
}

/// Operational rollup lifecycle markers.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RollupState {
    Provisioning,
    Active,
    Degraded,
}

/// Links to external automation (deploy scripts, sequencer endpoints, etc.).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentHelper {
    pub name: String,
    pub url: String,
    pub notes: Option<String>,
    pub auth_header: Option<String>,
}

impl DeploymentHelper {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            notes: None,
            auth_header: None,
        }
    }

    pub fn with_notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }

    pub fn with_auth_header(mut self, header: impl Into<String>) -> Self {
        self.auth_header = Some(header.into());
        self
    }
}

impl fmt::Display for RollupStack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RollupStack::OpStack => write!(f, "OP Stack (Optimism)"),
            RollupStack::ArbitrumOrbit => write!(f, "Arbitrum Orbit"),
        }
    }
}
