//! Calls that wait for events. Each has a thread and a connection of its own, so the MCP server
//! answers a `ping` and other calls meanwhile. A cancelled one is not answered any more.

use serde_json::Value;
use std::collections::HashMap;
use std::io;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, MutexGuard};

/// The waits that have not ended, by the ID of their request, with their connection to the daemon
/// once it exists.
#[derive(Clone, Default)]
pub struct Waits(Arc<Mutex<HashMap<String, Option<UnixStream>>>>);

impl Waits {
    fn running(&self) -> MutexGuard<'_, HashMap<String, Option<UnixStream>>> {
        self.0.lock().expect("a wait panicked")
    }

    /// Call it before the thread starts, so that a cancellation cannot come too early.
    pub fn begin(&self, request: &Value) {
        self.running().insert(request.to_string(), None);
    }

    /// Keeps the connection that a cancellation has to close. Fails if it was cancelled already.
    pub fn connected(&self, request: &Value, connection: UnixStream) -> Result<(), String> {
        match self.running().get_mut(&request.to_string()) {
            Some(known) => {
                *known = Some(connection);
                Ok(())
            }
            None => Err("this call was cancelled".into()),
        }
    }

    /// Returns whether the call still wants its answer.
    pub fn end(&self, request: &Value) -> bool {
        self.running().remove(&request.to_string()).is_some()
    }

    /// Ends a wait. The daemon notices the closed connection. Other calls are not known here.
    pub fn cancel(&self, request: &Value) -> io::Result<()> {
        match self.running().remove(&request.to_string()) {
            Some(Some(connection)) => connection.shutdown(Shutdown::Both),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Read;

    #[test]
    fn a_cancelled_wait_loses_its_connection_and_gets_no_answer() {
        let waits = Waits::default();
        let (early, late, other) = (json!(1), json!("1"), json!(2));
        for id in [&early, &late, &other] {
            waits.begin(id);
        }
        waits.cancel(&early).unwrap();
        let (ours, _daemon) = UnixStream::pair().unwrap();
        assert!(waits.connected(&early, ours).is_err());

        let (ours, mut daemon) = UnixStream::pair().unwrap();
        waits.connected(&late, ours.try_clone().unwrap()).unwrap();
        waits.cancel(&late).unwrap();
        assert_eq!(daemon.read(&mut [0]).unwrap(), 0, "it was closed");
        assert!(!waits.end(&late));
        assert!(waits.end(&other));
    }
}
