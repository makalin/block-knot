# Block Knot 🪢

**Block Knot** is a minimalist, industrial-grade multi-chain orchestrator written in **Rust**. It serves as a "Chain Factory," allowing developers to spawn and manage multiple isolated blockchains from a single core registry.

## 🚀 The Core Concept

Traditional blockchain structures are often rigid. **Block Knot** is designed to be a "Lego-brick" engine. You can initialize independent ledgers (Knots) for different use cases—like Finance, Supply Chain, or IoT—while maintaining a unified management layer.

* **Multi-Chain Orchestration:** Manage distinct blockchains via a central `ChainRegistry`.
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

Block Knot allows you to "tie" new chains into the registry instantly:

```rust
use block_knot::{ChainRegistry, Block};

fn main() {
    let mut registry = ChainRegistry::new();

    // Spawn independent "Knots" (chains)
    registry.spawn_chain("Finance");
    registry.spawn_chain("Supply_Chain");

    // Interacting with a specific Knot
    if let Some(finance_knot) = registry.get_chain_mut("Finance") {
        finance_knot.add_block("Transaction: 1000 units to User_B");
        println!("Finance Knot Length: {}", finance_knot.blocks.len());
    }
}

```

---

## 🏗️ Architecture

1. **Registry:** The top-level orchestrator (the "Rope") holding all active chains.
2. **Blockchain (Knot):** A named instance with its own Genesis block and growth logic.
3. **Block:** The atomic unit containing index, timestamp, data, and the hash of the preceding block.

---

## 🤝 Contributing

This is an open-source project. Contributions regarding Proof-of-Stake logic, P2P networking, or persistent storage (Sled/RocksDB) are highly welcome.

**Author:** [Mehmet T. AKALIN](https://dv.com.tr/makalin/)

**Company:** [Digital Vision](https://dv.com.tr)
