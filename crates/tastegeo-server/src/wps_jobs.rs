//! Stored WPS executions (`storeExecuteResponse="true"`): the process runs in the background and
//! the caller asks its `statusLocation` (`request=GetExecutionStatus&executionId=…`) until it has
//! finished, or stops it (`request=Dismiss`). Executions are kept in memory — a restart forgets
//! them — and only their owner sees them over WPS. Servers of a cluster also record them in
//! `<state file>.wps`, so any of them answers for one another runs, and deleting the record there
//! stops it. Administrators list and stop them over REST:
//!
//!   GET    /rest/wps/executions[.json]   every kept execution (newest first)
//!   GET    /rest/wps/executions/{id}     its status document (the result once it has finished)
//!   DELETE /rest/wps/executions/{id}     stops and forgets it

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use axum::Extension;
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::sync::Semaphore;

use super::{
    Action, AppState, ResolvedClientIp, authorize_rest_collection, bounded_json, emit_rest_success,
    rest_denial, wps_http_response, wps_layer_features,
};

/// Executions running at once; the rest wait their turn.
const MAX_RUNNING: usize = 4;
/// Executions waiting or running at once; more are refused (`ServerBusy`).
const MAX_ACTIVE: usize = 32;
/// Executions kept, finished ones expiring after [`KEEP`].
const MAX_KEPT: usize = 256;
const KEEP: Duration = Duration::from_hours(1);
/// Bytes of finished results kept; the oldest go first.
const MAX_KEPT_RESULT_BYTES: usize = 128 * 1024 * 1024;
pub(crate) const REST_COLLECTION: &str = "wps";

#[derive(Clone, Debug)]
enum Phase {
    Accepted,
    Running(u8),
    Succeeded(Arc<Vec<u8>>),
    Failed(String),
    Dismissed,
}

impl Phase {
    fn finished(&self) -> bool {
        matches!(self, Self::Succeeded(_) | Self::Failed(_) | Self::Dismissed)
    }

    fn percent(&self) -> u8 {
        match self {
            Self::Accepted => 0,
            Self::Running(percent) => *percent,
            Self::Succeeded(_) | Self::Failed(_) | Self::Dismissed => 100,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Running(_) => "running",
            Self::Succeeded(_) => "succeeded",
            Self::Failed(_) => "failed",
            Self::Dismissed => "dismissed",
        }
    }
}

pub(crate) struct WpsJob {
    id: String,
    process: String,
    owner: Option<String>,
    created: SystemTime,
    state: Mutex<(Phase, Option<SystemTime>)>,
    task: Mutex<Option<tokio::task::AbortHandle>>,
    /// The file a stored `gs:Download` produced, for `GetExecutionResult`.
    file: Mutex<Option<Arc<super::wps_download::DownloadResult>>>,
    /// What the shared folder of a cluster says about it, as `(status, percent)`.
    recorded: Mutex<Option<(String, u8)>>,
}

impl WpsJob {
    fn phase(&self) -> Phase {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .clone()
    }

    /// Moves the execution on unless it has already finished (a dismissed one stays dismissed).
    fn set(&self, phase: Phase) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.0.finished() {
            return;
        }
        if phase.finished() {
            state.1 = Some(SystemTime::now());
        }
        state.0 = phase;
    }

    /// Stops it wherever it is.
    fn stop(&self) {
        self.set(Phase::Dismissed);
        if let Some(task) = self
            .task
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            task.abort();
        }
    }

    fn result_bytes(&self) -> usize {
        let file = self
            .file
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map_or(0, |file| file.bytes.len());
        file + match &self.state.lock().unwrap_or_else(PoisonError::into_inner).0 {
            Phase::Succeeded(body) => body.len(),
            _ => 0,
        }
    }
}

/// An execution in the shared folder of a cluster; `<id>.xml` and `<id>.bin` hold its results.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Record {
    id: String,
    process: String,
    owner: Option<String>,
    /// The server that runs it.
    node: String,
    /// Milliseconds since 1970.
    created: u64,
    finished: Option<u64>,
    status: String,
    percent: u8,
    message: Option<String>,
    /// Content type and name of the file a download produced.
    file: Option<(String, String)>,
}

impl Record {
    fn expired(&self) -> bool {
        self.finished
            .is_some_and(|finished| finished.saturating_add(millis(KEEP)) < now_millis())
    }

    fn fail(&mut self, message: &str) {
        "failed".clone_into(&mut self.status);
        self.message = Some(message.to_owned());
        self.percent = 100;
        self.finished = Some(now_millis());
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn since_1970(time: SystemTime) -> u64 {
    millis(
        time.duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default(),
    )
}

fn now_millis() -> u64 {
    since_1970(SystemTime::now())
}

const ABANDONED: &str = "the server that ran it stopped";

/// The folder where the servers of a cluster record their executions. Its functions block.
struct SharedJobs {
    directory: PathBuf,
    /// The folder of the server list, for servers that stopped without a word.
    nodes: PathBuf,
    node: String,
}

impl SharedJobs {
    /// `None` for an identifier no server gave out.
    fn path(&self, id: &str, extension: &str) -> Option<PathBuf> {
        (!id.is_empty() && id.len() <= 64 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| self.directory.join(format!("{id}.{extension}")))
    }

    fn write(&self, record: &Record) -> Option<()> {
        super::atomic_state_replace(
            &self.path(&record.id, "json")?,
            &serde_json::to_vec(record).ok()?,
        )
        .ok()
    }

    /// Records where `job` is. One whose record is gone was dismissed on another server.
    fn publish(&self, job: &WpsJob) -> Option<()> {
        let mut recorded = job.recorded.lock().unwrap_or_else(PoisonError::into_inner);
        let (phase, finished) = job
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let current = (phase.name().to_owned(), phase.percent());
        if matches!(phase, Phase::Dismissed) || recorded.as_ref() == Some(&current) {
            return Some(());
        }
        // shortcut: a dismissal between this check and the write is lost and the execution ends by
        // itself; a lock file when that matters.
        if recorded.is_some() && !self.path(&job.id, "json")?.is_file() {
            job.stop();
            return Some(());
        }
        if let Phase::Succeeded(body) = &phase {
            super::atomic_state_replace(&self.path(&job.id, "xml")?, body).ok()?;
        }
        let file = job
            .file
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(file) = &file {
            super::atomic_state_replace(&self.path(&job.id, "bin")?, &file.bytes).ok()?;
        }
        self.write(&Record {
            id: job.id.clone(),
            process: job.process.clone(),
            owner: job.owner.clone(),
            node: self.node.clone(),
            created: since_1970(job.created),
            finished: finished.map(since_1970),
            status: current.0.clone(),
            percent: current.1,
            message: match phase {
                Phase::Failed(message) => Some(message),
                _ => None,
            },
            file: file.map(|file| (file.content_type.clone(), file.filename.clone())),
        })?;
        *recorded = Some(current);
        Some(())
    }

    fn read(&self, id: &str) -> Option<Record> {
        let bytes = std::fs::read(self.path(id, "json")?).ok()?;
        serde_json::from_slice::<Record>(&bytes)
            .ok()
            .filter(|record| record.id == id)
    }

    fn remove(&self, id: &str) -> bool {
        let Some(record) = self.path(id, "json") else {
            return false;
        };
        let removed = std::fs::remove_file(&record).is_ok();
        for extension in ["xml", "bin"] {
            let _ = std::fs::remove_file(record.with_extension(extension));
        }
        removed
    }

    fn ids(&self) -> Option<BTreeSet<String>> {
        Some(
            std::fs::read_dir(&self.directory)
                .ok()?
                .filter_map(|entry| {
                    let name = entry.ok()?.file_name().into_string().ok()?;
                    Some(name.strip_suffix(".json")?.to_owned())
                })
                .collect(),
        )
    }

    /// The records newest first, without the results. One whose server stopped has failed.
    fn records(&self) -> Vec<Record> {
        let mut records = self
            .ids()
            .unwrap_or_default()
            .iter()
            .filter_map(|id| self.read(id))
            .filter(|record| !record.expired())
            .collect::<Vec<_>>();
        self.fail_abandoned(&mut records);
        records.sort_by_key(|record| std::cmp::Reverse(record.created));
        records
    }

    fn fail_abandoned(&self, records: &mut [Record]) {
        if records.iter().all(|record| record.finished.is_some()) {
            return;
        }
        let running = super::read_cluster_nodes(&self.nodes)
            .into_iter()
            .filter(|node| node["responding"] == true)
            .filter_map(|node| node["node"].as_str().map(str::to_owned))
            .collect::<BTreeSet<_>>();
        for record in records {
            if record.finished.is_none()
                && record.node != self.node
                && !running.contains(&record.node)
            {
                record.fail(ABANDONED);
            }
        }
    }

    fn load(&self, id: &str) -> Option<Arc<WpsJob>> {
        let mut records = [self.read(id).filter(|record| !record.expired())?];
        self.fail_abandoned(&mut records);
        let [record] = records;
        let phase = match record.status.as_str() {
            "accepted" => Phase::Accepted,
            "running" => Phase::Running(record.percent),
            "succeeded" => Phase::Succeeded(Arc::new(std::fs::read(self.path(id, "xml")?).ok()?)),
            _ => Phase::Failed(record.message.unwrap_or_default()),
        };
        let file = match record.file {
            Some((content_type, filename)) => Some(Arc::new(super::wps_download::DownloadResult {
                bytes: std::fs::read(self.path(id, "bin")?).ok()?,
                content_type,
                filename,
            })),
            None => None,
        };
        let time = |value: u64| SystemTime::UNIX_EPOCH + Duration::from_millis(value);
        Some(Arc::new(WpsJob {
            id: record.id,
            process: record.process,
            owner: record.owner,
            created: time(record.created),
            state: Mutex::new((phase, record.finished.map(time))),
            task: Mutex::new(None),
            file: Mutex::new(file),
            recorded: Mutex::new(None),
        }))
    }

    /// Deletes what expired, then the oldest finished executions over the limits of one server.
    fn sweep(&self) {
        let limit = u64::try_from(MAX_KEPT_RESULT_BYTES).unwrap_or(u64::MAX);
        let mut records = self
            .ids()
            .unwrap_or_default()
            .iter()
            .filter_map(|id| self.read(id))
            .collect::<Vec<_>>();
        // A server that never came back leaves its executions unfinished for good.
        records.retain(|record| {
            let abandoned = record.finished.is_none()
                && record.node != self.node
                && record.created.saturating_add(millis(KEEP)) < now_millis()
                && !super::read_cluster_nodes(&self.nodes)
                    .iter()
                    .any(|node| node["node"] == record.node.as_str());
            let gone = record.expired() || abandoned;
            if gone {
                self.remove(&record.id);
            }
            !gone
        });
        records.sort_by_key(|record| std::cmp::Reverse(record.created));
        let mut bytes = 0_u64;
        for (index, record) in records.iter().enumerate() {
            bytes += ["xml", "bin"]
                .iter()
                .filter_map(|extension| self.path(&record.id, extension))
                .filter_map(|path| std::fs::metadata(path).ok())
                .map(|metadata| metadata.len())
                .sum::<u64>();
            // The newest result stays, however large it is.
            if index > 0 && record.finished.is_some() && (index >= MAX_KEPT || bytes > limit) {
                self.remove(&record.id);
            }
        }
    }

    /// Marks the unfinished executions of this server as failed: it stops, or just started.
    fn abandon(&self) {
        for id in self.ids().unwrap_or_default() {
            if let Some(mut record) = self.read(&id)
                && record.node == self.node
                && record.finished.is_none()
            {
                record.fail(ABANDONED);
                let _ = self.write(&record);
            }
        }
    }
}

pub(crate) struct WpsJobs {
    jobs: Mutex<Vec<Arc<WpsJob>>>,
    slots: Arc<Semaphore>,
    shared: OnceLock<SharedJobs>,
}

impl Default for WpsJobs {
    fn default() -> Self {
        Self {
            jobs: Mutex::new(Vec::new()),
            slots: Arc::new(Semaphore::new(MAX_RUNNING)),
            shared: OnceLock::new(),
        }
    }
}

impl WpsJobs {
    /// Records executions for the other servers of a cluster from now on.
    pub(crate) fn share(&self, directory: PathBuf, nodes: PathBuf, node: String) {
        let _ = std::fs::create_dir_all(&directory);
        let shared = self.shared.get_or_init(|| SharedJobs {
            directory,
            nodes,
            node,
        });
        shared.abandon();
        shared.sweep();
    }

    /// The regular exchange with the other servers of a cluster.
    pub(crate) fn exchange(&self) {
        let Some(shared) = self.shared.get() else {
            return;
        };
        let (jobs, expired) = {
            let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
            let before = jobs.len();
            prune(&mut jobs);
            (jobs.clone(), jobs.len() < before)
        };
        if expired {
            shared.sweep();
        }
        if jobs.is_empty() {
            return;
        }
        for job in &jobs {
            let _ = shared.publish(job);
        }
        // Dismissed on another server, or swept there.
        let Some(ids) = shared.ids() else {
            return;
        };
        for job in jobs {
            let recorded = job
                .recorded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_some();
            if recorded && !ids.contains(&job.id) {
                job.stop();
                self.forget(&job.id);
            }
        }
    }

    /// The last step of a stopping server.
    pub(crate) fn leave(&self) {
        if let Some(shared) = self.shared.get() {
            shared.abandon();
        }
    }

    fn forget(&self, id: &str) -> Option<Arc<WpsJob>> {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        let index = jobs.iter().position(|job| job.id == id)?;
        Some(jobs.remove(index))
    }

    fn start(&self, process: String, owner: Option<String>) -> Option<Arc<WpsJob>> {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        prune(&mut jobs);
        if jobs.iter().filter(|job| !job.phase().finished()).count() >= MAX_ACTIVE {
            return None;
        }
        let job = Arc::new(WpsJob {
            id: uuid::Uuid::new_v4().simple().to_string(),
            process,
            owner,
            created: SystemTime::now(),
            state: Mutex::new((Phase::Accepted, None)),
            task: Mutex::new(None),
            file: Mutex::new(None),
            recorded: Mutex::new(None),
        });
        jobs.push(job.clone());
        Some(job)
    }

    /// The execution, from memory or the shared folder. Blocks.
    fn get(&self, id: &str) -> Option<Arc<WpsJob>> {
        let here = self
            .jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|job| job.id == id)
            .cloned();
        here.or_else(|| self.shared.get()?.load(id))
    }

    /// Stops the execution and forgets it. Blocks.
    fn dismiss(&self, id: &str) -> bool {
        let job = self.forget(id);
        if let Some(job) = &job {
            job.stop();
        }
        // Waits for a record being written, so it is not left behind.
        let _recorded = job
            .as_ref()
            .map(|job| job.recorded.lock().unwrap_or_else(PoisonError::into_inner));
        let removed = self.shared.get().is_some_and(|shared| shared.remove(id));
        job.is_some() || removed
    }

    fn list(&self) -> Vec<Arc<WpsJob>> {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        prune(&mut jobs);
        jobs.iter().rev().cloned().collect()
    }
}

/// Forgets expired finished executions, then the oldest finished ones over the limits.
fn prune(jobs: &mut Vec<Arc<WpsJob>>) {
    let now = SystemTime::now();
    jobs.retain(|job| {
        let state = job.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .1
            .is_none_or(|finished| now.duration_since(finished).unwrap_or_default() < KEEP)
    });
    while jobs.len() > MAX_KEPT
        || jobs.iter().map(|job| job.result_bytes()).sum::<usize>() > MAX_KEPT_RESULT_BYTES
    {
        let Some(index) = jobs.iter().position(|job| job.phase().finished()) else {
            break;
        };
        jobs.remove(index);
    }
}

fn status_location(online_resource: &str, id: &str) -> String {
    format!(
        "{online_resource}?service=WPS&version=1.0.0&request=GetExecutionStatus&executionId={id}"
    )
}

fn exception(code: &'static str, locator: &str, message: impl Into<String>) -> Response {
    wps_http_response(
        tastegeo_wps::WpsException {
            code,
            locator: Some(locator.to_owned()),
            message: message.into(),
        }
        .response(),
    )
}

/// The text of an `ows:ExceptionReport` (the reason a process failed).
fn exception_text(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    text.split_once("<ows:ExceptionText>")
        .and_then(|(_, rest)| rest.split_once("</ows:ExceptionText>"))
        .map_or_else(
            || "the process failed".to_owned(),
            |(message, _)| {
                message
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&quot;", "\"")
                    .replace("&amp;", "&")
            },
        )
}

/// The status document of `job` at `online_resource`.
fn status_response(job: &WpsJob, online_resource: &str) -> Response {
    let location = status_location(online_resource, &job.id);
    let response = match job.phase() {
        Phase::Accepted => tastegeo_wps::execution_status(
            &job.process,
            online_resource,
            &location,
            tastegeo_wps::ExecutionPhase::Accepted,
        ),
        Phase::Running(percent) => tastegeo_wps::execution_status(
            &job.process,
            online_resource,
            &location,
            tastegeo_wps::ExecutionPhase::Started { percent },
        ),
        Phase::Succeeded(body) => tastegeo_wps::WpsResponse {
            status: 200,
            content_type: "application/xml".into(),
            body: tastegeo_wps::with_status_location(&body, &location),
        },
        Phase::Failed(message) => failed(&job.process, online_resource, &location, message),
        Phase::Dismissed => failed(
            &job.process,
            online_resource,
            &location,
            "The execution was dismissed.".into(),
        ),
    };
    wps_http_response(response)
}

fn failed(
    process: &str,
    online_resource: &str,
    location: &str,
    message: String,
) -> tastegeo_wps::WpsResponse {
    tastegeo_wps::execution_failed(
        process,
        online_resource,
        location,
        &tastegeo_wps::WpsException {
            code: "NoApplicableCode",
            locator: None,
            message,
        },
    )
}

/// Runs `work`, which may wait for the shared folder, off the async workers.
async fn blocking<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce(&WpsJobs) -> Option<T> + Send + 'static,
) -> Option<T> {
    let jobs = state.wps_jobs.clone();
    tokio::task::spawn_blocking(move || work(&jobs))
        .await
        .ok()
        .flatten()
}

async fn find(state: &AppState, id: &str) -> Option<Arc<WpsJob>> {
    let id = id.to_owned();
    blocking(state, move |jobs| jobs.get(&id)).await
}

async fn stop(state: &AppState, id: &str) -> bool {
    let id = id.to_owned();
    blocking(state, move |jobs| jobs.dismiss(&id).then_some(()))
        .await
        .is_some()
}

/// Starts a stored execution and answers at once with its `statusLocation`.
pub(crate) async fn submit(
    state: &AppState,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: &HeaderMap,
    request: tastegeo_wps::WpsRequest,
    online_resource: String,
    limits: tastegeo_wps::WpsLimits,
    owner: Option<String>,
) -> Response {
    let tastegeo_wps::WpsRequest::Execute(execute) = &request else {
        return exception("OperationNotSupported", "request", "not an Execute request");
    };
    if let Err(error) = tastegeo_wps::check_stored(execute) {
        return wps_http_response(error.response());
    }
    let Some(job) = state.wps_jobs.start(execute.identifier.clone(), owner) else {
        return exception(
            "ServerBusy",
            "storeExecuteResponse",
            "too many executions are waiting; try again later",
        );
    };
    let recording = job.clone();
    if blocking(state, move |jobs| match jobs.shared.get() {
        Some(shared) => shared.publish(&recording),
        None => Some(()),
    })
    .await
    .is_none()
    {
        state.wps_jobs.forget(&job.id);
        return exception(
            "NoApplicableCode",
            "storeExecuteResponse",
            "the execution could not be recorded in the shared folder; try again later",
        );
    }
    let accepted = status_response(&job, &online_resource);
    let (running, state, headers) = (job.clone(), state.clone(), headers.clone());
    let task = tokio::spawn(async move {
        let jobs = state.clone();
        run(
            state,
            client_ip,
            headers,
            request,
            online_resource,
            limits,
            running.clone(),
        )
        .await;
        blocking(&jobs, move |jobs| {
            let shared = jobs.shared.get()?;
            // Tried again at the next check when the folder does not answer.
            let _ = shared.publish(&running);
            shared.sweep();
            Some(())
        })
        .await;
    });
    *job.task.lock().unwrap_or_else(PoisonError::into_inner) = Some(task.abort_handle());
    accepted
}

/// Runs a stored execution: waits for a slot, reads the referenced layers as the caller, then runs
/// the process off the async workers.
async fn run(
    state: AppState,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: HeaderMap,
    request: tastegeo_wps::WpsRequest,
    online_resource: String,
    limits: tastegeo_wps::WpsLimits,
    job: Arc<WpsJob>,
) {
    let Ok(_slot) = state.wps_jobs.slots.clone().acquire_owned().await else {
        return;
    };
    if job.phase().finished() {
        return;
    }
    job.set(Phase::Running(5));
    // gs:Download reads the layer through the WFS and keeps the file for GetExecutionResult.
    if let tastegeo_wps::WpsRequest::Execute(execute) = &request
        && execute.identifier == tastegeo_wps::DOWNLOAD_PROCESS
    {
        job.set(Phase::Running(20));
        match super::wps_download::run_download(&state, client_ip, &headers, execute).await {
            Ok(result) => {
                let extension = result
                    .filename
                    .rsplit_once('.')
                    .map_or("bin", |(_, extension)| extension)
                    .to_owned();
                let href = format!(
                    "{online_resource}?service=WPS&version=1.0.0&request=GetExecutionResult&executionId={}&outputId=result.{extension}&mimetype={}",
                    job.id,
                    form_urlencoded::byte_serialize(result.content_type.as_bytes())
                        .collect::<String>()
                );
                let document = tastegeo_wps::download_document(
                    &online_resource,
                    tastegeo_wps::DownloadFile::Reference {
                        mime_type: &result.content_type,
                        href: &href,
                    },
                    None,
                );
                *job.file.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(result));
                job.set(Phase::Succeeded(Arc::new(document.body)));
            }
            Err(super::wps_download::DownloadFailure::Status(status)) => {
                job.set(Phase::Failed(format!(
                    "the layer may not be read ({status})"
                )));
            }
            Err(super::wps_download::DownloadFailure::Exception(exception)) => {
                job.set(Phase::Failed(exception.message));
            }
        }
        return;
    }
    let references = match tastegeo_wps::layer_references(&request) {
        Ok(references) => references,
        Err(error) => return job.set(Phase::Failed(error.message)),
    };
    let mut features = tastegeo_wps::FeatureInputs::default();
    let count = references.len().max(1);
    for (index, reference) in references.iter().enumerate() {
        let body = match wps_layer_features(&state, client_ip, &headers, reference).await {
            Ok(body) => body,
            Err(response) => {
                let status = response.status();
                let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
                    .await
                    .unwrap_or_default();
                let message = if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
                {
                    format!("{} may not be read", reference.type_name)
                } else {
                    exception_text(&body)
                };
                return job.set(Phase::Failed(message));
            }
        };
        let geometry_limits = tastegeo_geometry::GeometryLimits {
            max_input_bytes: state.limits.max_output_bytes,
            ..tastegeo_geometry::GeometryLimits::default()
        };
        if let Err(error) = features.insert_geojson(reference, &body, geometry_limits) {
            return job.set(Phase::Failed(error.message));
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "at most 55 percent: (index + 1) / count is at most 1"
        )]
        let percent = 5 + (50 * (index + 1) / count) as u8;
        job.set(Phase::Running(percent));
    }
    job.set(Phase::Running(60));
    let response = tokio::task::spawn_blocking(move || {
        tastegeo_wps::handle_with_features(&request, &online_resource, &limits, &features)
    })
    .await;
    job.set(match response {
        Ok(response) if response.status == 200 => Phase::Succeeded(Arc::new(response.body)),
        Ok(response) => Phase::Failed(exception_text(&response.body)),
        Err(_) => Phase::Failed("the process stopped unexpectedly".into()),
    });
}

/// `GetExecutionStatus` over WPS: only the execution's owner sees it.
pub(crate) async fn status(
    state: &AppState,
    owner: Option<&str>,
    id: &str,
    online_resource: &str,
) -> Response {
    match find(state, id).await {
        Some(job) if job.owner.as_deref() == owner => status_response(&job, online_resource),
        _ => exception(
            "InvalidParameterValue",
            "executionId",
            format!("no execution {id}"),
        ),
    }
}

/// `GetExecutionResult` over WPS: the file a stored `gs:Download` produced, for its owner.
pub(crate) async fn result(state: &AppState, owner: Option<&str>, id: &str) -> Response {
    let file = find(state, id)
        .await
        .filter(|job| job.owner.as_deref() == owner)
        .and_then(|job| {
            job.file
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        });
    match file {
        Some(file) => super::wps_download::file_response(&file),
        None => exception(
            "InvalidParameterValue",
            "executionId",
            format!("no result for execution {id}"),
        ),
    }
}

/// `Dismiss` over WPS: the owner stops the execution; it answers with the dismissed status.
pub(crate) async fn dismiss(
    state: &AppState,
    owner: Option<&str>,
    id: &str,
    online_resource: &str,
) -> Response {
    match find(state, id).await {
        Some(job) if job.owner.as_deref() == owner => {
            stop(state, id).await;
            job.set(Phase::Dismissed);
            status_response(&job, online_resource)
        }
        _ => exception(
            "InvalidParameterValue",
            "executionId",
            format!("no execution {id}"),
        ),
    }
}

fn timestamp(time: SystemTime) -> String {
    chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub(crate) async fn rest_executions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let principal = match authorize_rest_collection(&state, &headers, Action::Read, REST_COLLECTION)
    {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Read, denial),
    };
    let online_resource = super::wps_online_resource(&state, &headers);
    let here = state.wps_jobs.list();
    let mut executions = here
        .iter()
        .map(|job| {
            let (phase, finished) = job
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            serde_json::json!({
                "id": job.id,
                "process": job.process,
                "owner": job.owner,
                "status": phase.name(),
                "percent": phase.percent(),
                "message": match &phase {
                    Phase::Failed(message) => Some(message.clone()),
                    _ => None,
                },
                "created": timestamp(job.created),
                "finished": finished.map(timestamp),
                "statusLocation": status_location(&online_resource, &job.id),
            })
        })
        .collect::<Vec<_>>();
    let elsewhere = blocking(&state, |jobs| Some(jobs.shared.get()?.records())).await;
    if let Some(records) = elsewhere {
        let time = |value: u64| timestamp(SystemTime::UNIX_EPOCH + Duration::from_millis(value));
        executions.extend(
            records
                .iter()
                .filter(|record| !here.iter().any(|job| job.id == record.id))
                .map(|record| {
                    serde_json::json!({
                        "id": record.id,
                        "process": record.process,
                        "owner": record.owner,
                        "status": record.status,
                        "percent": record.percent,
                        "message": record.message,
                        "created": time(record.created),
                        "finished": record.finished.map(time),
                        "statusLocation": status_location(&online_resource, &record.id),
                    })
                }),
        );
        // RFC 3339 times of one zone sort as text.
        executions.sort_by(|left, right| right["created"].as_str().cmp(&left["created"].as_str()));
    }
    emit_rest_success(&state, &headers, &principal, Action::Read, "wps-executions");
    bounded_json(
        &serde_json::json!({ "executions": executions }),
        state.limits.max_output_bytes,
    )
}

pub(crate) async fn rest_execution(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let principal = match authorize_rest_collection(&state, &headers, Action::Read, REST_COLLECTION)
    {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Read, denial),
    };
    let Some(job) = find(&state, &id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    emit_rest_success(&state, &headers, &principal, Action::Read, "wps-execution");
    status_response(&job, &super::wps_online_resource(&state, &headers))
}

pub(crate) async fn rest_dismiss_execution(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let principal =
        match authorize_rest_collection(&state, &headers, Action::Write, REST_COLLECTION) {
            Ok(principal) => principal,
            Err(denial) => return rest_denial(&state, &headers, Action::Write, denial),
        };
    if !stop(&state, &id).await {
        return StatusCode::NOT_FOUND.into_response();
    }
    emit_rest_success(&state, &headers, &principal, Action::Write, "wps-dismiss");
    StatusCode::OK.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(root: &std::path::Path, node: &str) -> WpsJobs {
        let nodes = root.join("nodes");
        std::fs::create_dir_all(&nodes).unwrap();
        std::fs::write(
            nodes.join(format!("{node}.json")),
            serde_json::json!({ "node": node, "checked": now_millis() / 1000 }).to_string(),
        )
        .unwrap();
        let jobs = WpsJobs::default();
        jobs.share(root.join("wps"), nodes, node.to_owned());
        jobs
    }

    #[test]
    fn servers_of_a_cluster_answer_for_each_others_executions() {
        let root = tempfile::tempdir().unwrap();
        let (a, b) = (member(root.path(), "a"), member(root.path(), "b"));
        let publish = |job: &WpsJob| a.shared.get().unwrap().publish(job).unwrap();
        let job = a.start("JTS:area".into(), Some("kim".into())).unwrap();
        publish(&job);
        let seen = b.get(&job.id).unwrap();
        assert_eq!(seen.phase().name(), "accepted");
        assert_eq!(seen.owner.as_deref(), Some("kim"));

        *job.file.lock().unwrap() = Some(Arc::new(super::super::wps_download::DownloadResult {
            bytes: b"rows".to_vec(),
            content_type: "text/csv".into(),
            filename: "도로.csv".into(),
        }));
        job.set(Phase::Succeeded(Arc::new(b"<done/>".to_vec())));
        a.exchange();
        let seen = b.get(&job.id).unwrap();
        assert!(matches!(seen.phase(), Phase::Succeeded(body) if *body == b"<done/>"));
        let file = seen.file.lock().unwrap().clone().unwrap();
        assert_eq!(
            (file.bytes.as_slice(), file.filename.as_str()),
            (b"rows".as_slice(), "도로.csv")
        );

        // Dismissed on the other server: stopped and forgotten here at the next check.
        let running = a.start("JTS:area".into(), None).unwrap();
        publish(&running);
        assert!(b.dismiss(&running.id));
        running.set(Phase::Running(5));
        a.exchange();
        assert_eq!(running.phase().name(), "dismissed");
        assert!(a.get(&running.id).is_none() && b.get(&running.id).is_none());

        // The server that ran it is gone: without a word, then after a restart.
        let lost = a.start("JTS:area".into(), None).unwrap();
        publish(&lost);
        std::fs::remove_file(root.path().join("nodes/a.json")).unwrap();
        assert_eq!(b.get(&lost.id).unwrap().phase().name(), "failed");
        let a = member(root.path(), "a");
        assert_eq!(a.get(&lost.id).unwrap().phase().name(), "failed");
        assert_eq!(b.shared.get().unwrap().records().len(), 2);

        for id in ["", "../nodes/b", "c:x", &"a".repeat(65)] {
            assert!(b.get(id).is_none() && !b.dismiss(id));
        }
    }
}
