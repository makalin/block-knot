use crate::ChainRegistry;
#[cfg(test)]
use crate::profile::RollupStack;
use crate::profile::{ChainKind, HealthSnapshot, RollupState};

/// Aggregated snapshot describing registry state.
#[derive(Clone, Debug)]
pub struct RegistryMetrics {
    pub total_chains: usize,
    pub native_chains: usize,
    pub rollup_chains: usize,
    pub unhealthy_rollups: Vec<String>,
    pub chain_states: Vec<ChainStatus>,
}

#[derive(Clone, Debug)]
pub struct ChainStatus {
    pub name: String,
    pub kind: ChainKind,
    pub state: Option<RollupState>,
    pub last_health: Option<HealthSnapshot>,
}

impl RegistryMetrics {
    pub fn capture(registry: &ChainRegistry) -> Self {
        let mut chain_states = Vec::new();
        let mut rollup_count = 0;
        let mut native_count = 0;
        let mut unhealthy = Vec::new();

        for (name, profile) in registry.iter() {
            match profile.kind() {
                ChainKind::Native => native_count += 1,
                ChainKind::EvmRollup(cfg) => {
                    rollup_count += 1;
                    if matches!(cfg.state(), RollupState::Degraded) {
                        unhealthy.push(name.clone());
                    }
                }
            }
            let state = match profile.kind() {
                ChainKind::Native => None,
                ChainKind::EvmRollup(cfg) => Some(cfg.state()),
            };
            let last_health = profile
                .rollup_config()
                .and_then(|cfg| cfg.last_health())
                .cloned();
            chain_states.push(ChainStatus {
                name: name.clone(),
                kind: profile.kind().clone(),
                state,
                last_health,
            });
        }

        Self {
            total_chains: registry.len(),
            native_chains: native_count,
            rollup_chains: rollup_count,
            unhealthy_rollups: unhealthy,
            chain_states,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChainRegistry;

    #[test]
    fn metrics_capture_counts() {
        let mut registry = ChainRegistry::new();
        registry.spawn_chain("Native");
        registry.spawn_rollup("Roll", RollupStack::OpStack);
        let metrics = RegistryMetrics::capture(&registry);
        assert_eq!(metrics.total_chains, 2);
        assert_eq!(metrics.rollup_chains, 1);
        assert_eq!(metrics.native_chains, 1);
    }
}
