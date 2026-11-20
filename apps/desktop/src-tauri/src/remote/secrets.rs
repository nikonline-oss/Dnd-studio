//! Secrets for remote play.

use std::collections::HashMap;

use std::sync::Mutex as StdMutex;

use dnd_protocol::SessionId;

use crate::error::IpcError;

/// Where secrets are kept. The OS keychain in the app; memory in tests.
pub trait Secrets: Send + Sync + std::fmt::Debug {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> Result<(), IpcError>;
    fn delete(&self, key: &str);
}

/// The OS credential store (Windows Credential Manager, macOS Keychain, Secret Service).
#[derive(Debug, Default)]
pub struct OsKeychain;

const KEYCHAIN_SERVICE: &str = "DndStudio";

impl Secrets for OsKeychain {
    fn get(&self, key: &str) -> Option<String> {
        keyring::Entry::new(KEYCHAIN_SERVICE, key)
            .and_then(|e| e.get_password())
            .ok()
    }

    fn set(&self, key: &str, value: &str) -> Result<(), IpcError> {
        keyring::Entry::new(KEYCHAIN_SERVICE, key)
            .and_then(|e| e.set_password(value))
            .map_err(|e| {
                tracing::error!(error = %e, "keychain write failed");
                IpcError::internal("keychain_unavailable", e.to_string())
            })
    }

    fn delete(&self, key: &str) {
        if let Ok(entry) = keyring::Entry::new(KEYCHAIN_SERVICE, key) {
            let _ = entry.delete_credential();
        }
    }
}

/// Secrets in memory (tests).
#[derive(Debug, Default)]
pub struct MemorySecrets(StdMutex<HashMap<String, String>>);

impl Secrets for MemorySecrets {
    fn get(&self, key: &str) -> Option<String> {
        self.0.lock().ok()?.get(key).cloned()
    }

    fn set(&self, key: &str, value: &str) -> Result<(), IpcError> {
        if let Ok(mut map) = self.0.lock() {
            map.insert(key.to_owned(), value.to_owned());
        }
        Ok(())
    }

    fn delete(&self, key: &str) {
        if let Ok(mut map) = self.0.lock() {
            map.remove(key);
        }
    }
}

pub(super) fn host_key(server: &str) -> String {
    format!("host:{server}")
}
pub(super) fn gm_key(server: &str, session: SessionId) -> String {
    format!("gm:{server}/{session}")
}
pub(super) fn code_key(server: &str, session: SessionId) -> String {
    format!("code:{server}/{session}")
}
pub(super) fn token_key(server: &str, session: SessionId) -> String {
    format!("token:{server}/{session}")
}
