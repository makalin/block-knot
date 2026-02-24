use std::collections::HashMap;
use std::sync::Mutex;

use crate::block::Block;

/// Trait describing persistence backends for blockchains managed by Block Knot.
pub trait ChainStorage: Send + Sync + std::fmt::Debug {
    fn load_chain(&self, name: &str) -> Option<Vec<Block>>;
    fn persist_block(&self, name: &str, block: &Block);
    fn persist_chain(&self, name: &str, blocks: &[Block]) {
        for block in blocks {
            self.persist_block(name, block);
        }
    }
}

/// Simple in-memory storage useful for demos and tests.
#[derive(Default, Debug)]
pub struct MemoryStorage {
    inner: Mutex<HashMap<String, Vec<Block>>>,
}

impl MemoryStorage {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ChainStorage for MemoryStorage {
    fn load_chain(&self, name: &str) -> Option<Vec<Block>> {
        self.inner.lock().ok()?.get(name).cloned()
    }

    fn persist_block(&self, name: &str, block: &Block) {
        if let Ok(mut guard) = self.inner.lock() {
            let entry = guard.entry(name.to_string()).or_insert_with(Vec::new);
            entry.push(block.clone());
        }
    }

    fn persist_chain(&self, name: &str, blocks: &[Block]) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.insert(name.to_string(), blocks.to_vec());
        }
    }
}
