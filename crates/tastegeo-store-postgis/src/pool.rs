//! Connections, kept for a short time after a finished read or edit: connecting anew for every map
//! costs more than most of its queries. Bursts of reads wait here instead of taking every
//! connection the database has.

use std::ops::Deref;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use futures_core::Stream;
use tastegeo_datastore_api::StoreError;
use tokio::runtime::{Handle, Id};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_postgres::Client;
use zeroize::Zeroizing;

/// An unused connection is closed after this long.
const MAX_AGE: Duration = Duration::from_secs(30);
const MAX_IDLE: usize = 10;
/// Connections of one database in use at once by one runtime. The server has three of them
/// (maps, data services, the rest), which together stay under `PostgreSQL`'s default of 100.
const MAX_BUSY: usize = 25;
/// A request that reads several layers holds one connection while it waits for the next, so
/// waiting ends: exceeding the limit is better than requests blocking each other.
const MAX_WAIT: Duration = Duration::from_secs(5);

struct Pool {
    url: Zeroizing<String>,
    /// A connection is driven by the runtime that opened it: a map's must not serve the console.
    runtime: Id,
    busy: Arc<Semaphore>,
    idle: Mutex<Vec<(Client, Instant)>>,
}

static POOLS: Mutex<Vec<Arc<Pool>>> = Mutex::new(Vec::new());

impl Pool {
    fn of(url: &str) -> Arc<Self> {
        let runtime = Handle::current().id();
        let mut pools = POOLS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pool) = pools
            .iter()
            .find(|pool| pool.runtime == runtime && *pool.url == url)
        {
            return pool.clone();
        }
        // Pools of databases that are no longer read.
        pools.retain(|pool| Arc::strong_count(pool) > 1 || !pool.idle().is_empty());
        let pool = Arc::new(Self {
            url: Zeroizing::new(url.to_owned()),
            runtime,
            busy: Arc::new(Semaphore::new(MAX_BUSY)),
            idle: Mutex::default(),
        });
        pools.push(pool.clone());
        pool
    }

    /// The connections that can still be used.
    fn idle(&self) -> std::sync::MutexGuard<'_, Vec<(Client, Instant)>> {
        let mut idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner);
        idle.retain(|(client, since)| !client.is_closed() && since.elapsed() < MAX_AGE);
        idle
    }
}

pub(super) struct PooledClient {
    client: Client,
    pool: Arc<Pool>,
    _busy: Option<OwnedSemaphorePermit>,
}

impl Deref for PooledClient {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.client
    }
}

impl PooledClient {
    /// `bounded` waits for a turn among the reads. Edits do not: one may wait long for a row lock.
    pub(super) async fn acquire(
        url: &str,
        bounded: bool,
        connect: impl Future<Output = Result<Client, StoreError>>,
    ) -> Result<Self, StoreError> {
        let pool = Pool::of(url);
        let busy = if bounded {
            tokio::time::timeout(MAX_WAIT, pool.busy.clone().acquire_owned())
                .await
                .ok()
                .and_then(Result::ok)
        } else {
            None
        };
        let kept = pool.idle().pop();
        let client = match kept {
            Some((client, _)) => client,
            None => connect.await?,
        };
        Ok(Self {
            client,
            pool,
            _busy: busy,
        })
    }

    /// Only for a connection whose statement ended by itself: a cancel request still under way
    /// would stop the next reader's query.
    fn release(self) {
        // The last reader may end on another runtime, or after it is gone.
        let Ok(handle) = Handle::try_current() else {
            return;
        };
        let mut idle = self.pool.idle();
        if idle.len() >= MAX_IDLE {
            return;
        }
        if idle.is_empty() {
            let pool = self.pool.clone();
            handle.spawn(async move {
                loop {
                    tokio::time::sleep(MAX_AGE / 2).await;
                    if pool.idle().is_empty() {
                        break;
                    }
                }
            });
        }
        idle.push((self.client, Instant::now()));
    }

    /// Keeps the connection after a statement that answered completely.
    pub(super) fn after<T>(self, result: Result<T, StoreError>) -> Result<T, StoreError> {
        if result.is_ok() {
            self.release();
        }
        result
    }

    /// Keeps the connection once the rows have been read to their end.
    pub(super) fn after_rows<T: 'static>(self, rows: Rows<T>) -> Rows<T> {
        Box::pin(Held {
            rows,
            client: Some(self),
        })
    }
}

type Rows<T> = Pin<Box<dyn Stream<Item = Result<T, StoreError>> + Send>>;

struct Held<T> {
    rows: Rows<T>,
    client: Option<PooledClient>,
}

impl<T> Stream for Held<T> {
    type Item = Result<T, StoreError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let next = self.rows.as_mut().poll_next(context);
        match &next {
            Poll::Ready(None) => {
                if let Some(client) = self.client.take() {
                    client.release();
                }
            }
            Poll::Ready(Some(Err(_))) => self.client = None,
            _ => {}
        }
        next
    }
}

/// The reads of a transaction. One that did not reach its end sends a cancel request, which may
/// arrive after the commit and stop the next user's query: that connection is not kept.
#[derive(Default)]
pub(super) struct Reads(Arc<AtomicUsize>);

impl Reads {
    pub(super) fn begin(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }

    pub(super) fn finished(&self) -> bool {
        self.0.load(Ordering::Acquire) == 0
    }

    pub(super) fn until_end<T: 'static>(&self, rows: Rows<T>) -> Rows<T> {
        Box::pin(Counted {
            rows,
            open: Some(self.0.clone()),
        })
    }
}

struct Counted<T> {
    rows: Rows<T>,
    open: Option<Arc<AtomicUsize>>,
}

impl<T> Stream for Counted<T> {
    type Item = Result<T, StoreError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let next = self.rows.as_mut().poll_next(context);
        match &next {
            Poll::Ready(None) => {
                if let Some(open) = self.open.take() {
                    open.fetch_sub(1, Ordering::AcqRel);
                }
            }
            Poll::Ready(Some(Err(_))) => self.open = None,
            _ => {}
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::{Reads, Rows, StoreError};
    use futures_util::{StreamExt as _, stream};

    #[tokio::test]
    async fn a_transaction_is_finished_once_every_read_reached_its_end() {
        let rows = |rows: Vec<Result<u8, StoreError>>| -> Rows<u8> { Box::pin(stream::iter(rows)) };
        let reads = Reads::default();
        assert!(reads.finished());
        reads.begin();
        let mut whole = reads.until_end(rows(vec![Ok(1)]));
        assert!(whole.next().await.is_some());
        assert!(!reads.finished());
        assert!(whole.next().await.is_none());
        assert!(reads.finished());

        reads.begin();
        drop(reads.until_end(rows(vec![Ok(1)])));
        assert!(!reads.finished());

        let reads = Reads::default();
        reads.begin();
        let failed = reads.until_end(rows(vec![Err(StoreError::Cancelled)]));
        assert_eq!(failed.count().await, 1);
        assert!(!reads.finished());
    }
}
