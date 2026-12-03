//! Read connections, kept for a short time after a finished read: connecting anew for every map
//! costs more than most of its queries. Bursts wait here instead of taking every connection the
//! database has.

use std::ops::Deref;
use std::pin::Pin;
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

pub(super) struct ReadClient {
    client: Client,
    pool: Arc<Pool>,
    _busy: Option<OwnedSemaphorePermit>,
}

impl Deref for ReadClient {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.client
    }
}

impl ReadClient {
    pub(super) async fn acquire(
        url: &str,
        connect: impl Future<Output = Result<Client, StoreError>>,
    ) -> Result<Self, StoreError> {
        let pool = Pool::of(url);
        let busy = tokio::time::timeout(MAX_WAIT, pool.busy.clone().acquire_owned())
            .await
            .ok()
            .and_then(Result::ok);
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
    client: Option<ReadClient>,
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
