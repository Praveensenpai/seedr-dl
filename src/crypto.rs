//! Encrypted credential persistence for unattended Seedr.cc re-authentication.

use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const CREDS_MAGIC: &[u8; 4] = b"SDR1";
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;

/// Email and password stored encrypted on disk for fallback re-login.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeedrCredentials {
    pub email: String,
    pub password: String,
}

/// Returns the separate key file path (`$XDG_DATA_HOME/seedr-dl/.key`).
#[must_use]
pub fn key_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME").map_or_else(
        || {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
            PathBuf::from(home).join(".local/share")
        },
        PathBuf::from,
    );
    base.join("seedr-dl/.key")
}

/// Returns the encrypted credentials file path (`~/.config/seedr-dl/creds.enc`).
#[must_use]
pub fn creds_path() -> PathBuf {
    crate::config::config_dir().join("creds.enc")
}

/// Restricts a file to owner read/write (`0600`) on Unix systems.
///
/// # Errors
/// Returns an error if updating filesystem permissions fails.
pub fn set_owner_only_file(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .with_context(|| format!("Failed to set 0600 permissions on {}", path.display()))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn set_owner_only_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .with_context(|| format!("Failed to set 0700 permissions on {}", path.display()))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Encrypts and persists Seedr credentials using the separate local key file.
///
/// # Errors
/// Returns an error if key generation, encryption, or writing files fails.
pub fn save_encrypted_credentials(email: &str, password: &str) -> Result<()> {
    save_encrypted_credentials_to(&creds_path(), &key_path(), email, password)
}

/// Loads and decrypts stored Seedr credentials if both files exist.
///
/// # Errors
/// Returns an error if reading or decrypting the credential files fails.
pub fn load_encrypted_credentials() -> Result<Option<SeedrCredentials>> {
    load_encrypted_credentials_from(&creds_path(), &key_path())
}

fn load_or_create_key_at(path: &Path) -> Result<[u8; KEY_LEN]> {
    if path.exists() {
        let bytes = fs::read(path)
            .with_context(|| format!("Failed to read key file {}", path.display()))?;
        let key: [u8; KEY_LEN] = bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("Invalid key length in {}", path.display()))?;
        set_owner_only_file(path)?;
        return Ok(key);
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
        set_owner_only_dir(parent)?;
    }

    let generated = Aes256Gcm::generate_key(OsRng);
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&generated);
    fs::write(path, key).with_context(|| format!("Failed to write key file {}", path.display()))?;
    set_owner_only_file(path)?;
    Ok(key)
}

/// Encrypts credentials into `creds_file` using the key at `key_file`.
///
/// # Errors
/// Returns an error if serialization, encryption, or file I/O fails.
pub fn save_encrypted_credentials_to(
    creds_file: &Path,
    key_file: &Path,
    email: &str,
    password: &str,
) -> Result<()> {
    let key = load_or_create_key_at(key_file)?;
    let cipher =
        Aes256Gcm::new_from_slice(&key).map_err(|_| anyhow::anyhow!("Invalid AES-256-GCM key"))?;
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

    let payload = serde_json::to_vec(&SeedrCredentials {
        email: email.to_string(),
        password: password.to_string(),
    })?;
    let ciphertext = cipher
        .encrypt(&nonce, payload.as_ref())
        .map_err(|e| anyhow::anyhow!("Failed to encrypt Seedr credentials: {e}"))?;

    if let Some(parent) = creds_file.parent() {
        fs::create_dir_all(parent)?;
        set_owner_only_dir(parent)?;
    }

    let mut blob = Vec::with_capacity(CREDS_MAGIC.len() + NONCE_LEN + ciphertext.len());
    blob.extend_from_slice(CREDS_MAGIC);
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&ciphertext);

    fs::write(creds_file, blob)
        .with_context(|| format!("Failed to write credentials to {}", creds_file.display()))?;
    set_owner_only_file(creds_file)?;
    Ok(())
}

/// Decrypts credentials from `creds_file` using the key at `key_file`.
///
/// # Errors
/// Returns an error if the encrypted blob is malformed or decryption fails.
pub fn load_encrypted_credentials_from(
    creds_file: &Path,
    key_file: &Path,
) -> Result<Option<SeedrCredentials>> {
    if !creds_file.exists() {
        return Ok(None);
    }
    if !key_file.exists() {
        bail!(
            "Encrypted credentials exist at {}, but key file {} is missing",
            creds_file.display(),
            key_file.display()
        );
    }

    let key_bytes = fs::read(key_file)
        .with_context(|| format!("Failed to read key file {}", key_file.display()))?;
    let key: [u8; KEY_LEN] = key_bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid key length in {}", key_file.display()))?;

    let blob = fs::read(creds_file)
        .with_context(|| format!("Failed to read credentials {}", creds_file.display()))?;
    let min_len = CREDS_MAGIC.len() + NONCE_LEN + 1;
    if blob.len() < min_len || &blob[..CREDS_MAGIC.len()] != CREDS_MAGIC {
        bail!(
            "Malformed encrypted credentials file {}",
            creds_file.display()
        );
    }

    let nonce_start = CREDS_MAGIC.len();
    let nonce_end = nonce_start + NONCE_LEN;
    let nonce = Nonce::from_slice(&blob[nonce_start..nonce_end]);
    let ciphertext = &blob[nonce_end..];

    let cipher =
        Aes256Gcm::new_from_slice(&key).map_err(|_| anyhow::anyhow!("Invalid AES-256-GCM key"))?;
    let plaintext = cipher.decrypt(nonce, ciphertext).map_err(|_| {
        anyhow::anyhow!("Failed to decrypt Seedr credentials (wrong key or tampered file)")
    })?;
    let creds: SeedrCredentials =
        serde_json::from_slice(&plaintext).context("Corrupted decrypted Seedr credentials")?;
    Ok(Some(creds))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_pair(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("seedr_dl_crypto_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        (
            root.clone(),
            root.join("config/creds.enc"),
            root.join("data/.key"),
        )
    }

    #[test]
    fn test_encrypt_decrypt_roundtrip_and_permissions() -> Result<()> {
        let (root, creds_file, key_file) = temp_pair("roundtrip");
        save_encrypted_credentials_to(&creds_file, &key_file, "user@example.com", "s3cr3t!")?;

        let raw = fs::read(&creds_file)?;
        assert!(!String::from_utf8_lossy(&raw).contains("s3cr3t!"));
        assert!(!String::from_utf8_lossy(&raw).contains("user@example.com"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let creds_mode = fs::metadata(&creds_file)?.permissions().mode() & 0o777;
            let key_mode = fs::metadata(&key_file)?.permissions().mode() & 0o777;
            assert_eq!(creds_mode, 0o600);
            assert_eq!(key_mode, 0o600);
        }

        let loaded = load_encrypted_credentials_from(&creds_file, &key_file)?;
        assert_eq!(
            loaded,
            Some(SeedrCredentials {
                email: "user@example.com".to_string(),
                password: "s3cr3t!".to_string(),
            })
        );
        let _ = fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn test_wrong_key_and_tampered_ciphertext_fail() -> Result<()> {
        let (root, creds_file, key_file) = temp_pair("tamper");
        save_encrypted_credentials_to(&creds_file, &key_file, "a@b.c", "pw123")?;

        let mut blob = fs::read(&creds_file)?;
        let last = blob.len() - 1;
        blob[last] ^= 0xFF;
        fs::write(&creds_file, &blob)?;
        assert!(load_encrypted_credentials_from(&creds_file, &key_file).is_err());

        save_encrypted_credentials_to(&creds_file, &key_file, "a@b.c", "pw123")?;
        fs::write(&key_file, [7u8; KEY_LEN])?;
        assert!(load_encrypted_credentials_from(&creds_file, &key_file).is_err());

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
