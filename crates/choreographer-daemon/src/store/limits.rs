//! What the providers last reported about the limits of a subscription. All projects share them.

use super::{Store, now};
use crate::Result;
use crate::config::Provider;
use choreographer_core::limits::Limits;
use choreographer_core::reached::Waits;
use rusqlite::{OptionalExtension, params};

impl Store {
    pub fn limits(&self, provider: Provider) -> Result<Limits> {
        let sql = "SELECT report FROM limits WHERE provider = ?1";
        let row = (self.db).query_row(sql, [provider.as_str()], |row| row.get::<_, String>(0));
        // The next report replaces what cannot be read.
        let report = row.optional()?;
        Ok(report
            .and_then(|report| serde_json::from_str(&report).ok())
            .unwrap_or_default())
    }

    /// Takes over what is new in a report, and returns all limits if anything was.
    pub fn update_limits(&mut self, provider: Provider, report: &Limits) -> Result<Option<Limits>> {
        let mut limits = self.limits(provider)?;
        if !limits.update(report, now()) {
            return Ok(None);
        }
        let json = serde_json::to_string(&limits).expect("limits are valid JSON");
        let sql = "INSERT OR REPLACE INTO limits (provider, report) VALUES (?1, ?2)";
        self.db.execute(sql, params![provider.as_str(), json])?;
        Ok(Some(limits))
    }

    /// The reached limits of a provider, also those that have reset since.
    pub fn limit_waits(&self, provider: Provider) -> Result<Waits> {
        let sql = "SELECT waits FROM limit_waits WHERE provider = ?1";
        let row = (self.db).query_row(sql, [provider.as_str()], |row| row.get::<_, String>(0));
        let waits = row.optional()?;
        Ok(waits
            .and_then(|waits| serde_json::from_str(&waits).ok())
            .unwrap_or_default())
    }

    pub fn set_limit_waits(&mut self, provider: Provider, waits: &Waits) -> Result<()> {
        let json = serde_json::to_string(waits).expect("waits are valid JSON");
        let sql = "INSERT OR REPLACE INTO limit_waits (provider, waits) VALUES (?1, ?2)";
        self.db.execute(sql, params![provider.as_str(), json])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::limits::{FIVE_HOUR, Window};

    #[test]
    fn limits_are_kept_for_each_provider_after_a_restart() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("test.db");
        let mut store = Store::open(&file).unwrap();
        let report = |used| {
            let window = Window {
                used_percent: Some(used),
                resets_at: Some(i64::MAX / 2),
                ..Window::default()
            };
            Limits([(FIVE_HOUR.to_owned(), window)].into())
        };
        let changed = store.update_limits(Provider::Claude, &report(41)).unwrap();
        assert!(changed.unwrap().0[FIVE_HOUR].reported_at > 0);
        let older = store.update_limits(Provider::Claude, &report(39)).unwrap();
        assert_eq!(older, None);

        let store = Store::open(&file).unwrap();
        let limits = store.limits(Provider::Claude).unwrap();
        assert_eq!(limits.0[FIVE_HOUR].used_percent, Some(41));
        assert!(!store.limits(Provider::Codex).unwrap().are_known());
    }
}
