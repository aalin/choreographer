use super::*;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD as BASE64;
use ring::agreement::{ECDH_P256, EphemeralPrivateKey};
use ring::rand::SystemRandom;
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use tempfile::TempDir;

const ENDPOINT: &str = "https://fcm.googleapis.com/fcm/send/abc:def";

/// A push service that always gives the same answer, and one device that wants notifications.
struct Played {
    push: Push,
    device: String,
    answer: Arc<AtomicU16>,
    sent: Arc<AtomicUsize>,
    paths: Paths,
    _home: TempDir,
}

fn play() -> Played {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::in_directory(home.path().to_owned()).unwrap();
    let secret = Memory::new(&paths).add_device().unwrap();
    let device = crate::devices::hash(&secret);
    let (answer, sent) = (Arc::new(AtomicU16::new(201)), Arc::default());
    let (answers, counter): (_, Arc<AtomicUsize>) = (answer.clone(), Arc::clone(&sent));
    let post = move |_: Letter| {
        counter.fetch_add(1, Ordering::SeqCst);
        Some(answers.load(Ordering::SeqCst))
    };
    let push = Push::with(&paths, Box::new(post));
    push.state(&device).unwrap();
    push.turn_on(&device, &subscription(ENDPOINT)).unwrap();
    Played {
        push,
        device,
        answer,
        sent,
        paths,
        _home: home,
    }
}

fn subscription(endpoint: &str) -> Subscription {
    let key = EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new()).unwrap();
    Subscription {
        endpoint: endpoint.into(),
        public_key: BASE64.encode(key.compute_public_key().unwrap()),
        secret: BASE64.encode([1; 16]),
    }
}

impl Played {
    fn sent(&self) -> usize {
        self.sent.load(Ordering::SeqCst)
    }

    fn state(&self) -> Notifications {
        self.push.state(&self.device).unwrap()
    }
}

#[test]
fn a_removed_device_gets_nothing() {
    let played = play();
    played.push.test(&played.device);
    assert_eq!(played.sent(), 1);
    assert_eq!(played.state().test, NotificationTest::Accepted {});

    // As an older program would do it, which does not know the subscriptions.
    let memory = Memory::new(&played.paths);
    let mut remembered = memory.read().unwrap();
    remembered.forget_devices();
    memory.write(&remembered).unwrap();
    played.push.test(&played.device);
    assert_eq!(played.sent(), 1);

    assert!(played.state().endpoint.is_some());
    forget_removed(&played.paths).unwrap();
    assert_eq!(played.state().endpoint, None);
}

#[test]
fn a_subscription_that_has_ended_is_removed() {
    let played = play();
    played.answer.store(503, Ordering::SeqCst);
    played.push.test(&played.device);
    let message = "The push service refused the message (503).".into();
    assert_eq!(played.state().test, NotificationTest::Failed { message });
    assert_eq!(played.state().endpoint.as_deref(), Some(ENDPOINT));

    played.answer.store(410, Ordering::SeqCst);
    played.push.test(&played.device);
    assert_eq!(played.state().test, NotificationTest::Ended {});
    assert_eq!(played.state().endpoint, None);
}

#[test]
fn only_push_services_get_messages() {
    let played = play();
    for wrong in [
        "http://fcm.googleapis.com/a",
        "https://fcm.googleapis.com:8443/a",
        "https://fcm.googleapis.com@localhost/a",
        "https://me@fcm.googleapis.com/a",
        "https://fcm.googleapis.com.example.com/a",
        "https://notify.windows.com/a",
        "https://127.0.0.1/a",
        "/a",
    ] {
        let refused = played.push.turn_on(&played.device, &subscription(wrong));
        assert!(refused.is_err(), "{wrong}");
    }
    assert_eq!(played.state().endpoint.as_deref(), Some(ENDPOINT));
    assert!(service("https://wns2-par02p.notify.windows.com/w/?token=a").is_some());
}
