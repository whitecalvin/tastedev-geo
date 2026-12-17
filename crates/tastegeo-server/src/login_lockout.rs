//! Failed sign-in counting and lockout for Basic users. A cluster server also keeps the counts in
//! `<state file>.logins`, so every server adds to the same count and follows the same lockout;
//! a successful sign-in only writes there when that user has failures on record.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{LocalAuthLockoutPolicy, StateLock, atomic_state_replace};

#[derive(Debug, Clone, Copy)]
struct Failure {
    failures: u32,
    locked_until: Option<Instant>,
}

/// One user's line in the shared file; times are seconds since 1970 so every server reads them.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct SharedFailure {
    failures: u32,
    locked_until: Option<u64>,
}

pub(crate) struct LoginFailures {
    policy: LocalAuthLockoutPolicy,
    failures: Mutex<BTreeMap<String, Failure>>,
    shared: OnceLock<PathBuf>,
}

impl LoginFailures {
    pub(crate) fn new(policy: LocalAuthLockoutPolicy) -> Self {
        Self {
            policy,
            failures: Mutex::default(),
            shared: OnceLock::new(),
        }
    }

    /// Counts in `path` from now on, together with the other servers of the cluster.
    pub(crate) fn share(&self, path: PathBuf) {
        if self.shared.set(path).is_ok() {
            self.refresh();
        }
    }

    pub(crate) fn locked(&self, subject: &str, now: Instant) -> bool {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        match failures.get(subject).copied() {
            Some(failure) if failure.locked_until.is_some_and(|until| until > now) => true,
            Some(failure) if failure.locked_until.is_some() => {
                failures.remove(subject);
                false
            }
            _ => false,
        }
    }

    /// Records a sign-in. Returns `false` when a new failing user does not fit in the table.
    pub(crate) fn record(&self, subject: &str, now: Instant, success: bool) -> bool {
        if let Some(path) = self.shared.get() {
            let known = self
                .failures
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains_key(subject);
            if (!success || known)
                && let Some(table) = self.update_shared(path, subject, success)
            {
                self.mirror(&table, now);
                return success || table.contains_key(subject);
            }
            // The shared file cannot be used: count here so this server still locks out.
        }
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        if success {
            failures.remove(subject);
            return true;
        }
        failures.retain(|_, failure| failure.locked_until.is_none_or(|until| until > now));
        if !failures.contains_key(subject) && failures.len() >= self.policy.maximum_subjects {
            return false;
        }
        let failure = failures.entry(subject.to_owned()).or_insert(Failure {
            failures: 0,
            locked_until: None,
        });
        failure.failures = failure.failures.saturating_add(1);
        if failure.failures >= self.policy.maximum_failures {
            failure.locked_until = now.checked_add(self.policy.lockout_duration);
        }
        true
    }

    /// Takes over the counts and lockouts the other servers wrote.
    pub(crate) fn refresh(&self) {
        if let Some(table) = self.shared.get().and_then(|path| read(path)) {
            self.mirror(&table, Instant::now());
        }
    }

    /// Ends `subject`'s lockout as if its time had run out.
    #[cfg(test)]
    pub(crate) fn expire(&self, subject: &str) {
        if let Some(failure) = self
            .failures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_mut(subject)
        {
            failure.locked_until = Some(Instant::now());
        }
    }

    fn update_shared(
        &self,
        path: &Path,
        subject: &str,
        success: bool,
    ) -> Option<BTreeMap<String, SharedFailure>> {
        let _lock = StateLock::acquire(sibling(path, ".lock")).ok()?;
        let mut table = read(path).unwrap_or_default();
        let now = unix_now();
        table.retain(|_, failure| failure.locked_until.is_none_or(|until| until > now));
        if success {
            if table.remove(subject).is_none() {
                return Some(table);
            }
        } else {
            if !table.contains_key(subject) && table.len() >= self.policy.maximum_subjects {
                return Some(table);
            }
            let failure = table.entry(subject.to_owned()).or_default();
            failure.failures = failure.failures.saturating_add(1);
            if failure.failures >= self.policy.maximum_failures {
                failure.locked_until =
                    Some(now.saturating_add(self.policy.lockout_duration.as_secs().max(1)));
            }
        }
        let bytes = serde_json::to_vec(&table).ok()?;
        atomic_state_replace(path, &bytes).ok()?;
        Some(table)
    }

    fn mirror(&self, table: &BTreeMap<String, SharedFailure>, now: Instant) {
        let unix = unix_now();
        let mirrored = table
            .iter()
            .map(|(subject, failure)| {
                let locked_until = failure.locked_until.and_then(|until| {
                    now.checked_add(Duration::from_secs(until.saturating_sub(unix)))
                });
                (
                    subject.clone(),
                    Failure {
                        failures: failure.failures,
                        locked_until,
                    },
                )
            })
            .collect();
        *self.failures.lock().unwrap_or_else(PoisonError::into_inner) = mirrored;
    }
}

fn read(path: &Path) -> Option<BTreeMap<String, SharedFailure>> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).ok(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(BTreeMap::new()),
        Err(_) => None,
    }
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> LocalAuthLockoutPolicy {
        LocalAuthLockoutPolicy {
            maximum_failures: 3,
            lockout_duration: Duration::from_secs(300),
            maximum_subjects: 2,
        }
    }

    #[test]
    fn servers_sharing_the_file_add_to_one_count_and_follow_one_lockout() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("runtime.json.logins");
        let (first, second) = (LoginFailures::new(policy()), LoginFailures::new(policy()));
        first.share(path.clone());
        second.share(path.clone());
        let now = Instant::now();
        assert!(first.record("alice", now, false));
        assert!(second.record("alice", now, false));
        assert!(!first.locked("alice", now) && !second.locked("alice", now));
        // The third failure, on either server, locks the user on the server that saw it ...
        assert!(first.record("alice", now, false));
        assert!(first.locked("alice", now));
        // ... and on the other one at its next check.
        assert!(!second.locked("alice", now));
        second.refresh();
        assert!(second.locked("alice", now));
        assert!(!second.locked("bob", now));
    }

    #[test]
    fn success_clears_shared_failures_only_when_some_are_on_record() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("runtime.json.logins");
        let (first, second) = (LoginFailures::new(policy()), LoginFailures::new(policy()));
        first.share(path.clone());
        second.share(path.clone());
        let now = Instant::now();
        assert!(second.record("carol", now, true));
        assert!(!path.exists(), "a success without failures does not write");
        first.record("alice", now, false);
        first.record("alice", now, false);
        second.refresh();
        assert!(second.record("alice", now, true));
        first.refresh();
        first.record("alice", now, false);
        first.record("alice", now, false);
        assert!(
            !first.locked("alice", now),
            "the success started the count again"
        );
    }

    #[test]
    fn a_full_table_refuses_new_users_and_an_unusable_file_counts_locally() {
        let directory = tempfile::tempdir().unwrap();
        let shared = LoginFailures::new(policy());
        shared.share(directory.path().join("runtime.json.logins"));
        let now = Instant::now();
        assert!(shared.record("a", now, false) && shared.record("b", now, false));
        assert!(!shared.record("c", now, false));
        // A directory where the file should be: the server still locks out on its own.
        let blocked = LoginFailures::new(policy());
        blocked.share(directory.path().to_path_buf());
        for _ in 0..3 {
            assert!(blocked.record("dave", now, false));
        }
        assert!(blocked.locked("dave", now));
    }

    #[test]
    fn a_lockout_ends_after_its_duration() {
        let alone = LoginFailures::new(policy());
        let now = Instant::now();
        for _ in 0..3 {
            alone.record("erin", now, false);
        }
        assert!(alone.locked("erin", now));
        assert!(!alone.locked("erin", now + Duration::from_secs(301)));
    }
}
