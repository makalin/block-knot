use std::sync::Arc;

use crate::block::Block;
use crate::errors::BlockValidationError;
use crate::storage::ChainStorage;

/// Represents an isolated ledger ("Knot") made of immutable blocks.
#[derive(Clone, Debug)]
pub struct Blockchain {
    name: String,
    blocks: Vec<Block>,
    storage: Option<Arc<dyn ChainStorage>>,
}

impl Blockchain {
    /// Creates a brand-new blockchain seeded with its Genesis block.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let mut blocks = Vec::with_capacity(1);
        blocks.push(Block::genesis(&name));
        Self {
            name,
            blocks,
            storage: None,
        }
    }

    /// Returns the display name of the chain.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Immutable access to the underlying block list.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Returns the most recent block.
    pub fn head(&self) -> &Block {
        self.blocks
            .last()
            .expect("a blockchain always stores at least the Genesis block")
    }

    /// The total number of blocks currently in the chain.
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Whether the blockchain contains zero blocks (never true after construction).
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Appends a block with the supplied payload to the chain.
    pub fn add_block(&mut self, data: impl Into<String>) -> &Block {
        let next_index = self.head().index + 1;
        let previous_hash = self.head().hash.clone();
        let block = Block::new(next_index, data, previous_hash);
        self.blocks.push(block);
        if let Some(storage) = &self.storage {
            if let Some(block) = self.blocks.last() {
                storage.persist_block(&self.name, block);
            }
        }
        self.blocks.last().expect("block just pushed must exist")
    }

    /// Ensures that every block still links to its predecessor.
    pub fn verify_integrity(&self) -> Result<(), BlockValidationError> {
        for window in self.blocks.windows(2) {
            let prev = &window[0];
            let curr = &window[1];
            prev.validate_link(curr)?;
        }
        Ok(())
    }

    /// Attaches a persistence backend and attempts to hydrate from it.
    pub fn attach_storage(&mut self, storage: Arc<dyn ChainStorage>) {
        if let Some(stored) = storage.load_chain(&self.name) {
            if !stored.is_empty() {
                self.blocks = stored;
            }
        } else {
            storage.persist_chain(&self.name, &self.blocks);
        }
        self.storage = Some(storage);
    }

    /// Detaches the storage adapter.
    pub fn detach_storage(&mut self) {
        self.storage = None;
    }

    /// Whether persistent storage is attached.
    pub fn has_storage(&self) -> bool {
        self.storage.is_some()
    }

    /// Forces a reload from storage, returning true when data was loaded.
    pub fn sync_from_storage(&mut self) -> bool {
        if let Some(storage) = &self.storage {
            if let Some(stored) = storage.load_chain(&self.name) {
                if !stored.is_empty() {
                    self.blocks = stored;
                    return true;
                }
            }
        }
        false
    }

    /// Persists the full chain snapshot.
    pub fn persist_snapshot(&self) {
        if let Some(storage) = &self.storage {
            storage.persist_chain(&self.name, &self.blocks);
        }
    }

    /// Returns the block with the provided hash.
    pub fn block_by_hash(&self, hash: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.hash == hash)
    }

    /// Returns the block with the provided index.
    pub fn block_by_index(&self, index: u64) -> Option<&Block> {
        self.blocks
            .get(index as usize)
            .filter(|block| block.index == index)
    }

    /// Returns the first block that satisfies the predicate.
    pub fn find_block<P>(&self, predicate: P) -> Option<&Block>
    where
        P: Fn(&Block) -> bool,
    {
        self.blocks.iter().find(|block| predicate(block))
    }

    /// Collects all blocks that satisfy the predicate.
    pub fn query_blocks<P>(&self, predicate: P) -> Vec<&Block>
    where
        P: Fn(&Block) -> bool,
    {
        self.blocks
            .iter()
            .filter(|block| predicate(block))
            .collect()
    }

    /// Searches block data for the provided keyword (case-insensitive).
    pub fn search_data<'a>(&'a self, keyword: &str) -> Vec<&'a Block> {
        let needle = keyword.to_lowercase();
        self.blocks
            .iter()
            .filter(|block| block.data.to_lowercase().contains(&needle))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::MemoryStorage;
    use std::sync::Arc;

    #[test]
    fn new_chain_has_genesis_block() {
        let chain = Blockchain::new("Finance");
        assert_eq!(chain.len(), 1);
        assert_eq!(chain.head().index, 0);
    }

    #[test]
    fn can_add_blocks() {
        let mut chain = Blockchain::new("IoT");
        chain.add_block("Sensor reading: 32");
        chain.add_block("Sensor reading: 33");
        assert_eq!(chain.len(), 3);
        assert!(chain.verify_integrity().is_ok());
    }

    #[test]
    fn query_helpers_work() {
        let mut chain = Blockchain::new("Query");
        chain.add_block("Payment 100 USD");
        chain.add_block("Payment 42 USD");
        chain.add_block("Refund 10 USD");
        let hash = chain.head().hash.clone();
        assert!(chain.block_by_hash(&hash).is_some());
        assert!(chain.block_by_index(2).is_some());
        assert!(chain.find_block(|b| b.data.contains("42")).is_some());
        let matches = chain.search_data("payment");
        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn attaches_memory_storage() {
        let storage = Arc::new(MemoryStorage::new());
        let mut chain = Blockchain::new("Persistent");
        chain.attach_storage(storage.clone());
        chain.add_block("Hello");
        chain.persist_snapshot();

        let mut other = Blockchain::new("Persistent");
        other.attach_storage(storage.clone());
        assert!(other.sync_from_storage());
        assert_eq!(other.len(), chain.len());
    }
}
