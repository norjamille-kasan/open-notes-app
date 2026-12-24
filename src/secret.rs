//! Client-side encryption for secret notes.
//!
//! A secret note is stored in the repository as a small plain-text envelope. The passphrase is
//! never persisted: it derives a 256-bit AES-GCM key with Argon2id, and the key lives only in
//! memory while the vault is unlocked. Every seal uses a fresh random nonce and reuses the
//! vault's salt so all secret notes open with the same passphrase.

use std::fmt;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use zeroize::{Zeroize, Zeroizing};

pub const ENVELOPE_VERSION: &str = "open-notes-secret-v1";
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const KEY_LEN: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecretError {
    /// The envelope text is not a valid secret-note file.
    Malformed(String),
    /// Argon2id could not derive a key (bad parameters or password too long).
    Kdf(String),
    /// Randomness or encryption failed.
    Encrypt(String),
    /// AEAD authentication failed, usually because the passphrase is wrong or the ciphertext
    /// was modified.
    Decrypt,
    /// The operating system random source failed.
    Random(String),
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(msg) => write!(f, "Malformed secret note: {msg}"),
            Self::Kdf(msg) => write!(f, "Could not derive key: {msg}"),
            Self::Encrypt(msg) => write!(f, "Could not encrypt note: {msg}"),
            Self::Decrypt => f.write_str("Incorrect passphrase or corrupted ciphertext"),
            Self::Random(msg) => write!(f, "Could not generate randomness: {msg}"),
        }
    }
}

impl std::error::Error for SecretError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KdfParams {
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            m_cost: 19 * 1024,
            t_cost: 2,
            p_cost: 1,
        }
    }
}

impl KdfParams {
    fn argon2_params(self) -> Result<Params, SecretError> {
        if self.m_cost > 1_048_576 || self.t_cost > 16 || self.p_cost > 16 {
            return Err(SecretError::Malformed(
                "KDF parameters are outside the supported range".into(),
            ));
        }
        Params::new(self.m_cost, self.t_cost, self.p_cost, Some(KEY_LEN))
            .map_err(|e| SecretError::Malformed(e.to_string()))
    }
}

/// A derived vault key plus the salt and KDF parameters needed to seal more notes with it.
pub struct SecretKey {
    key: Zeroizing<[u8; KEY_LEN]>,
    salt: [u8; SALT_LEN],
    params: KdfParams,
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretKey")
            .field("params", &self.params)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    pub params: KdfParams,
    pub salt: [u8; SALT_LEN],
    pub nonce: [u8; NONCE_LEN],
    pub ciphertext: Vec<u8>,
}

fn random_bytes<const N: usize>() -> Result<[u8; N], SecretError> {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).map_err(|e| SecretError::Random(e.to_string()))?;
    Ok(out)
}

/// Derive a vault key from a passphrase, salt, and KDF parameters.
pub fn derive_key(
    passphrase: &str,
    salt: &[u8; SALT_LEN],
    params: KdfParams,
) -> Result<SecretKey, SecretError> {
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params.argon2_params()?);
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(passphrase.as_bytes(), salt, &mut key[..])
        .map_err(|e| SecretError::Kdf(e.to_string()))?;
    Ok(SecretKey {
        key,
        salt: *salt,
        params,
    })
}

/// Create a fresh random salt and derive a vault key from the passphrase.
pub fn create_key(passphrase: &str) -> Result<SecretKey, SecretError> {
    let salt = random_bytes::<SALT_LEN>()?;
    derive_key(passphrase, &salt, KdfParams::default())
}

/// Seal a title and Markdown body into a text envelope with a fresh nonce.
pub fn seal(key: &SecretKey, title: &str, body: &str) -> Result<String, SecretError> {
    let cipher =
        Aes256Gcm::new_from_slice(&key.key[..]).map_err(|e| SecretError::Encrypt(e.to_string()))?;
    let nonce_bytes = random_bytes::<NONCE_LEN>()?;
    let nonce = Nonce::from(nonce_bytes);
    let flat_title: String = title
        .replace("\r\n", " ")
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    let mut plaintext = Vec::with_capacity(flat_title.len() + 1 + body.len());
    plaintext.extend_from_slice(flat_title.as_bytes());
    plaintext.push(b'\n');
    plaintext.extend_from_slice(body.as_bytes());
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_slice())
        .map_err(|e| SecretError::Encrypt(e.to_string()))?;
    plaintext.zeroize();

    Ok(format!(
        "{ENVELOPE_VERSION}\nkdf=argon2id\nm={},t={},p={}\nsalt={}\nnonce={}\nciphertext={}\n",
        key.params.m_cost,
        key.params.t_cost,
        key.params.p_cost,
        B64.encode(key.salt),
        B64.encode(nonce_bytes),
        B64.encode(ciphertext),
    ))
}

/// Parse the text envelope stored in a `.secret` file.
pub fn parse_envelope(src: &str) -> Result<Envelope, SecretError> {
    let normalized = src.replace("\r\n", "\n");
    let trimmed = normalized.trim_end();
    if trimmed.is_empty() {
        return Err(SecretError::Malformed("empty file".into()));
    }
    let lines: Vec<&str> = trimmed.split('\n').collect();
    if lines.len() != 6 {
        return Err(SecretError::Malformed(
            "unexpected number of envelope lines".into(),
        ));
    }
    if lines[0] != ENVELOPE_VERSION {
        return Err(SecretError::Malformed(
            "unsupported envelope version".into(),
        ));
    }
    if lines[1] != "kdf=argon2id" {
        return Err(SecretError::Malformed("unsupported key derivation".into()));
    }
    let params = parse_params_line(lines[2])?;
    params.argon2_params()?;

    let mut salt_b64: Option<&str> = None;
    let mut nonce_b64: Option<&str> = None;
    let mut ciphertext_b64: Option<&str> = None;
    for line in &lines[3..] {
        let Some((key, value)) = line.split_once('=') else {
            return Err(SecretError::Malformed("malformed envelope field".into()));
        };
        let slot = match key {
            "salt" => &mut salt_b64,
            "nonce" => &mut nonce_b64,
            "ciphertext" => &mut ciphertext_b64,
            _ => {
                return Err(SecretError::Malformed(format!(
                    "unknown envelope field {key}"
                )));
            }
        };
        if slot.replace(value).is_some() {
            return Err(SecretError::Malformed(format!(
                "duplicate envelope field {key}"
            )));
        }
    }
    let (Some(salt_b64), Some(nonce_b64), Some(ciphertext_b64)) =
        (salt_b64, nonce_b64, ciphertext_b64)
    else {
        return Err(SecretError::Malformed("missing envelope field".into()));
    };

    let salt_vec = decode_b64(salt_b64, "salt")?;
    let nonce_vec = decode_b64(nonce_b64, "nonce")?;
    let ciphertext = decode_b64(ciphertext_b64, "ciphertext")?;
    let salt: [u8; SALT_LEN] = salt_vec
        .try_into()
        .map_err(|_| SecretError::Malformed("salt has the wrong length".into()))?;
    let nonce: [u8; NONCE_LEN] = nonce_vec
        .try_into()
        .map_err(|_| SecretError::Malformed("nonce has the wrong length".into()))?;
    if ciphertext.is_empty() {
        return Err(SecretError::Malformed("empty ciphertext".into()));
    }
    Ok(Envelope {
        params,
        salt,
        nonce,
        ciphertext,
    })
}

fn decode_b64(value: &str, field: &str) -> Result<Vec<u8>, SecretError> {
    B64.decode(value)
        .map_err(|e| SecretError::Malformed(format!("invalid base64 in {field}: {e}")))
}

fn parse_params_line(line: &str) -> Result<KdfParams, SecretError> {
    let mut m = None;
    let mut t = None;
    let mut p = None;
    for part in line.split(',') {
        let Some((key, value)) = part.split_once('=') else {
            return Err(SecretError::Malformed("malformed KDF parameters".into()));
        };
        let parsed = value
            .parse::<u32>()
            .map_err(|_| SecretError::Malformed("invalid KDF parameter".into()))?;
        match key {
            "m" if m.is_none() => m = Some(parsed),
            "t" if t.is_none() => t = Some(parsed),
            "p" if p.is_none() => p = Some(parsed),
            _ => return Err(SecretError::Malformed("unexpected KDF parameter".into())),
        }
    }
    match (m, t, p) {
        (Some(m_cost), Some(t_cost), Some(p_cost)) => Ok(KdfParams {
            m_cost,
            t_cost,
            p_cost,
        }),
        _ => Err(SecretError::Malformed("missing KDF parameter".into())),
    }
}

/// Decrypt an already parsed envelope with a derived key.
pub fn open_envelope(
    key: &SecretKey,
    envelope: &Envelope,
) -> Result<(String, String), SecretError> {
    let cipher = Aes256Gcm::new_from_slice(&key.key[..]).map_err(|_| SecretError::Decrypt)?;
    let nonce = Nonce::from(envelope.nonce);
    let mut plaintext = cipher
        .decrypt(&nonce, envelope.ciphertext.as_slice())
        .map_err(|_| SecretError::Decrypt)?;
    let split = plaintext.iter().position(|&b| b == b'\n');
    let (title_bytes, body_bytes) = match split {
        Some(pos) => (&plaintext[..pos], &plaintext[pos + 1..]),
        None => (&plaintext[..], &[][..]),
    };
    let title = String::from_utf8_lossy(title_bytes).into_owned();
    let body = String::from_utf8_lossy(body_bytes).into_owned();
    plaintext.zeroize();
    Ok((title, body))
}

/// Parse and decrypt an envelope, returning the stored title and Markdown body.
pub fn open(key: &SecretKey, envelope: &str) -> Result<(String, String), SecretError> {
    let parsed = parse_envelope(envelope)?;
    open_envelope(key, &parsed)
}

impl SecretKey {
    pub fn seal(&self, title: &str, body: &str) -> Result<String, SecretError> {
        seal(self, title, body)
    }
}

/// Create an opaque `<16 hex>.secret` filename using OS randomness.
pub fn opaque_secret_name() -> Result<String, SecretError> {
    let bytes = random_bytes::<8>()?;
    let mut name = String::with_capacity(23);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(name, "{b:02x}");
    }
    name.push_str(".secret");
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_unicode_and_multiline_body() {
        let key = create_key("correct horse battery staple").unwrap();
        let title = "Café keys 🚀";
        let body = "Line one with ünicode\n\n- **bold** secret\n- second line\n";
        let envelope = seal(&key, title, body).unwrap();
        assert!(envelope.starts_with("open-notes-secret-v1\nkdf=argon2id\n"));
        let (got_title, got_body) = open(&key, &envelope).unwrap();
        assert_eq!(got_title, title);
        assert_eq!(got_body, body);

        // Newlines in the title become spaces.
        let envelope = seal(&key, "Two\nlines\r\nhere", "body").unwrap();
        let (got_title, got_body) = open(&key, &envelope).unwrap();
        assert!(!got_title.contains('\n') && !got_title.contains('\r'));
        assert_eq!(got_body, "body");
    }

    #[test]
    fn wrong_passphrase_fails_and_is_distinguished_from_malformed() {
        let key = create_key("right passphrase").unwrap();
        let envelope = seal(&key, "Title", "Body").unwrap();
        let parsed = parse_envelope(&envelope).unwrap();
        let wrong = derive_key("wrong passphrase", &parsed.salt, parsed.params).unwrap();
        assert_eq!(open_envelope(&wrong, &parsed), Err(SecretError::Decrypt));
        assert!(matches!(open(&wrong, &envelope), Err(SecretError::Decrypt)));
        assert!(matches!(
            parse_envelope("not an envelope"),
            Err(SecretError::Malformed(_))
        ));
        assert!(matches!(parse_envelope(""), Err(SecretError::Malformed(_))));
    }

    #[test]
    fn tampered_ciphertext_or_nonce_fails_to_open() {
        let key = create_key("passphrase").unwrap();
        let envelope = seal(&key, "Title", "Body").unwrap();
        let mut parsed = parse_envelope(&envelope).unwrap();
        let last = parsed.ciphertext.len() - 1;
        parsed.ciphertext[last] ^= 0x01;
        assert_eq!(open_envelope(&key, &parsed), Err(SecretError::Decrypt));

        let mut parsed = parse_envelope(&envelope).unwrap();
        parsed.nonce[0] ^= 0x01;
        assert_eq!(open_envelope(&key, &parsed), Err(SecretError::Decrypt));
    }

    #[test]
    fn fresh_nonce_makes_two_seals_differ_and_reuses_salt() {
        let key = create_key("passphrase").unwrap();
        let a = seal(&key, "Same", "Content").unwrap();
        let b = seal(&key, "Same", "Content").unwrap();
        assert_ne!(a, b);
        let pa = parse_envelope(&a).unwrap();
        let pb = parse_envelope(&b).unwrap();
        assert_ne!(pa.nonce, pb.nonce);
        assert_eq!(pa.salt, pb.salt);
        assert_eq!(pa.params, pb.params);
        assert_eq!(open(&key, &a).unwrap(), open(&key, &b).unwrap());
    }

    #[test]
    fn rejects_malformed_envelopes() {
        let key = create_key("passphrase").unwrap();
        let envelope = seal(&key, "Title", "Body").unwrap();
        let bad_header = envelope.replace(ENVELOPE_VERSION, "open-notes-secret-v2");
        assert!(matches!(
            parse_envelope(&bad_header),
            Err(SecretError::Malformed(_))
        ));
        let bad_kdf = envelope.replace("kdf=argon2id", "kdf=pbkdf2");
        assert!(matches!(
            parse_envelope(&bad_kdf),
            Err(SecretError::Malformed(_))
        ));
        let bad_b64 = envelope.replace("salt=", "salt=!!!");
        assert!(matches!(
            parse_envelope(&bad_b64),
            Err(SecretError::Malformed(_))
        ));
        let missing = envelope
            .lines()
            .filter(|l| !l.starts_with("nonce="))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(matches!(
            parse_envelope(&missing),
            Err(SecretError::Malformed(_))
        ));
        let short_salt = envelope
            .lines()
            .map(|l| {
                if l.starts_with("salt=") {
                    "salt=AAAA"
                } else {
                    l
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(matches!(
            parse_envelope(&short_salt),
            Err(SecretError::Malformed(_))
        ));
        let bad_params = envelope.replace("m=19456,t=2,p=1", "m=1,t=2,p=1");
        assert!(matches!(
            parse_envelope(&bad_params),
            Err(SecretError::Malformed(_))
        ));
        assert!(opaque_secret_name().unwrap().ends_with(".secret"));
        assert_eq!(opaque_secret_name().unwrap().len(), 16 + 7);
    }
}
