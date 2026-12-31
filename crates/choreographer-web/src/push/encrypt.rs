//! What the standards for Web Push say about encryption (RFC 8291 and 8188) and about how we name
//! ourselves (RFC 8292). `ring` does the cryptography.

use crate::devices::random;
use crate::messages::Subscription;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD as BASE64;
use ring::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::agreement::{ECDH_P256, EphemeralPrivateKey, UnparsedPublicKey, agree_ephemeral};
use ring::hkdf::{HKDF_SHA256, KeyType, Salt};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

/// A push service may write to this if we cause trouble. The standard wants an address, but ours
/// must not say who the user is. This domain belongs to nobody.
const CONTACT: &str = "mailto:choreographer@example.com";
/// At most a day is allowed.
const TOKEN_LIFETIME: u64 = 12 * 60 * 60;

const SALT: usize = 16;
const SECRET: usize = 16;
/// A point on the curve, not compressed.
const POINT: usize = 65;
/// The most that push services have to accept. All of it is one record.
const RECORD: usize = 4096;
const TAG: usize = 16;

/// Our private key, by which push services recognise us.
#[derive(Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Key(String);

impl Key {
    pub fn new() -> io::Result<Self> {
        let algorithm = &ECDSA_P256_SHA256_FIXED_SIGNING;
        let key = EcdsaKeyPair::generate_pkcs8(algorithm, &SystemRandom::new());
        Ok(Self(BASE64.encode(key.map_err(failed)?)))
    }

    fn pair(&self) -> io::Result<EcdsaKeyPair> {
        let bytes = BASE64.decode(&self.0).map_err(failed)?;
        let algorithm = &ECDSA_P256_SHA256_FIXED_SIGNING;
        EcdsaKeyPair::from_pkcs8(algorithm, &bytes, &SystemRandom::new()).map_err(failed)
    }

    /// The part that the browser gets.
    pub fn public(&self) -> io::Result<String> {
        Ok(BASE64.encode(self.pair()?.public_key()))
    }

    /// The header that proves to the push service at `host` that a message is from us.
    pub fn authorization(&self, host: &str) -> io::Result<String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let expires = now.map_err(failed)?.as_secs() + TOKEN_LIFETIME;
        let header = json!({ "typ": "JWT", "alg": "ES256" });
        let origin = format!("https://{host}");
        let claims = json!({ "aud": origin, "exp": expires, "sub": CONTACT });
        let encode = |part: serde_json::Value| BASE64.encode(part.to_string());
        let token = format!("{}.{}", encode(header), encode(claims));
        let signature = self.pair()?.sign(&SystemRandom::new(), token.as_bytes());
        let signature = BASE64.encode(signature.map_err(failed)?);
        let public = self.public()?;
        Ok(format!("vapid t={token}.{signature}, k={public}"))
    }
}

/// The key of a browser and the secret that it shares with us.
fn keys(subscription: &Subscription) -> Option<(Vec<u8>, Vec<u8>)> {
    let public = BASE64.decode(&subscription.public_key).ok()?;
    let secret = BASE64.decode(&subscription.secret).ok()?;
    let is_valid = public.len() == POINT && public[0] == 4 && secret.len() == SECRET;
    is_valid.then_some((public, secret))
}

pub fn is_valid(subscription: &Subscription) -> bool {
    keys(subscription).is_some()
}

/// Encrypts a message, so that only this browser can read it.
pub fn encrypt(content: &[u8], subscription: &Subscription) -> io::Result<Vec<u8>> {
    let (receiver, secret) = keys(subscription).ok_or_else(|| failed("the key is not valid"))?;
    let salt = random::<SALT>()?;
    let own = EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new()).map_err(failed)?;
    let sender = own.compute_public_key().map_err(failed)?;
    let other = UnparsedPublicKey::new(&ECDH_P256, &receiver);
    agree_ephemeral(own, &other, |shared| {
        let (key, nonce) = derive(shared, &secret, &receiver, sender.as_ref(), &salt)?;
        seal(content, key, nonce, sender.as_ref(), &salt)
    })
    .map_err(failed)?
}

struct Length(usize);

impl KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

/// The key and the nonce for one message, from what both sides know.
fn derive(
    shared: &[u8],
    secret: &[u8],
    receiver: &[u8],
    sender: &[u8],
    salt: &[u8; SALT],
) -> io::Result<(LessSafeKey, Nonce)> {
    let fill = |salt: &[u8], from: &[u8], info: &[&[u8]], out: &mut [u8]| {
        let key = Salt::new(HKDF_SHA256, salt).extract(from);
        let filled = key.expand(info, Length(out.len()));
        filled.and_then(|key| key.fill(out)).map_err(failed)
    };
    let (mut both, mut key, mut nonce) = ([0; 32], [0; 16], [0; 12]);
    let info: &[&[u8]] = &[b"WebPush: info\0", receiver, sender];
    fill(secret, shared, info, &mut both)?;
    fill(salt, &both, &[b"Content-Encoding: aes128gcm\0"], &mut key)?;
    fill(salt, &both, &[b"Content-Encoding: nonce\0"], &mut nonce)?;
    let key = UnboundKey::new(&AES_128_GCM, &key).map_err(failed)?;
    let nonce = Nonce::assume_unique_for_key(nonce);
    Ok((LessSafeKey::new(key), nonce))
}

/// The header with what the browser needs to find the same key, then the only record.
fn seal(
    content: &[u8],
    key: LessSafeKey,
    nonce: Nonce,
    sender: &[u8],
    salt: &[u8; SALT],
) -> io::Result<Vec<u8>> {
    let mut body = salt.to_vec();
    body.extend((RECORD as u32).to_be_bytes());
    body.push(sender.len() as u8);
    body.extend(sender);
    // This byte says that no other record follows.
    let mut record = [content, &[2]].concat();
    if body.len() + record.len() + TAG > RECORD {
        return Err(failed("the message is too long"));
    }
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut record)
        .map_err(failed)?;
    body.extend(record);
    Ok(body)
}

fn failed(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("encryption failed: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTENT: &[u8] = b"When I grow up, I want to be a watermelon";

    fn decode<const N: usize>(text: &str) -> [u8; N] {
        BASE64.decode(text).unwrap().try_into().unwrap()
    }

    /// The example of RFC 8291. `ring` takes no private keys, so it begins with what follows from
    /// them.
    #[test]
    fn a_message_is_encrypted_as_in_the_standard() {
        let shared: [u8; 32] = decode("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs");
        let secret: [u8; SECRET] = decode("BTBZMqHH6r4Tts7J_aSIgg");
        let salt = decode("DGv6ra1nlYgDCS1FRnbzlw");
        let receiver: [u8; POINT] = decode(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        );
        let sender: [u8; POINT] = decode(
            "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8",
        );
        let (key, nonce) = derive(&shared, &secret, &receiver, &sender, &salt).unwrap();
        let body = seal(CONTENT, key, nonce, &sender, &salt).unwrap();
        assert_eq!(
            BASE64.encode(body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27ml\
             mlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPT\
             pK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn the_browser_can_read_a_message() {
        let own = EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new()).unwrap();
        let receiver = own.compute_public_key().unwrap();
        let secret = [7; SECRET];
        let subscription = Subscription {
            endpoint: String::new(),
            public_key: BASE64.encode(&receiver),
            secret: BASE64.encode(secret),
        };
        let mut body = encrypt(CONTENT, &subscription).unwrap();

        let (header, record) = body.split_at_mut(SALT + 4 + 1 + POINT);
        let salt = header[..SALT].try_into().unwrap();
        let sender = &header[SALT + 5..];
        let other = UnparsedPublicKey::new(&ECDH_P256, sender);
        let keys = agree_ephemeral(own, &other, |shared| {
            derive(shared, &secret, receiver.as_ref(), sender, &salt).unwrap()
        });
        let (key, nonce) = keys.unwrap();
        let read = key.open_in_place(nonce, Aad::empty(), record).unwrap();
        assert_eq!(read, [CONTENT, &[2]].concat());
    }
}
