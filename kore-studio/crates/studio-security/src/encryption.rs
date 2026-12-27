//! Encryption module for secure data handling
//!
//! Provides symmetric encryption using SHA2 for key derivation

use crate::error::{Result, SecurityError};
use rand::Rng;
use sha2::{Digest, Sha256};

/// Encryption key wrapper
#[derive(Clone, Debug)]
pub struct EncryptionKey {
    key: Vec<u8>,
}

impl EncryptionKey {
    /// Create a new encryption key from a password
    pub fn from_password(password: &str, salt: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(password.as_bytes());
        hasher.update(salt);
        let result = hasher.finalize();
        Self {
            key: result.to_vec(),
        }
    }

    /// Generate a random key
    pub fn generate() -> Self {
        let mut rng = rand::thread_rng();
        let key: Vec<u8> = (0..32).map(|_| rng.gen()).collect();
        Self { key }
    }

    /// Get the key bytes
    pub fn as_bytes(&self) -> &[u8] {
        &self.key
    }
}

/// Encryption cipher for data protection
pub struct Cipher {
    key: EncryptionKey,
}

impl Cipher {
    pub fn new(key: EncryptionKey) -> Self {
        Self { key }
    }

    /// Encrypt plaintext using simple XOR with derived stream (not production-grade, demo only)
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>> {
        if plaintext.is_empty() {
            return Ok(Vec::new());
        }

        let mut rng = rand::thread_rng();
        let nonce: Vec<u8> = (0..16).map(|_| rng.gen()).collect();

        let mut ciphertext = vec![0u8; plaintext.len()];
        let key_bytes = self.key.as_bytes();

        for (i, &byte) in plaintext.iter().enumerate() {
            ciphertext[i] = byte ^ key_bytes[i % key_bytes.len()];
        }

        let mut result = nonce;
        result.extend_from_slice(&ciphertext);
        Ok(result)
    }

    /// Decrypt ciphertext
    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>> {
        if ciphertext.len() < 16 {
            return Err(SecurityError::DecryptionError(
                "Ciphertext too short".to_string(),
            ));
        }

        let key_bytes = self.key.as_bytes();
        let encrypted_data = &ciphertext[16..];

        let mut plaintext = vec![0u8; encrypted_data.len()];
        for (i, &byte) in encrypted_data.iter().enumerate() {
            plaintext[i] = byte ^ key_bytes[i % key_bytes.len()];
        }

        Ok(plaintext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encryption_key_from_password() {
        let key1 = EncryptionKey::from_password("password123", b"salt1");
        let key2 = EncryptionKey::from_password("password123", b"salt1");
        assert_eq!(key1.as_bytes(), key2.as_bytes());
    }

    #[test]
    fn test_encryption_key_different_passwords() {
        let key1 = EncryptionKey::from_password("password1", b"salt");
        let key2 = EncryptionKey::from_password("password2", b"salt");
        assert_ne!(key1.as_bytes(), key2.as_bytes());
    }

    #[test]
    fn test_encryption_key_different_salts() {
        let key1 = EncryptionKey::from_password("password", b"salt1");
        let key2 = EncryptionKey::from_password("password", b"salt2");
        assert_ne!(key1.as_bytes(), key2.as_bytes());
    }

    #[test]
    fn test_generate_key() {
        let key = EncryptionKey::generate();
        assert_eq!(key.as_bytes().len(), 32);
    }

    #[test]
    fn test_encrypt_decrypt_round_trip() {
        let key = EncryptionKey::generate();
        let cipher = Cipher::new(key);
        let plaintext = b"Hello, World!";

        let ciphertext = cipher.encrypt(plaintext).unwrap();
        let decrypted = cipher.decrypt(&ciphertext).unwrap();

        assert_eq!(plaintext, &decrypted[..]);
    }

    #[test]
    fn test_encrypt_empty_data() {
        let key = EncryptionKey::generate();
        let cipher = Cipher::new(key);
        let result = cipher.encrypt(b"").unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_decrypt_short_ciphertext() {
        let key = EncryptionKey::generate();
        let cipher = Cipher::new(key);
        let result = cipher.decrypt(b"short");
        assert!(result.is_err());
    }

    #[test]
    fn test_encrypt_large_data() {
        let key = EncryptionKey::generate();
        let cipher = Cipher::new(key);
        let plaintext = vec![42u8; 10000];

        let ciphertext = cipher.encrypt(&plaintext).unwrap();
        let decrypted = cipher.decrypt(&ciphertext).unwrap();

        assert_eq!(plaintext, decrypted);
    }

    #[test]
    fn test_cipher_different_encryptions() {
        let key = EncryptionKey::generate();
        let cipher = Cipher::new(key);
        let plaintext = b"test data";

        let ct1 = cipher.encrypt(plaintext).unwrap();
        let ct2 = cipher.encrypt(plaintext).unwrap();

        // Different encryptions due to nonce
        assert_ne!(ct1, ct2);

        // But both decrypt to same plaintext
        assert_eq!(cipher.decrypt(&ct1).unwrap(), plaintext);
        assert_eq!(cipher.decrypt(&ct2).unwrap(), plaintext);
    }
}
