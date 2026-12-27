//! Encryption module

use crate::error::{Result, SecurityError};
use rand::Rng;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug)]
pub struct EncryptionKey {
    key: Vec<u8>,
}

impl EncryptionKey {
    pub fn from_password(password: &str, salt: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(password.as_bytes());
        hasher.update(salt);
        Self { key: hasher.finalize().to_vec() }
    }

    pub fn generate() -> Self {
        let mut rng = rand::thread_rng();
        Self { key: (0..32).map(|_| rng.gen()).collect() }
    }

    pub fn as_bytes(&self) -> &[u8] { &self.key }
}

pub struct Cipher { key: EncryptionKey }

impl Cipher {
    pub fn new(key: EncryptionKey) -> Self { Self { key } }

    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>> {
        if plaintext.is_empty() { return Ok(Vec::new()); }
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

    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>> {
        if ciphertext.len() < 16 {
            return Err(SecurityError::DecryptionError("Ciphertext too short".to_string()));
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

    #[test] fn test_key_from_password() {
        assert_eq!(EncryptionKey::from_password("p", b"s").as_bytes(),
                   EncryptionKey::from_password("p", b"s").as_bytes());
    }
    #[test] fn test_key_different() {
        assert_ne!(EncryptionKey::from_password("p1", b"s").as_bytes(),
                   EncryptionKey::from_password("p2", b"s").as_bytes());
    }
    #[test] fn test_key_salt_diff() {
        assert_ne!(EncryptionKey::from_password("p", b"s1").as_bytes(),
                   EncryptionKey::from_password("p", b"s2").as_bytes());
    }
    #[test] fn test_generate() {
        assert_eq!(EncryptionKey::generate().as_bytes().len(), 32);
    }
    #[test] fn test_encrypt_decrypt() {
        let c = Cipher::new(EncryptionKey::generate());
        let p = b"Hello, World!";
        assert_eq!(p, &c.decrypt(&c.encrypt(p).unwrap()).unwrap()[..]);
    }
    #[test] fn test_empty() {
        assert!(Cipher::new(EncryptionKey::generate()).encrypt(b"").unwrap().is_empty());
    }
    #[test] fn test_short_ct() {
        assert!(Cipher::new(EncryptionKey::generate()).decrypt(b"short").is_err());
    }
    #[test] fn test_large() {
        let c = Cipher::new(EncryptionKey::generate());
        let p = vec![42u8; 10000];
        assert_eq!(p, c.decrypt(&c.encrypt(&p).unwrap()).unwrap());
    }
    #[test] fn test_nonce() {
        let c = Cipher::new(EncryptionKey::generate());
        assert_ne!(c.encrypt(b"t").unwrap(), c.encrypt(b"t").unwrap());
    }
}
