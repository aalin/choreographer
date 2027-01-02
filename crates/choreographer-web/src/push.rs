//! Sends notifications to the devices that want them, through the push service of their browser.
//! See "The web page" in `docs/architecture.md`.

mod encrypt;

use crate::devices::{Memory, Remembered};
use crate::messages::{NotificationTest, Notifications, Subscription};
use choreographer_client::{Paths, images};
use choreographer_texts::web as texts;
use encrypt::Key;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use ureq::http::Uri;
use ureq::tls::TlsConfig;

/// The page chooses where we send, so these are the only places: the push services of Chrome and
/// Brave, Firefox, and Safari.
const SERVICES: &[&str] = &[
    "fcm.googleapis.com",
    "jmt17.google.com",
    "updates.push.services.mozilla.com",
    "web.push.apple.com",
];
/// Edge has a host for each region.
const SERVICE_ENDS: &[&str] = &[".notify.windows.com"];
const MAX_ADDRESS: usize = 2048;

/// For the whole exchange. The page waits longer, see `push.ts`.
const PATIENCE: Duration = Duration::from_secs(8);
const MAX_HEADERS: usize = 16 * 1024;

/// So that the user can lock the phone.
const TEST_DELAY: Duration = Duration::from_secs(10);
/// How long the push service keeps a test, and how long we know how it went.
const TEST_LIFETIME: Duration = Duration::from_secs(10 * 60);

/// Longer texts are cut off. With both, a message is always small enough for a push service.
const MAX_TITLE: usize = 100;
const MAX_TEXT: usize = 400;

/// What a device shows. The worker of the page reads it, and an installed one can be older or
/// newer than we are. So only add fields that it can do without.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notification {
    pub title: String,
    pub text: String,
    /// What a tap opens: an address on our page, such as `/#project=3`.
    pub target: String,
    /// Otherwise it is a test. A device that shows our page to the user leaves decisions out.
    pub is_decision: bool,
    /// How long the push service keeps it for a device that it cannot reach.
    #[serde(skip)]
    pub lifetime: Duration,
}

/// The file with our key and the subscriptions. It is not part of `web.json`, because older
/// programs could not read that any more.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    /// Made when it is needed for the first time.
    key: Option<Key>,
    subscriptions: Vec<Subscriber>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Subscriber {
    /// The hash of its secret, as in `web.json`.
    device: String,
    #[serde(flatten)]
    subscription: Subscription,
}

/// One request to a push service.
struct Letter {
    to: Uri,
    authorization: String,
    lifetime: Duration,
    body: Vec<u8>,
}

/// Returns the status of the answer, or nothing if there was none.
type Post = dyn Fn(Letter) -> Option<u16> + Send + Sync;

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    /// The device does not want any, or was removed.
    NotWanted,
    /// The push service does not know the subscription any more.
    Ended,
    Unreached,
    Refused(u16),
    /// Something is wrong on this computer.
    Own(String),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Own(error.to_string())
    }
}

pub struct Push {
    path: PathBuf,
    devices: Memory,
    /// Held while the file is changed, but never while something is sent.
    changing: Mutex<()>,
    /// The last test of each device.
    tests: Mutex<HashMap<String, (Instant, NotificationTest)>>,
    post: Box<Post>,
}

impl Push {
    pub fn new(paths: &Paths) -> Self {
        Self::with(paths, Box::new(post))
    }

    fn with(paths: &Paths, post: Box<Post>) -> Self {
        Self {
            path: paths.push(),
            devices: Memory::new(paths),
            changing: Mutex::default(),
            tests: Mutex::default(),
            post,
        }
    }

    /// Sends this to all devices that want it, and returns at once.
    pub fn notify(self: &Arc<Self>, notification: &Notification) -> io::Result<()> {
        for subscriber in self.read()?.subscriptions {
            let (push, notification) = (self.clone(), notification.clone());
            thread::spawn(move || push.send(&subscriber.device, &notification));
        }
        Ok(())
    }

    /// What the page has to know about its device.
    pub fn state(&self, device: &str) -> io::Result<Notifications> {
        let mut stored = self.read()?;
        let key = match stored.key.take() {
            Some(key) => key,
            None => self.make_key()?,
        };
        let subscriber = stored.subscriptions.into_iter();
        let mut subscriber = subscriber.filter(|subscriber| subscriber.device == device);
        let tests = self.tests.lock().unwrap();
        let test = tests.get(device);
        let test = test.filter(|(at, _)| at.elapsed() < TEST_LIFETIME);
        Ok(Notifications {
            key: key.public()?,
            endpoint: subscriber.next().map(|s| s.subscription.endpoint),
            test: test.map_or(NotificationTest::None {}, |(_, test)| test.clone()),
        })
    }

    pub fn turn_on(&self, device: &str, subscription: &Subscription) -> io::Result<()> {
        if service(&subscription.endpoint).is_none() || !encrypt::is_valid(subscription) {
            return Err(io::Error::other(
                texts::notification_settings::UNKNOWN_SERVICE,
            ));
        }
        self.change(|stored| {
            // The same browser can be a new device now.
            stored.subscriptions.retain(|other| {
                other.device != device && other.subscription.endpoint != subscription.endpoint
            });
            stored.subscriptions.push(Subscriber {
                device: device.to_owned(),
                subscription: subscription.clone(),
            });
        })?;
        self.tests.lock().unwrap().remove(device);
        Ok(())
    }

    pub fn turn_off(&self, device: &str) -> io::Result<()> {
        self.tests.lock().unwrap().remove(device);
        self.change(|stored| stored.subscriptions.retain(|other| other.device != device))
    }

    /// Sends a test and waits until the push service has answered.
    pub fn test(&self, device: &str) {
        let result = self.send(
            device,
            &Notification {
                title: texts::notification_settings::TEST_TITLE.into(),
                text: texts::notification_settings::TEST_TEXT.into(),
                target: "/".into(),
                is_decision: false,
                lifetime: TEST_LIFETIME,
            },
        );
        let test = match result {
            Ok(()) => NotificationTest::Accepted {},
            Err(Failure::Ended) => NotificationTest::Ended {},
            // It was turned off while the test waited.
            Err(Failure::NotWanted) => NotificationTest::None {},
            Err(failure) => NotificationTest::Failed {
                message: failure.words(),
            },
        };
        self.set_test(device, test);
    }

    /// Sends a test after a while. Only one waits for each device.
    pub fn test_later(self: &Arc<Self>, device: &str) {
        let waiting = NotificationTest::Waiting {};
        let before = self.set_test(device, waiting.clone());
        if before.is_some_and(|(_, before)| before == waiting) {
            return;
        }
        let (push, device) = (self.clone(), device.to_owned());
        thread::spawn(move || {
            thread::sleep(TEST_DELAY);
            push.test(&device);
        });
    }

    fn set_test(
        &self,
        device: &str,
        test: NotificationTest,
    ) -> Option<(Instant, NotificationTest)> {
        let mut tests = self.tests.lock().unwrap();
        tests.insert(device.to_owned(), (Instant::now(), test))
    }

    fn send(&self, device: &str, notification: &Notification) -> Result<(), Failure> {
        // Now, because another or an older program may have removed the device.
        if !self.devices.read()?.has(device) {
            return Err(Failure::NotWanted);
        }
        let stored = self.read()?;
        let mut subscribers = stored.subscriptions.into_iter();
        let subscriber = subscribers.find(|subscriber| subscriber.device == device);
        let (Some(Subscriber { subscription, .. }), Some(key)) = (subscriber, stored.key) else {
            return Err(Failure::NotWanted);
        };
        // Somebody could have changed the file.
        let to = service(&subscription.endpoint).ok_or(Failure::NotWanted)?;
        let mut content = notification.clone();
        content.title = shorten(&content.title, MAX_TITLE);
        content.text = shorten(&content.text, MAX_TEXT);
        let content = serde_json::to_vec(&content).map_err(io::Error::from)?;
        let letter = Letter {
            authorization: key.authorization(to.host().unwrap_or_default())?,
            to,
            lifetime: notification.lifetime,
            body: encrypt::encrypt(&content, &subscription)?,
        };
        match (self.post)(letter) {
            Some(200..=299) => Ok(()),
            Some(404 | 410) => {
                let endpoint = &subscription.endpoint;
                // The page may have sent another one meanwhile.
                self.change(|stored| {
                    let all = &mut stored.subscriptions;
                    all.retain(|other| other.subscription.endpoint != *endpoint);
                })?;
                Err(Failure::Ended)
            }
            Some(status) => Err(Failure::Refused(status)),
            None => Err(Failure::Unreached),
        }
    }

    fn make_key(&self) -> io::Result<Key> {
        let new = Key::new()?;
        let mut kept = None;
        // Another request may have made one meanwhile.
        self.change(|stored| kept = Some(stored.key.get_or_insert(new).clone()))?;
        Ok(kept.expect("the change was made"))
    }

    fn read(&self) -> io::Result<Stored> {
        let text = match std::fs::read(&self.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Stored::default()),
            other => other?,
        };
        serde_json::from_slice(&text).map_err(|error| {
            io::Error::other(format!("{} is not valid: {error}", self.path.display()))
        })
    }

    /// Changes the file, and removes what belongs to devices that were removed.
    fn change(&self, change: impl FnOnce(&mut Stored)) -> io::Result<()> {
        let _changing = self.changing.lock().unwrap();
        let mut stored = self.read()?;
        change(&mut stored);
        let devices: Remembered = self.devices.read()?;
        let all = &mut stored.subscriptions;
        all.retain(|subscriber| devices.has(&subscriber.device));
        images::write(&self.path, &serde_json::to_vec_pretty(&stored)?)
    }
}

impl Failure {
    fn words(&self) -> String {
        match self {
            Self::NotWanted => texts::notification_settings::NOT_WANTED.into(),
            Self::Ended => texts::notification_settings::ENDED.into(),
            Self::Unreached => texts::notification_settings::UNREACHED.into(),
            Self::Refused(status) => format!("The push service refused the message ({status})."),
            Self::Own(message) => format!("The test could not be sent: {message}"),
        }
    }
}

/// Removes the subscriptions of devices that were removed.
pub fn forget_removed(paths: &Paths) -> io::Result<()> {
    let push = Push::new(paths);
    if !push.path.exists() {
        return Ok(());
    }
    push.change(|_| {})
}

/// The address of a subscription, if it is one of a push service that we know.
fn service(endpoint: &str) -> Option<Uri> {
    let address: Uri = endpoint.parse().ok()?;
    let host = address.host()?.to_ascii_lowercase();
    let is_known = SERVICES.contains(&host.as_str())
        || SERVICE_ENDS.iter().any(|end| {
            let region = host.strip_suffix(end);
            region.is_some_and(|region| !region.is_empty())
        });
    // Without a user or a port, there is nothing but the host.
    let is_plain = address.authority()?.as_str().eq_ignore_ascii_case(&host);
    let is_https = address.scheme_str() == Some("https");
    (is_known && is_plain && is_https && endpoint.len() <= MAX_ADDRESS).then_some(address)
}

fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let start: String = text.chars().take(most - 1).collect();
    format!("{}…", start.trim_end())
}

fn post(letter: Letter) -> Option<u16> {
    // It has no protection against future quantum computers, unlike `aws-lc-rs`. The content is
    // encrypted once more, and the standard for that has none either.
    #[allow(deprecated)]
    let crypto = Arc::new(rustls::crypto::ring::default_provider());
    let tls = TlsConfig::builder().unversioned_rustls_crypto_provider(crypto);
    let agent = ureq::Agent::config_builder()
        .tls_config(tls.build())
        .https_only(true)
        .max_redirects(0)
        // A redirect is an answer like any other, which we refuse.
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .timeout_global(Some(PATIENCE))
        .max_response_header_size(MAX_HEADERS)
        .build()
        .new_agent();
    let answer = agent
        .post(letter.to)
        .header("Authorization", letter.authorization)
        .header("Content-Encoding", "aes128gcm")
        .header("Content-Type", "application/octet-stream")
        .header("TTL", letter.lifetime.as_secs().to_string())
        // Android may wake a phone only for these.
        .header("Urgency", "high")
        .send(&letter.body[..]);
    // Nobody reads the rest of the answer.
    answer.ok().map(|answer| answer.status().as_u16())
}

#[cfg(test)]
mod tests;
