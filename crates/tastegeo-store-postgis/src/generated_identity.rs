//! `GeoTools`' string-key profile: `fid-` plus a Java `UID` with `_` separators.
//! Native UUID columns retain their UUID generator in the caller.
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tastegeo_datastore_api::StoreError;

struct State {
    process: i32,
    millis: u128,
    counter: i16,
}

impl State {
    fn next(&mut self, now: u128) -> String {
        if self.counter == i16::MAX {
            self.millis = now.max(self.millis + 1);
            self.counter = i16::MIN;
        } else {
            self.counter += 1;
        }
        let process = signed_hex(i64::from(self.process));
        let counter = signed_hex(i64::from(self.counter));
        format!("fid-{process}_{:x}_{counter}", self.millis)
    }
}

fn signed_hex(value: i64) -> String {
    if value < 0 {
        format!("-{:x}", value.unsigned_abs())
    } else {
        format!("{value:x}")
    }
}

pub(crate) fn for_column(cast: Option<&str>) -> Result<String, StoreError> {
    if cast == Some("uuid") {
        Ok(uuid::Uuid::new_v4().to_string())
    } else {
        next()
    }
}

pub(crate) fn next() -> Result<String, StoreError> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StoreError::Backend)?
        .as_millis();
    let state = STATE.get_or_init(|| {
        let bytes = uuid::Uuid::new_v4().into_bytes();
        Mutex::new(State {
            process: i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            millis: now,
            counter: i16::MAX,
        })
    });
    Ok(state.lock().map_err(|_| StoreError::Backend)?.next(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uid_profile_survives_clock_rollback_and_counter_exhaustion() {
        let mut state = State {
            process: -26,
            millis: 0x100,
            counter: i16::MAX,
        };
        assert_eq!(state.next(0xff), "fid--1a_101_-8000");
        assert_eq!(state.next(0), "fid--1a_101_-7fff");
        state.counter = i16::MAX;
        assert_eq!(state.next(0), "fid--1a_102_-8000");
    }
}
