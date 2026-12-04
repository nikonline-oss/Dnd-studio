//! The only kind of source this host will execute, and under which trust.
//!
//! There is deliberately no constructor for untrusted packages in this slice. Running user
//! packages needs OS rights isolation, evidence and grants; until those exist, the host is
//! limited to internal fixtures. Omitting the constructor is the mechanism: a caller cannot
//! express "run this untrusted source" and hope for a policy check.

use sha2::{Digest, Sha256};

/// Why this source is allowed to run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutionTrust {
    /// Source shipped with the build for host scenarios. Not a package, not user content.
    InternalFixtures,
}

/// A bundle the host may evaluate, pinned by content hash and generation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllowedSource {
    id: String,
    source: String,
    sha256: String,
    generation: u64,
    trust: ExecutionTrust,
}

impl AllowedSource {
    /// An internal fixture. The hash is computed here, so the identity cannot drift from the text.
    pub fn internal_fixture(id: &str, source: &str, generation: u64) -> Self {
        Self {
            id: id.to_owned(),
            source: source.to_owned(),
            sha256: hash_hex(source.as_bytes()),
            generation,
            trust: ExecutionTrust::InternalFixtures,
        }
    }

    /// Stable fixture/package id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// SHA-256 of the source text, echoed by the helper and checked by the host.
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// Package generation this source belongs to.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Trust this source runs under.
    pub fn trust(&self) -> ExecutionTrust {
        self.trust
    }

    pub(crate) fn source(&self) -> &str {
        &self.source
    }
}

/// Lowercase hex SHA-256, the same encoding the package and catalog layers use.
pub(crate) fn hash_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}
