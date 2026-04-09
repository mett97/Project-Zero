use aes_gcm::{
    aead::{rand_core::RngCore, Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};

pub trait AccessTokenCipher: Send + Sync {
    fn encrypt(&self, plaintext: &str) -> Result<String>;
    fn decrypt(&self, ciphertext: &str) -> Result<String>;
}

pub struct AesGcmAccessTokenCipher {
    cipher: Aes256Gcm,
}

impl AesGcmAccessTokenCipher {
    pub fn from_base64_key(encoded_key: &str) -> Result<Self> {
        let decoded = STANDARD.decode(encoded_key)?;
        if decoded.len() != 32 {
            return Err(anyhow!(
                "SHOPIFY_ACCESS_TOKEN_ENCRYPTION_KEY_BASE64 must decode to 32 bytes"
            ));
        }

        Ok(Self {
            cipher: Aes256Gcm::new_from_slice(&decoded)?,
        })
    }
}

impl AccessTokenCipher for AesGcmAccessTokenCipher {
    fn encrypt(&self, plaintext: &str) -> Result<String> {
        let mut nonce_bytes = [0_u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let encrypted = self
            .cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|_| anyhow!("failed to encrypt Shopify access token"))?;

        let mut payload = nonce_bytes.to_vec();
        payload.extend_from_slice(&encrypted);
        Ok(STANDARD.encode(payload))
    }

    fn decrypt(&self, ciphertext: &str) -> Result<String> {
        let decoded = STANDARD.decode(ciphertext)?;
        if decoded.len() <= 12 {
            return Err(anyhow!("invalid encrypted token payload"));
        }

        let (nonce_bytes, cipher_bytes) = decoded.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);
        let decrypted = self
            .cipher
            .decrypt(nonce, cipher_bytes)
            .map_err(|_| anyhow!("failed to decrypt Shopify access token"))?;
        Ok(String::from_utf8(decrypted)?)
    }
}

#[cfg(test)]
mod tests {
    use super::{AccessTokenCipher, AesGcmAccessTokenCipher};

    #[test]
    fn round_trips_access_token() {
        let cipher = AesGcmAccessTokenCipher::from_base64_key(
            "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
        )
        .expect("cipher");

        let encrypted = cipher.encrypt("shpat_test_token").expect("encrypted");
        let decrypted = cipher.decrypt(&encrypted).expect("decrypted");

        assert_eq!(decrypted, "shpat_test_token");
    }
}
