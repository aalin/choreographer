//! Which devices may use the page, and the code with which the user adds one.

use choreographer_client::{Paths, images};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CODE_LIFETIME: Duration = Duration::from_secs(10 * 60);
const MAX_ATTEMPTS: u32 = 5;
const CODE_LENGTH: usize = 8;
/// 32 characters, so that every byte gives each of them equally often. Without 0, 1, I and O,
/// which look alike.
const CODE_CHARACTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// What `choreographer web` remembers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Remembered {
    pub tailscale_user: Option<String>,
    pub tailscale_host: Option<String>,
    /// Hashes, so that nobody can use the secrets who can only read this file.
    devices: Vec<String>,
}

impl Remembered {
    pub fn count(&self) -> usize {
        self.devices.len()
    }

    pub fn allows(&self, secret: &str) -> bool {
        self.has(&hash(secret))
    }

    /// Whether there is a device with this [`hash`].
    pub fn has(&self, device: &str) -> bool {
        self.devices.iter().any(|known| known == device)
    }

    pub fn forget_devices(&mut self) {
        self.devices.clear();
    }
}

/// The file with [`Remembered`]. It is read again each time, so that a device that another
/// `choreographer web` has removed is refused at once.
#[derive(Debug, Clone)]
pub struct Memory(PathBuf);

impl Memory {
    pub fn new(paths: &Paths) -> Self {
        Self(paths.web())
    }

    pub fn read(&self) -> io::Result<Remembered> {
        let text = match std::fs::read(&self.0) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Remembered::default()),
            other => other?,
        };
        serde_json::from_slice(&text).map_err(|error| {
            io::Error::other(format!("{} is not valid: {error}", self.0.display()))
        })
    }

    pub fn write(&self, remembered: &Remembered) -> io::Result<()> {
        images::write(&self.0, &serde_json::to_vec_pretty(remembered)?)
    }

    /// Lets one more device in and returns its secret, which is stored nowhere else.
    pub fn add_device(&self) -> io::Result<String> {
        let mut remembered = self.read()?;
        let secret = hex(&random::<32>()?);
        remembered.devices.push(hash(&secret));
        self.write(&remembered)?;
        Ok(secret)
    }
}

/// The code that is valid now, if there is one.
#[derive(Debug, Default)]
pub struct Pairing(Option<Code>);

#[derive(Debug)]
struct Code {
    text: String,
    expires: Instant,
    attempts: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Attempt {
    Right,
    Wrong,
    /// This was the last attempt, so the code is not valid any more.
    TooMany,
}

impl Pairing {
    /// Makes a new code, which replaces the one before.
    pub fn start(&mut self, now: Instant) -> io::Result<String> {
        let characters = random::<CODE_LENGTH>()?;
        let text: String = characters
            .iter()
            .map(|byte| char::from(CODE_CHARACTERS[usize::from(byte % 32)]))
            .collect();
        let shown = format!("{}-{}", &text[..4], &text[4..]);
        self.0 = Some(Code {
            text,
            expires: now + CODE_LIFETIME,
            attempts: 0,
        });
        Ok(shown)
    }

    /// Checks a code, which is used up if it is right.
    pub fn attempt(&mut self, given: &str, now: Instant) -> Attempt {
        let Some(code) = self.0.as_mut().filter(|code| now < code.expires) else {
            self.0 = None;
            return Attempt::Wrong;
        };
        let given = given.chars().filter(char::is_ascii_alphanumeric);
        let given: String = given.map(|c| c.to_ascii_uppercase()).collect();
        if given == code.text {
            self.0 = None;
            return Attempt::Right;
        }
        code.attempts += 1;
        if code.attempts < MAX_ATTEMPTS {
            return Attempt::Wrong;
        }
        self.0 = None;
        Attempt::TooMany
    }
}

pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes)
}

/// The name of a device in our files.
pub fn hash(secret: &str) -> String {
    hex(&Sha256::digest(secret))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_works_once_and_not_for_long() {
        let (mut pairing, now) = (Pairing::default(), Instant::now());
        assert_eq!(pairing.attempt("", now), Attempt::Wrong);

        let code = pairing.start(now).unwrap();
        assert_eq!(pairing.attempt(&code.to_lowercase(), now), Attempt::Right);
        assert_eq!(pairing.attempt(&code, now), Attempt::Wrong);

        let code = pairing.start(now).unwrap();
        let later = now + CODE_LIFETIME;
        assert_eq!(pairing.attempt(&code, later), Attempt::Wrong);
    }

    #[test]
    fn wrong_attempts_use_up_a_code() {
        let (mut pairing, now) = (Pairing::default(), Instant::now());
        let code = pairing.start(now).unwrap();
        for _ in 1..MAX_ATTEMPTS {
            assert_eq!(pairing.attempt("0", now), Attempt::Wrong);
        }
        assert_eq!(pairing.attempt("0", now), Attempt::TooMany);
        assert_eq!(pairing.attempt(&code, now), Attempt::Wrong);
    }

    #[test]
    fn only_the_hash_of_a_secret_is_stored() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(home.path().to_owned()).unwrap();
        let memory = Memory::new(&paths);
        let secret = memory.add_device().unwrap();
        assert!(memory.read().unwrap().allows(&secret));
        let text = std::fs::read_to_string(paths.web()).unwrap();
        assert!(!text.contains(&secret));
        let stored = memory.read().unwrap().devices[0].clone();
        assert!(!memory.read().unwrap().allows(&stored));
    }
}
