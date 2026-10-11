//! Stored WPS executions (`storeExecuteResponse="true"`): the process runs in the background and
//! the caller asks its `statusLocation` (`request=GetExecutionStatus&executionId=…`) until it has
//! finished, or stops it (`request=Dismiss`). Executions are kept in memory — a restart forgets
//! them — and only their owner sees them over WPS; administrators list and stop them over REST:
//!
//!   GET    /rest/wps/executions[.json]   every kept execution (newest first)
//!   GET    /rest/wps/executions/{id}     its status document (the result once it has finished)
//!   DELETE /rest/wps/executions/{id}     stops and forgets it

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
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
const REST_COLLECTION: &str = "wps";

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

pub(crate) struct WpsJobs {
    next: AtomicU64,
    jobs: Mutex<Vec<Arc<WpsJob>>>,
    slots: Arc<Semaphore>,
}

impl Default for WpsJobs {
    fn default() -> Self {
        Self {
            next: AtomicU64::new(1),
            jobs: Mutex::new(Vec::new()),
            slots: Arc::new(Semaphore::new(MAX_RUNNING)),
        }
    }
}

impl WpsJobs {
    fn start(&self, process: String, owner: Option<String>) -> Option<Arc<WpsJob>> {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        prune(&mut jobs);
        if jobs.iter().filter(|job| !job.phase().finished()).count() >= MAX_ACTIVE {
            return None;
        }
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let salt = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.subsec_nanos());
        let job = Arc::new(WpsJob {
            id: format!("{number:x}-{salt:08x}"),
            process,
            owner,
            created: SystemTime::now(),
            state: Mutex::new((Phase::Accepted, None)),
            task: Mutex::new(None),
            file: Mutex::new(None),
        });
        jobs.push(job.clone());
        Some(job)
    }

    fn get(&self, id: &str) -> Option<Arc<WpsJob>> {
        self.jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|job| job.id == id)
            .cloned()
    }

    /// Stops the execution and forgets it.
    fn dismiss(&self, id: &str) -> bool {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(index) = jobs.iter().position(|job| job.id == id) else {
            return false;
        };
        let job = jobs.remove(index);
        job.set(Phase::Dismissed);
        if let Some(task) = job
            .task
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            task.abort();
        }
        true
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

/// Starts a stored execution and answers at once with its `statusLocation`.
pub(crate) fn submit(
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
    let accepted = status_response(&job, &online_resource);
    let task = tokio::spawn(run(
        state.clone(),
        client_ip,
        headers.clone(),
        request,
        online_resource,
        limits,
        job.clone(),
    ));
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
pub(crate) fn status(
    state: &AppState,
    owner: Option<&str>,
    id: &str,
    online_resource: &str,
) -> Response {
    match state.wps_jobs.get(id) {
        Some(job) if job.owner.as_deref() == owner => status_response(&job, online_resource),
        _ => exception(
            "InvalidParameterValue",
            "executionId",
            format!("no execution {id}"),
        ),
    }
}

/// `GetExecutionResult` over WPS: the file a stored `gs:Download` produced, for its owner.
pub(crate) fn result(state: &AppState, owner: Option<&str>, id: &str) -> Response {
    let file = state
        .wps_jobs
        .get(id)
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
pub(crate) fn dismiss(
    state: &AppState,
    owner: Option<&str>,
    id: &str,
    online_resource: &str,
) -> Response {
    match state.wps_jobs.get(id) {
        Some(job) if job.owner.as_deref() == owner => {
            state.wps_jobs.dismiss(id);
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
    let executions = state
        .wps_jobs
        .list()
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
                "percent": match phase {
                    Phase::Accepted => 0,
                    Phase::Running(percent) => percent,
                    Phase::Succeeded(_) | Phase::Failed(_) | Phase::Dismissed => 100,
                },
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
    let Some(job) = state.wps_jobs.get(&id) else {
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
    if !state.wps_jobs.dismiss(&id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    emit_rest_success(&state, &headers, &principal, Action::Write, "wps-dismiss");
    StatusCode::OK.into_response()
}
