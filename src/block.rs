use sha2::{Digest, Sha256};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::errors::BlockValidationError;

/// Represents a single, immutable block within a blockchain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub index: u64,
    pub timestamp_ms: u128,
    pub data: String,
    pub previous_hash: String,
    pub hash: String,
}

impl Block {
    /// Creates the first block that anchors a new blockchain instance.
    pub fn genesis(chain_name: &str) -> Self {
        let data = format!("Genesis block for {}", chain_name);
        Self::new_internal(0, data, "GENESIS".to_string())
    }

    /// Constructs a new block referencing the provided predecessor hash.
    pub fn new(index: u64, data: impl Into<String>, previous_hash: impl Into<String>) -> Self {
        Self::new_internal(index, data.into(), previous_hash.into())
    }

    fn new_internal(index: u64, data: String, previous_hash: String) -> Self {
        let timestamp_ms = current_timestamp_ms();
        let hash = Self::calculate_hash(index, timestamp_ms, &data, &previous_hash);
        Self {
            index,
            timestamp_ms,
            data,
            previous_hash,
            hash,
        }
    }

    fn calculate_hash(index: u64, timestamp_ms: u128, data: &str, previous_hash: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(index.to_be_bytes());
        hasher.update(timestamp_ms.to_be_bytes());
        hasher.update(data.as_bytes());
        hasher.update(previous_hash.as_bytes());
        let result = hasher.finalize();
        hex::encode(result)
    }

    /// Validates that `next` properly links to `self`.
    pub fn validate_link(&self, next: &Block) -> Result<(), BlockValidationError> {
        if next.index != self.index + 1 {
            return Err(BlockValidationError::MismatchedIndex {
                expected: self.index + 1,
                found: next.index,
            });
        }

        if next.previous_hash != self.hash {
            return Err(BlockValidationError::MismatchedPreviousHash);
        }

        let recalculated = Self::calculate_hash(
            next.index,
            next.timestamp_ms,
            &next.data,
            &next.previous_hash,
        );
        if recalculated != next.hash {
            return Err(BlockValidationError::CorruptedHash);
        }

        Ok(())
    }
}

impl fmt::Display for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Block #{} [ts={}, prev={}, hash={}, data={}]",
            self.index, self.timestamp_ms, self.previous_hash, self.hash, self.data
        )
    }
}

fn current_timestamp_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_changes_with_data() {
        let first = Block::new(1, "alpha", "prev");
        let second = Block::new(1, "beta", "prev");
        assert_ne!(first.hash, second.hash);
    }

    #[test]
    fn validate_link_happy_path() {
        let genesis = Block::genesis("demo");
        let mut next = Block::new(1, "payload", genesis.hash.clone());
        next.previous_hash = genesis.hash.clone();
        assert!(genesis.validate_link(&next).is_ok());
    }
}
