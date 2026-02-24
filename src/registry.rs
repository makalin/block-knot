use std::collections::HashMap;
use std::sync::Arc;

use crate::block::Block;
use crate::blockchain::Blockchain;
use crate::errors::{BlockValidationError, DeploymentError, HealthCheckError, RegistryError};
use crate::metrics::RegistryMetrics;
use crate::ops::{DeploymentAutomator, DeploymentReport, RpcHealthClient};
use crate::profile::{
    ChainKind, ChainProfile, HealthSnapshot, RollupConfig, RollupStack, RollupState,
};
use crate::storage::ChainStorage;

/// The central orchestrator that manages multiple independent blockchains.
#[derive(Default, Debug)]
pub struct ChainRegistry {
    chains: HashMap<String, ChainProfile>,
}

impl ChainRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self {
            chains: HashMap::new(),
        }
    }

    /// Returns the number of chains currently managed by the registry.
    pub fn len(&self) -> usize {
        self.chains.len()
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.chains.is_empty()
    }

    /// Spawns a new chain if it does not already exist.
    /// Returns true when a new chain is created, false when the name was already taken.
    pub fn spawn_chain(&mut self, name: impl Into<String>) -> bool {
        let key = name.into();
        if self.chains.contains_key(&key) {
            return false;
        }
        self.insert_profile(key, ChainKind::Native)
    }

    /// Spawns a new EVM rollup backed by the requested stack.
    pub fn spawn_rollup(&mut self, name: impl Into<String>, stack: RollupStack) -> bool {
        self.insert_profile(name.into(), ChainKind::EvmRollup(RollupConfig::new(stack)))
    }

    /// Spawns multiple rollups at once, returning the count created.
    pub fn spawn_rollups<I>(&mut self, specs: I) -> usize
    where
        I: IntoIterator<Item = (String, RollupStack)>,
    {
        specs
            .into_iter()
            .filter(|(name, stack)| self.spawn_rollup(name.clone(), stack.clone()))
            .count()
    }

    /// Returns an immutable reference to a chain by name.
    pub fn get_chain(&self, name: &str) -> Option<&Blockchain> {
        self.chains.get(name).map(|profile| profile.blockchain())
    }

    /// Returns a mutable reference to a chain by name.
    pub fn get_chain_mut(&mut self, name: &str) -> Option<&mut Blockchain> {
        self.chains
            .get_mut(name)
            .map(|profile| profile.blockchain_mut())
    }

    /// Fetches the full chain profile, if it exists.
    pub fn get_profile(&self, name: &str) -> Option<&ChainProfile> {
        self.chains.get(name)
    }

    /// Mutable access to a profile for orchestration tweaks.
    pub fn get_profile_mut(&mut self, name: &str) -> Option<&mut ChainProfile> {
        self.chains.get_mut(name)
    }

    /// Ensures that a chain with the provided name exists and returns a mutable reference to it.
    pub fn ensure_chain(&mut self, name: impl Into<String>) -> &mut Blockchain {
        let key = name.into();
        use std::collections::hash_map::Entry;
        match self.chains.entry(key) {
            Entry::Occupied(entry) => entry.into_mut().blockchain_mut(),
            Entry::Vacant(entry) => {
                let chain = Blockchain::new(entry.key().clone());
                entry
                    .insert(ChainProfile::new(ChainKind::Native, chain))
                    .blockchain_mut()
            }
        }
    }

    /// Ensures that a rollup exists with the provided stack and returns its blockchain.
    pub fn ensure_rollup(
        &mut self,
        name: impl Into<String>,
        stack: RollupStack,
    ) -> &mut Blockchain {
        let key = name.into();
        use std::collections::hash_map::Entry;
        match self.chains.entry(key) {
            Entry::Occupied(mut entry) => {
                if !matches!(entry.get().kind(), ChainKind::EvmRollup(_)) {
                    let chain = Blockchain::new(entry.key().clone());
                    entry.insert(ChainProfile::new(
                        ChainKind::EvmRollup(RollupConfig::new(stack)),
                        chain,
                    ));
                }
                entry.into_mut().blockchain_mut()
            }
            Entry::Vacant(entry) => {
                let chain = Blockchain::new(entry.key().clone());
                entry
                    .insert(ChainProfile::new(
                        ChainKind::EvmRollup(RollupConfig::new(stack)),
                        chain,
                    ))
                    .blockchain_mut()
            }
        }
    }

    /// Removes a chain from the registry and returns it.
    pub fn remove_chain(&mut self, name: &str) -> Option<Blockchain> {
        self.chains
            .remove(name)
            .map(|profile| profile.into_blockchain())
    }

    /// Adds a block to the named chain, if the chain exists.
    pub fn add_block_to(&mut self, name: &str, data: impl Into<String>) -> Option<&Block> {
        self.get_chain_mut(name).map(|chain| chain.add_block(data))
    }

    /// Attaches a storage adapter to a specific chain.
    pub fn attach_storage_to_chain(
        &mut self,
        name: &str,
        storage: Arc<dyn ChainStorage>,
    ) -> Result<(), RegistryError> {
        let chain = self
            .chains
            .get_mut(name)
            .ok_or_else(|| RegistryError::ChainNotFound(name.to_string()))?;
        chain.blockchain_mut().attach_storage(storage);
        Ok(())
    }

    /// Attaches a storage adapter to all chains (useful for demos/tests).
    pub fn attach_storage_to_all(&mut self, storage: Arc<dyn ChainStorage>) {
        for profile in self.chains.values_mut() {
            profile.blockchain_mut().attach_storage(storage.clone());
        }
    }

    /// Sets the RPC endpoint for the given rollup chain.
    pub fn configure_rollup_rpc(
        &mut self,
        name: &str,
        endpoint: impl Into<String>,
    ) -> Result<(), RegistryError> {
        let cfg = self.rollup_config_mut(name)?;
        cfg.set_rpc_endpoint(endpoint);
        Ok(())
    }

    /// Attaches deployment helper metadata (sequencer, orbit tool, etc.)
    /// to a rollup chain.
    pub fn attach_deployment_helper(
        &mut self,
        name: &str,
        helper: crate::profile::DeploymentHelper,
    ) -> Result<(), RegistryError> {
        let cfg = self.rollup_config_mut(name)?;
        cfg.set_deployment_helper(helper);
        Ok(())
    }

    /// Checks the health of the named rollup using the provided client.
    pub fn check_rollup_health(
        &mut self,
        name: &str,
        client: &impl RpcHealthClient,
    ) -> Result<crate::ops::HealthStatus, HealthCheckError> {
        let endpoint = {
            let cfg = self.rollup_config(name)?;
            cfg.rpc_endpoint()
                .ok_or_else(|| HealthCheckError::MissingEndpoint(name.to_string()))?
                .to_string()
        };
        let status = client.check(&endpoint)?;
        let timestamp = std::time::SystemTime::now();
        if let Ok(cfg) = self.rollup_config_mut(name) {
            cfg.record_health(status.clone(), timestamp);
            cfg.set_state(if status.ok {
                RollupState::Active
            } else {
                RollupState::Degraded
            });
        }
        Ok(status)
    }

    /// Triggers deployment automation for the named rollup.
    pub fn trigger_deployment(
        &self,
        name: &str,
        automator: &impl DeploymentAutomator,
    ) -> Result<DeploymentReport, DeploymentError> {
        let cfg = self.rollup_config(name)?;
        let helper = cfg
            .deployment()
            .ok_or_else(|| DeploymentError::MissingHelper(name.to_string()))?;
        automator.trigger(helper)
    }

    /// Returns a snapshot of the last recorded health check.
    pub fn last_health_snapshot(&self, name: &str) -> Option<&HealthSnapshot> {
        self.get_profile(name)
            .and_then(|profile| profile.rollup_config())
            .and_then(|cfg| cfg.last_health())
    }

    /// Manually override a rollup's lifecycle state.
    pub fn set_rollup_state(
        &mut self,
        name: &str,
        state: RollupState,
    ) -> Result<(), RegistryError> {
        let cfg = self.rollup_config_mut(name)?;
        cfg.set_state(state);
        Ok(())
    }

    /// Iterates over all chains managed by the registry.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &ChainProfile)> {
        self.chains.iter()
    }

    /// Iterates over only the rollup chains.
    pub fn iter_rollups(&self) -> impl Iterator<Item = (&String, &RollupConfig)> {
        self.chains
            .iter()
            .filter_map(|(name, profile)| profile.rollup_config().map(|cfg| (name, cfg)))
    }

    /// Validates every managed chain, returning the first failure.
    pub fn verify_all(&self) -> Result<(), (String, BlockValidationError)> {
        for (name, profile) in &self.chains {
            if let Err(err) = profile.blockchain().verify_integrity() {
                return Err((name.clone(), err));
            }
        }
        Ok(())
    }

    /// Captures a metrics snapshot describing the current registry state.
    pub fn metrics_snapshot(&self) -> RegistryMetrics {
        RegistryMetrics::capture(self)
    }

    fn insert_profile(&mut self, key: String, kind: ChainKind) -> bool {
        if self.chains.contains_key(&key) {
            return false;
        }
        let chain = Blockchain::new(key.clone());
        self.chains.insert(key, ChainProfile::new(kind, chain));
        true
    }

    fn rollup_config(&self, name: &str) -> Result<&RollupConfig, RegistryError> {
        let profile = self
            .chains
            .get(name)
            .ok_or_else(|| RegistryError::ChainNotFound(name.to_string()))?;
        profile
            .rollup_config()
            .ok_or_else(|| RegistryError::NotARollup(name.to_string()))
    }

    fn rollup_config_mut(&mut self, name: &str) -> Result<&mut RollupConfig, RegistryError> {
        let profile = self
            .chains
            .get_mut(name)
            .ok_or_else(|| RegistryError::ChainNotFound(name.to_string()))?;
        profile
            .rollup_config_mut()
            .ok_or_else(|| RegistryError::NotARollup(name.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::HealthStatus;
    use crate::profile::{DeploymentHelper, RollupState};
    use crate::storage::MemoryStorage;
    use std::sync::Arc;

    struct MockHealthClient;

    impl RpcHealthClient for MockHealthClient {
        fn check(&self, endpoint: &str) -> Result<crate::ops::HealthStatus, HealthCheckError> {
            Ok(HealthStatus::new(true).with_message(format!("pinged {}", endpoint)))
        }
    }

    struct MockAutomator;

    impl DeploymentAutomator for MockAutomator {
        fn trigger(
            &self,
            helper: &crate::profile::DeploymentHelper,
        ) -> Result<DeploymentReport, DeploymentError> {
            if helper.url.contains("fail") {
                Err(DeploymentError::RequestFailed("boom".into()))
            } else {
                Ok(DeploymentReport::new(true).with_message("mock"))
            }
        }
    }

    #[test]
    fn spawn_chain_returns_expected_flags() {
        let mut registry = ChainRegistry::new();
        assert!(registry.spawn_chain("Finance"));
        assert!(!registry.spawn_chain("Finance"));
    }

    #[test]
    fn can_register_rollup_with_stack_metadata() {
        let mut registry = ChainRegistry::new();
        assert!(registry.spawn_rollup("Rollup_A", RollupStack::OpStack));
        let profile = registry.get_profile("Rollup_A").unwrap();
        assert_eq!(profile.blockchain().len(), 1);
        match profile.kind() {
            ChainKind::EvmRollup(cfg) => assert_eq!(cfg.stack(), &RollupStack::OpStack),
            _ => panic!("expected rollup"),
        }
    }

    #[test]
    fn configure_rollup_endpoints() {
        let mut registry = ChainRegistry::new();
        registry.spawn_rollup("Orbit_A", RollupStack::ArbitrumOrbit);
        registry
            .configure_rollup_rpc("Orbit_A", "https://orbit.example/rpc")
            .unwrap();
        registry
            .attach_deployment_helper(
                "Orbit_A",
                DeploymentHelper::new("Sequencer", "https://ops.example")
                    .with_notes("managed by DevOps"),
            )
            .unwrap();
        let cfg = registry
            .get_profile("Orbit_A")
            .and_then(|profile| profile.rollup_config())
            .unwrap();
        assert_eq!(cfg.rpc_endpoint(), Some("https://orbit.example/rpc"));
        assert!(cfg.deployment().is_some());
    }

    #[test]
    fn batch_rollup_creation_and_iteration() {
        let mut registry = ChainRegistry::new();
        let created = registry.spawn_rollups(vec![
            ("Finance_L2".into(), RollupStack::OpStack),
            ("Supply_L2".into(), RollupStack::ArbitrumOrbit),
        ]);
        assert_eq!(created, 2);
        assert_eq!(registry.iter_rollups().count(), 2);
    }

    #[test]
    fn ensure_rollup_promotes_existing_chain() {
        let mut registry = ChainRegistry::new();
        registry.ensure_chain("Legacy");
        registry.ensure_rollup("Legacy", RollupStack::OpStack);
        assert!(matches!(
            registry.get_profile("Legacy").unwrap().kind(),
            ChainKind::EvmRollup(_)
        ));
    }

    #[test]
    fn health_checks_and_deployments() {
        let mut registry = ChainRegistry::new();
        registry.spawn_rollup("Rollup_B", RollupStack::OpStack);
        registry
            .configure_rollup_rpc("Rollup_B", "https://rpc.example")
            .unwrap();
        registry
            .attach_deployment_helper(
                "Rollup_B",
                DeploymentHelper::new("deploy", "https://ops.example"),
            )
            .unwrap();

        let health = registry
            .check_rollup_health("Rollup_B", &MockHealthClient)
            .unwrap();
        assert!(health.ok);
        assert_eq!(
            health.message.as_deref(),
            Some("pinged https://rpc.example")
        );
        assert!(registry.last_health_snapshot("Rollup_B").is_some());
        assert_eq!(
            registry
                .get_profile("Rollup_B")
                .and_then(|p| p.rollup_config())
                .map(|cfg| cfg.state()),
            Some(RollupState::Active)
        );

        let report = registry
            .trigger_deployment("Rollup_B", &MockAutomator)
            .unwrap();
        assert!(report.accepted);
    }

    #[test]
    fn manual_state_override() {
        let mut registry = ChainRegistry::new();
        registry.spawn_rollup("Rollup_C", RollupStack::OpStack);
        registry
            .set_rollup_state("Rollup_C", RollupState::Degraded)
            .unwrap();
        assert_eq!(
            registry
                .get_profile("Rollup_C")
                .and_then(|p| p.rollup_config())
                .map(|cfg| cfg.state()),
            Some(RollupState::Degraded)
        );
    }

    #[test]
    fn storage_attachment_via_registry() {
        let storage = Arc::new(MemoryStorage::new());
        let mut registry = ChainRegistry::new();
        registry.spawn_chain("Persisted");
        registry
            .attach_storage_to_chain("Persisted", storage.clone())
            .unwrap();
        registry.add_block_to("Persisted", "Record A").unwrap();
        registry.attach_storage_to_all(storage.clone());
        let snapshot = storage.load_chain("Persisted").unwrap();
        assert_eq!(snapshot.len(), 2);
    }

    #[test]
    fn ensure_chain_is_idempotent() {
        let mut registry = ChainRegistry::new();
        registry.ensure_chain("IoT").add_block("A");
        registry.ensure_chain("IoT").add_block("B");
        assert_eq!(registry.get_chain("IoT").unwrap().len(), 3);
    }

    #[test]
    fn add_block_through_registry() {
        let mut registry = ChainRegistry::new();
        registry.spawn_chain("Supply");
        registry.add_block_to("Supply", "Shipment 1");
        registry.add_block_to("Supply", "Shipment 2");
        let chain = registry.get_chain("Supply").unwrap();
        assert_eq!(chain.len(), 3);
        assert!(registry.verify_all().is_ok());
    }
}
