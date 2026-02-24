use std::sync::Arc;
use std::time::UNIX_EPOCH;

use block_knot::{
    ChainKind, ChainRegistry, DeploymentHelper, HealthSnapshot, HttpDeploymentAutomator,
    HttpRpcHealthClient, MemoryStorage, RollupEndpointConfig, RollupStack,
};
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(author, version, about = "Block Knot demo orchestrator", long_about = None)]
struct DemoCli {
    #[command(subcommand)]
    command: Option<DemoCommand>,
}

#[derive(Subcommand, Debug)]
enum DemoCommand {
    /// List chains and metadata
    List,
    /// Run a health check against a rollup RPC endpoint
    Health {
        #[arg(long, default_value = "Orbit_Knot")]
        chain: String,
    },
    /// Trigger the deployment helper for a rollup
    Deploy {
        #[arg(long, default_value = "Orbit_Knot")]
        chain: String,
    },
}

fn main() {
    let cli = DemoCli::parse();
    let mut registry = build_registry();

    match cli.command.unwrap_or(DemoCommand::List) {
        DemoCommand::List => list_chains(&registry),
        DemoCommand::Health { chain } => run_health_check(&mut registry, &chain),
        DemoCommand::Deploy { chain } => run_deployment(&registry, &chain),
    }
}

fn build_registry() -> ChainRegistry {
    let mut registry = ChainRegistry::new();
    registry.spawn_chain("Finance");
    registry.spawn_chain("Supply_Chain");
    registry.spawn_rollup("Orbit_Knot", RollupStack::ArbitrumOrbit);
    registry
        .configure_rollup_rpc("Orbit_Knot", "https://orbit.localhost/rpc")
        .expect("rollup should exist");
    registry
        .attach_deployment_helper(
            "Orbit_Knot",
            DeploymentHelper::new("Orbit Ops", "https://ops.localhost")
                .with_notes("managed via Arbitrum Orbit stack"),
        )
        .expect("rollup should exist");

    if let Some(finance) = registry.get_chain_mut("Finance") {
        finance.add_block("Transaction: 1000 units to User_B");
        finance.add_block("Transaction: 240 units to User_A");
    }

    if let Ok(env_cfg) =
        RollupEndpointConfig::from_env("ORBIT_KNOT", "Orbit_Knot", RollupStack::ArbitrumOrbit)
    {
        registry.ensure_rollup(env_cfg.name.clone(), env_cfg.stack);
        let _ = registry.configure_rollup_rpc(&env_cfg.name, env_cfg.rpc_endpoint.clone());
        let mut helper = DeploymentHelper::new("Orbit Ops", env_cfg.deployment_url.clone());
        if let Some(notes) = env_cfg.deployment_notes.clone() {
            helper = helper.with_notes(notes);
        }
        if let Some(auth) = env_cfg.auth_header.clone() {
            helper = helper.with_auth_header(auth);
        }
        let _ = registry.attach_deployment_helper(&env_cfg.name, helper);
    }

    let storage = Arc::new(MemoryStorage::new());
    registry.attach_storage_to_all(storage);

    registry
}

fn list_chains(registry: &ChainRegistry) {
    let metrics = registry.metrics_snapshot();
    println!(
        "Registry: {} chains ({} rollups / {} native)",
        metrics.total_chains, metrics.rollup_chains, metrics.native_chains
    );
    if !metrics.unhealthy_rollups.is_empty() {
        println!("Unhealthy rollups: {:?}", metrics.unhealthy_rollups);
    }
    println!("Active Chains:");
    for (name, profile) in registry.iter() {
        let mut info = match profile.kind() {
            ChainKind::Native => "Native".to_string(),
            ChainKind::EvmRollup(cfg) => {
                let rpc = cfg
                    .rpc_endpoint()
                    .map(|rpc| format!(" @ {}", rpc))
                    .unwrap_or_default();
                format!("{}{} ({:?})", cfg.stack(), rpc, cfg.state())
            }
        };
        if let Some(snapshot) = profile.rollup_config().and_then(|cfg| cfg.last_health()) {
            info.push_str(&format!(" | last health {}", format_snapshot(snapshot)));
        }
        println!(
            "- {} ({} blocks) [{}]",
            name,
            profile.blockchain().len(),
            info
        );
        if let Some(cfg) = profile.rollup_config() {
            if let Some(helper) = cfg.deployment() {
                println!("    deployment helper: {} ({})", helper.name, helper.url);
            }
            if !cfg.health_history().is_empty() {
                println!("    recent health checks: {}", cfg.health_history().len());
            }
        }
    }
}

fn run_health_check(registry: &mut ChainRegistry, chain: &str) {
    let rpc_client = HttpRpcHealthClient::default();
    match registry.check_rollup_health(chain, &rpc_client) {
        Ok(status) => println!(
            "{} health => ok={}, status={:?}, latency={:?}",
            chain, status.ok, status.status_code, status.latency_ms
        ),
        Err(err) => eprintln!("Health check failed for {}: {}", chain, err),
    }
}

fn run_deployment(registry: &ChainRegistry, chain: &str) {
    let automator = HttpDeploymentAutomator::default();
    match registry.trigger_deployment(chain, &automator) {
        Ok(report) => println!(
            "Deployment hook for {} accepted={} status={:?}",
            chain, report.accepted, report.status_code
        ),
        Err(err) => eprintln!("Deployment trigger failed for {}: {}", chain, err),
    }
}

fn format_snapshot(snapshot: &HealthSnapshot) -> String {
    match snapshot
        .timestamp
        .duration_since(UNIX_EPOCH)
        .map(|dur| dur.as_secs())
    {
        Ok(secs) => format!("{}s", secs),
        Err(_) => "n/a".into(),
    }
}
