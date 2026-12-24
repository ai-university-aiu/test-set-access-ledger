// Import the hash - Purpose: Secure Hash Algorithm 256-bit
use sha2::{Digest, Sha256};

// Derive an empty start - Purpose: A new hasher has read nothing
#[derive(Default)]
// Define the structure called PieceHasher - Purpose: Hash a large file piece by piece and count its bytes
pub struct PieceHasher {
    // Field holding the running hash - Purpose: Memory does not grow with file size
    digest: Sha256,
    // Field holding the running size - Purpose: The manifest records it
    size_bytes: u64,
}

// Implement the hasher - Purpose: Feed and finish
impl PieceHasher {
    // Define a function called hashing_update with a piece - Purpose: Add one piece
    pub fn hashing_update(&mut self, piece: &[u8]) {
        // Feed the hash - Purpose: Order matters
        self.digest.update(piece);
        // Count the bytes - Purpose: Size of the whole file
        self.size_bytes += piece.len() as u64;
    }

    // Define a function called hashing_finish - Purpose: Give the hash and the size
    pub fn hashing_finish(self) -> (String, u64) {
        // Return both - Purpose: Hexadecimal text
        (hashing_hex(&self.digest.finalize()), self.size_bytes)
    }
}

// Define a function called hashing_hex with bytes - Purpose: Write bytes as lowercase hexadecimal
fn hashing_hex(bytes: &[u8]) -> String {
    // Return the joined text - Purpose: Two characters per byte
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

// Define a function called hashing_hash_bytes with bytes - Purpose: Hash a short text already in memory
pub fn hashing_hash_bytes(bytes: &[u8]) -> String {
    // Return the hexadecimal hash - Purpose: Sixty-four characters
    hashing_hex(&Sha256::digest(bytes))
}

// Define a function called hashing_hash_canonical with a value - Purpose: Hash the canonical form of a JSON value
pub fn hashing_hash_canonical(value: &serde_json::Value) -> String {
    // Return the hash of the canonical text - Purpose: Equal content gives equal hashes
    hashing_hash_bytes(crate::canonical_json::canonical_json_write(value).as_bytes())
}
