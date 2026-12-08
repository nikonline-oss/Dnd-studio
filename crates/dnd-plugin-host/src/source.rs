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
    /// Source read from a package installed in a campaign.
    ///
    /// The identity is real and verified, but the host refuses to run this level in this build:
    /// a guest is isolated as a process, not yet by OS rights (ADR-0068, EV-1.1b). The check is
    /// one condition, not a policy thread, so enabling it later stays a reviewed change.
    UntrustedPackage,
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

    /// An installed package's server module, pinned by the archive hash the campaign recorded.
    ///
    /// `sha256` must be the 64-hex archive hash; the caller is expected to have compared it with
    /// the inspection result, which is what makes the identity meaningful.
    pub fn installed_package(
        id: &str,
        source: &str,
        sha256: &str,
        generation: u64,
    ) -> Result<Self, crate::HostError> {
        let valid = sha256.len() == 64
            && sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if !valid {
            return Err(crate::HostError::InvalidInput(
                "a package identity must be a lowercase archive SHA-256",
            ));
        }
        if generation == 0 {
            return Err(crate::HostError::InvalidInput(
                "a package generation must be positive",
            ));
        }
        Ok(Self {
            id: id.to_owned(),
            source: source.to_owned(),
            sha256: sha256.to_owned(),
            generation,
            trust: ExecutionTrust::UntrustedPackage,
        })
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

    /// The source text this run would evaluate. Only reachable through a trust-checked value.
    #[must_use]
    pub fn source_text(&self) -> &str {
        &self.source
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
