//! Credential storage backed by the operating-system keyring.
//!
//! Metadata uses `secret-tool` (libsecret), so secrets are not written into
//! configuration, logs, command arguments or the application database. If the
//! process cannot work with the keyring, the wrapper still exposes the existing
//! in-memory fallback for the current app run.

use std::collections::HashSet;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use pcc_core::{PccError, Result};

use crate::ai::AiCredentialStore;
use crate::ai_http::SessionCredentialStore;

const KEYRING_SERVICE: &str = "personal-command-center";
const KEYRING_LABEL: &str = "Personal Command Center AI key";

trait CredentialVault: Send + Sync {
    fn load(&self, provider_id: &str) -> Result<Option<String>>;
    fn save(&self, provider_id: &str, secret: &str) -> Result<()>;
    fn delete(&self, provider_id: &str) -> Result<()>;
}

/// AI credential store that persists in the OS keyring and caches in memory.
pub struct PersistentCredentialStore {
    session: SessionCredentialStore,
    vault: Arc<dyn CredentialVault>,
    checked: Mutex<HashSet<String>>,
}

impl PersistentCredentialStore {
    /// Construct a store backed by the system Secret Service through `secret-tool`.
    pub fn system() -> Self {
        Self::with_vault(Arc::new(SecretToolVault))
    }

    fn with_vault(vault: Arc<dyn CredentialVault>) -> Self {
        Self {
            session: SessionCredentialStore::new(),
            vault,
            checked: Mutex::new(HashSet::new()),
        }
    }

    fn lock_checked(&self) -> Result<std::sync::MutexGuard<'_, HashSet<String>>> {
        self.checked
            .lock()
            .map_err(|_| PccError::integration("The AI keyring cache is unavailable."))
    }
}

impl AiCredentialStore for PersistentCredentialStore {
    fn get(&self, provider_id: &str) -> Result<Option<String>> {
        if let Some(secret) = self.session.get(provider_id)? {
            return Ok(Some(secret));
        }
        {
            let checked = self.lock_checked()?;
            if checked.contains(provider_id) {
                return Ok(None);
            }
        }
        // Mark before lookup so a locked/unavailable keyring cannot cause a
        // blocking subprocess on every UI frame. The next app start retries.
        self.lock_checked()?.insert(provider_id.to_owned());
        let Some(secret) = self.vault.load(provider_id)? else {
            return Ok(None);
        };
        self.session.set(provider_id, &secret)?;
        Ok(Some(secret))
    }

    fn set(&self, provider_id: &str, secret: &str) -> Result<()> {
        let secret = secret.trim();
        if secret.is_empty() {
            return Err(PccError::validation("Enter an API key first."));
        }
        self.session.set(provider_id, secret)?;
        if let Err(error) = self.vault.save(provider_id, secret) {
            return Err(PccError::integration(format!(
                "The API key is loaded for this session but could not be saved to the OS keyring: {error}"
            )));
        }
        self.lock_checked()?.insert(provider_id.to_owned());
        Ok(())
    }

    fn delete(&self, provider_id: &str) -> Result<()> {
        self.session.delete(provider_id)?;
        self.lock_checked()?.insert(provider_id.to_owned());
        self.vault.delete(provider_id)
    }
}

struct SecretToolVault;

impl CredentialVault for SecretToolVault {
    fn load(&self, provider_id: &str) -> Result<Option<String>> {
        let output = secret_tool()
            .args([
                "lookup",
                "service",
                KEYRING_SERVICE,
                "provider",
                provider_id,
            ])
            .output()
            .map_err(secret_tool_unavailable)?;
        if output.status.success() {
            let secret = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            return Ok((!secret.is_empty()).then_some(secret));
        }
        if output.status.code() == Some(1) && output.stdout.is_empty() {
            return Ok(None);
        }
        Err(secret_tool_failure("read", &output.stderr))
    }

    fn save(&self, provider_id: &str, secret: &str) -> Result<()> {
        let mut child = secret_tool()
            .args([
                "store",
                "--label",
                KEYRING_LABEL,
                "service",
                KEYRING_SERVICE,
                "provider",
                provider_id,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(secret_tool_unavailable)?;
        if let Some(mut stdin) = child.stdin.take()
            && let Err(error) = stdin.write_all(secret.as_bytes())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(PccError::integration(format!(
                "Could not send the key to the OS keyring: {error}"
            )));
        }
        let output = child.wait_with_output().map_err(secret_tool_unavailable)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(secret_tool_failure("save", &output.stderr))
        }
    }

    fn delete(&self, provider_id: &str) -> Result<()> {
        let output = secret_tool()
            .args(["clear", "service", KEYRING_SERVICE, "provider", provider_id])
            .output()
            .map_err(secret_tool_unavailable)?;
        if output.status.success() || (output.status.code() == Some(1) && output.stdout.is_empty())
        {
            Ok(())
        } else {
            Err(secret_tool_failure("remove", &output.stderr))
        }
    }
}

fn secret_tool() -> Command {
    Command::new("secret-tool")
}

fn secret_tool_unavailable(error: std::io::Error) -> PccError {
    PccError::integration(format!(
        "The OS keyring tool 'secret-tool' is unavailable. Install libsecret-tools; the key can still be used for this run only: {error}"
    ))
}

fn secret_tool_failure(action: &str, stderr: &[u8]) -> PccError {
    let detail: String = String::from_utf8_lossy(stderr).chars().take(300).collect();
    let detail = detail.trim();
    PccError::integration(if detail.is_empty() {
        format!("Could not {action} the API key with the OS keyring.")
    } else {
        format!("Could not {action} the API key with the OS keyring: {detail}")
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[derive(Default)]
    struct MemoryVault {
        secrets: Mutex<HashMap<String, String>>,
        loads: AtomicUsize,
    }

    impl CredentialVault for MemoryVault {
        fn load(&self, provider_id: &str) -> Result<Option<String>> {
            self.loads.fetch_add(1, Ordering::SeqCst);
            Ok(self
                .secrets
                .lock()
                .map_err(|_| PccError::integration("test vault lock poisoned"))?
                .get(provider_id)
                .cloned())
        }

        fn save(&self, provider_id: &str, secret: &str) -> Result<()> {
            self.secrets
                .lock()
                .map_err(|_| PccError::integration("test vault lock poisoned"))?
                .insert(provider_id.to_owned(), secret.to_owned());
            Ok(())
        }

        fn delete(&self, provider_id: &str) -> Result<()> {
            self.secrets
                .lock()
                .map_err(|_| PccError::integration("test vault lock poisoned"))?
                .remove(provider_id);
            Ok(())
        }
    }

    #[test]
    fn persisted_key_is_loaded_by_a_new_store_instance() {
        let vault = Arc::new(MemoryVault::default());
        let first = PersistentCredentialStore::with_vault(vault.clone());
        first.set("deepseek", "secret-key").expect("save key");
        let second = PersistentCredentialStore::with_vault(vault);
        assert_eq!(
            second.get("deepseek").expect("load key").as_deref(),
            Some("secret-key")
        );
    }

    #[test]
    fn forget_removes_the_persisted_key_and_lookup_is_cached() {
        let vault = Arc::new(MemoryVault::default());
        let store = PersistentCredentialStore::with_vault(vault.clone());
        store.set("deepseek", "secret-key").expect("save key");
        store.delete("deepseek").expect("delete key");
        let reopened = PersistentCredentialStore::with_vault(vault.clone());
        assert_eq!(reopened.get("deepseek").expect("lookup"), None);
        assert_eq!(
            vault.loads.load(Ordering::SeqCst),
            1,
            "missing keys should be looked up once"
        );
    }
}
