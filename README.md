# Block Knot 🪢

**Block Knot** is a minimalist, industrial-grade multi-chain orchestrator written in **Rust**. It serves as a "Chain Factory," allowing developers to spawn and manage multiple isolated blockchains from a single core registry.

## 🚀 The Core Concept

Traditional blockchain structures are often rigid. **Block Knot** is designed to be a "Lego-brick" engine. You can initialize independent ledgers (Knots) for different use cases—like Finance, Supply Chain, or IoT—while maintaining a unified management layer.

* **Multi-Chain Orchestration:** Manage distinct blockchains via a central `ChainRegistry`.
* **EVM Rollup Support:** Model OP Stack or Arbitrum Orbit rollups alongside native chains, including RPC + deployment metadata.
* **Ops Hooks:** Built-in HTTP/async health checks and deployment triggers wire Block Knot into real rollup infrastructure.
* **Configurable:** Load RPC + deployment endpoints from environment variables via `RollupEndpointConfig`.
* **Observability:** Metrics snapshots, rollup states, and health histories provide instant situational awareness.
* **Cryptographic Integrity:** Powered by `SHA-256` hashing for immutable block linking.
* **Memory Safety:** Leverages Rust’s ownership model to prevent data corruption between chains.
* **Minimalist Design:** Zero-bloat architecture focused on performance and clarity.

---

## 🛠️ Getting Started

### Prerequisites

You will need the Rust toolchain installed:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

```

### Installation

1. Clone the repository:
```bash
git clone https://github.com/makalin/block-knot.git
cd block-knot

```


2. Build the project:
```bash
cargo build --release

```



---

## 💻 Usage Example

Block Knot allows you to "tie" new chains into the registry instantly and wire up
rollup infrastructure endpoints:

```rust
use block_knot::{
    ChainRegistry, DeploymentHelper, HttpDeploymentAutomator, HttpRpcHealthClient,
    RollupEndpointConfig, RollupStack,
};

fn main() {
    let mut registry = ChainRegistry::new();

    registry.spawn_chain("Finance");
    registry.spawn_chain("Supply_Chain");
    registry.spawn_rollup("Orbit_Knot", RollupStack::ArbitrumOrbit);
    registry
        .configure_rollup_rpc("Orbit_Knot", "https://orbit.localhost/rpc")
        .unwrap();
    registry
        .attach_deployment_helper(
            "Orbit_Knot",
            DeploymentHelper::new("Orbit Ops", "https://ops.localhost"),
        )
        .unwrap();

    // Optional env override (expects ORBIT_KNOT_RPC_ENDPOINT, ORBIT_KNOT_DEPLOYMENT_URL...)
    if let Ok(cfg) = RollupEndpointConfig::from_env(
        "ORBIT_KNOT",
        "Orbit_Knot",
        RollupStack::ArbitrumOrbit,
    ) {
        registry.ensure_rollup(cfg.name.clone(), cfg.stack);
        registry
            .configure_rollup_rpc(&cfg.name, cfg.rpc_endpoint)
            .unwrap();
        let mut helper = DeploymentHelper::new("Orbit Ops", cfg.deployment_url);
        if let Some(notes) = cfg.deployment_notes {
            helper = helper.with_notes(notes);
        }
        if let Some(auth) = cfg.auth_header {
            helper = helper.with_auth_header(auth);
        }
        registry.attach_deployment_helper(&cfg.name, helper).unwrap();
    }

    let rpc = HttpRpcHealthClient::default();
    let status = registry
        .check_rollup_health("Orbit_Knot", &rpc)
        .expect("configured endpoint");
    println!("Orbit Knot RPC healthy? {}", status.ok);

    let automator = HttpDeploymentAutomator::default();
    let report = registry
        .trigger_deployment("Orbit_Knot", &automator)
        .expect("deployment helper available");
    println!("Deployment accepted? {}", report.accepted);

    let metrics = registry.metrics_snapshot();
    println!(
        "Chains => total:{} rollups:{} native:{}",
        metrics.total_chains, metrics.rollup_chains, metrics.native_chains
    );
}

```

### Rollup Metadata

Every registry entry exposes a `ChainProfile` describing whether it's native or an
EVM rollup and, if so, which stack powers it (OP Stack vs Arbitrum Orbit). Rollup
profiles can additionally hold RPC endpoints, `DeploymentHelper` metadata, and can
be probed with HTTP or async health checks via the provided
`HttpRpcHealthClient` / `AsyncHttpRpcHealthClient` utilities. The last few health
checks are stored inside a bounded history buffer, making it trivial to trend RPC
stability.

### Configuration & Metrics

Use `RollupEndpointConfig::from_env("ORBIT_KNOT", ...)` to hydrate RPC + deployment
URLs from environment variables (`ORBIT_KNOT_RPC_ENDPOINT`, `ORBIT_KNOT_DEPLOYMENT_URL`,
optional `ORBIT_KNOT_DEPLOYMENT_NOTES`, `ORBIT_KNOT_DEPLOYMENT_AUTH`). Combine this with
`ChainRegistry::metrics_snapshot()` to export fleet-level telemetry (counts of native vs
rollup chains, unhealthy rollups, etc.).

### CLI Demo

The demo binary exposes a small Clap-powered CLI:

```bash
cargo run --bin demo list
cargo run --bin demo health --chain Orbit_Knot
cargo run --bin demo deploy --chain Orbit_Knot
```

`list` prints registry metrics, deployment helpers, and recent health history, while
`health`/`deploy` invoke the ops hooks to exercise RPC and deployment endpoints.

### Async Ops Feature Flag

Enable the `async-ops` cargo feature to access the reqwest-based
`AsyncHttpRpcHealthClient` and `AsyncHttpDeploymentAutomator` implementations:

```bash
cargo test --features async-ops
```

---

## 🏗️ Architecture

1. **Registry:** The top-level orchestrator (the "Rope") holding all active chains.
2. **Blockchain (Knot):** A named instance with its own Genesis block and growth logic.
3. **Block:** The atomic unit containing index, timestamp, data, and the hash of the preceding block.
4. **Storage Adapter:** Plug in `ChainStorage` implementations (e.g., the built-in `MemoryStorage`) to persist chains across process restarts.

---

## 🤝 Contributing

This is an open-source project. Contributions regarding Proof-of-Stake logic, P2P networking, or persistent storage (Sled/RocksDB) are highly welcome.

**Author:** [Mehmet T. AKALIN](https://dv.com.tr/makalin/)

**Company:** [Digital Vision](https://dv.com.tr)
