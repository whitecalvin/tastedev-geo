//! TASTEGEO Windows 서비스 호스트.
//!
//! `tastegeo-service.exe __windows-service <절대 경로 spec.json>` 으로 SCM 이 부르면 spec 의 프로그램을 자식 프로세스로
//! 띄우고, 멈춤 · 끄기 요청에 자식을 끝낸다. 서버(`tastegeo-server.exe`)와 관리자 웹(`node.exe admin\server.js`) 두 서비스가
//! 같은 호스트를 쓴다(packaging/windows/register-packaged-services.ps1 이 spec 을 쓴다). TASTEMAIL 의
//! `windows_service_host.rs` 와 같은 계약이다.

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

const SERVICE_ARGUMENT: &str = "__windows-service";

fn application_environment(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    [
        "GEOSERVER_",
        "TASTEGEO_",
        "POSTGIS_",
        "NEXT_PUBLIC_",
        "KC_",
        "PG",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || matches!(
            name.as_str(),
            "DATABASE_URL" | "NODE_ENV" | "NODE_OPTIONS" | "PORT" | "HOSTNAME"
        )
}

fn configure_child_environment(
    command: &mut std::process::Command,
    entries: Vec<(String, String)>,
) {
    // Keep Windows infrastructure (PATH/SystemRoot), but only the service's own
    // environment file may select product data, databases and authentication.
    for (name, _) in std::env::vars_os() {
        if application_environment(&name) {
            command.env_remove(name);
        }
    }
    command.envs(entries);
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WindowsServiceSpec {
    service_name: String,
    program: PathBuf,
    #[serde(default)]
    arguments: Vec<String>,
    working_directory: PathBuf,
    environment_file: Option<PathBuf>,
    stdout_log: PathBuf,
    stderr_log: PathBuf,
}

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let first = arguments.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("tastegeo-service {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if first.as_deref() != Some(std::ffi::OsStr::new(SERVICE_ARGUMENT)) {
        eprintln!(
            "tastegeo-service 는 Windows 서비스 관리자가 부르는 호스트입니다: tastegeo-service {SERVICE_ARGUMENT} <spec.json>"
        );
        std::process::exit(2);
    }
    let result = arguments
        .next()
        .ok_or_else(|| {
            "Windows service mode requires an absolute service specification path".into()
        })
        .and_then(|path| {
            if arguments.next().is_some() {
                return Err("Windows service mode accepts exactly one specification path".into());
            }
            load_spec(Path::new(&path))
        })
        .and_then(host::run);
    if let Err(error) = result {
        eprintln!("tastegeo-service: {error}");
        std::process::exit(1);
    }
}

fn load_spec(path: &Path) -> Result<WindowsServiceSpec, Box<dyn Error>> {
    if !path.is_absolute() || !path.is_file() {
        return Err("Windows service specification must be an existing absolute file".into());
    }
    let spec: WindowsServiceSpec = serde_json::from_slice(&fs::read(path)?)?;
    validate_spec(&spec)?;
    Ok(spec)
}

fn validate_spec(spec: &WindowsServiceSpec) -> Result<(), Box<dyn Error>> {
    if spec.service_name.is_empty()
        || spec.service_name.len() > 256
        || !spec
            .service_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        return Err("Windows service name is invalid".into());
    }
    require_absolute_file(&spec.program, "service program")?;
    if !spec.working_directory.is_absolute() || !spec.working_directory.is_dir() {
        return Err("service working directory must be an existing absolute directory".into());
    }
    if spec.arguments.len() > 64 || spec.arguments.iter().any(|value| value.len() > 4096) {
        return Err("service arguments exceed the bounded contract".into());
    }
    if let Some(path) = &spec.environment_file {
        require_absolute_file(path, "service environment file")?;
    }
    require_absolute_parent(&spec.stdout_log, "service stdout log")?;
    require_absolute_parent(&spec.stderr_log, "service stderr log")?;
    Ok(())
}

fn require_absolute_file(path: &Path, label: &str) -> Result<(), Box<dyn Error>> {
    if !path.is_absolute() || !path.is_file() {
        return Err(format!("{label} must be an existing absolute file").into());
    }
    Ok(())
}

fn require_absolute_parent(path: &Path, label: &str) -> Result<(), Box<dyn Error>> {
    if !path.is_absolute() || path.parent().is_none_or(|parent| !parent.is_dir()) {
        return Err(format!("{label} must have an existing absolute parent directory").into());
    }
    Ok(())
}

/// `KEY=VALUE` 한 줄씩. 빈 줄과 `#` 줄은 건너뛰고, 값의 바깥 따옴표 한 쌍은 벗긴다. 이름은 영문 · 숫자 · `_` 만.
fn parse_environment_file(text: &str) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let mut entries = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("environment file line {} has no '='", index + 1))?;
        let name = name.trim();
        if name.is_empty()
            || name.starts_with(|first: char| first.is_ascii_digit())
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err(format!("environment file line {} has an invalid name", index + 1).into());
        }
        let value = value.trim();
        let value = ['"', '\'']
            .iter()
            .find_map(|quote| {
                value
                    .strip_prefix(*quote)
                    .and_then(|rest| rest.strip_suffix(*quote))
            })
            .unwrap_or(value);
        entries.push((name.to_owned(), value.to_owned()));
    }
    Ok(entries)
}

#[cfg(windows)]
mod host {
    use std::{
        error::Error,
        ffi::OsString,
        fs::{self, OpenOptions},
        io::Write,
        os::windows::process::CommandExt,
        path::Path,
        process::{Child, Command, Stdio},
        sync::{OnceLock, mpsc},
        time::{Duration, Instant},
    };

    use windows_service::{
        define_windows_service,
        service::{
            ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
            ServiceType,
        },
        service_control_handler::{self, ServiceControlHandlerResult},
        service_dispatcher,
    };

    use super::{WindowsServiceSpec, configure_child_environment, parse_environment_file};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    /// The longest a server takes: 60 seconds of delay, then 35 for the last requests.
    const STOP_LIMIT: Duration = Duration::from_secs(100);
    const SERVICE_TYPE: ServiceType = ServiceType::OWN_PROCESS;
    static SERVICE_SPEC: OnceLock<WindowsServiceSpec> = OnceLock::new();

    pub fn run(spec: WindowsServiceSpec) -> Result<(), Box<dyn Error>> {
        let service_name = spec.service_name.clone();
        SERVICE_SPEC
            .set(spec)
            .map_err(|_| "Windows service specification was already initialized")?;
        service_dispatcher::start(service_name, ffi_service_main)?;
        Ok(())
    }

    define_windows_service!(ffi_service_main, service_main);

    fn service_main(_arguments: Vec<OsString>) {
        if let Err(error) = run_service()
            && let Some(spec) = SERVICE_SPEC.get()
        {
            let _ = append_service_error(&spec.stderr_log, &error.to_string());
        }
    }

    fn run_service() -> Result<(), Box<dyn Error>> {
        let spec = SERVICE_SPEC
            .get()
            .ok_or("Windows service specification is unavailable")?;
        let (shutdown_tx, shutdown_rx) = mpsc::channel();
        let event_handler = move |event| match event {
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            ServiceControl::Stop | ServiceControl::Shutdown => {
                let _ = shutdown_tx.send(());
                ServiceControlHandlerResult::NoError
            }
            _ => ServiceControlHandlerResult::NotImplemented,
        };
        let status_handle = service_control_handler::register(&spec.service_name, event_handler)?;
        status_handle.set_service_status(service_status(
            ServiceState::StartPending,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            1,
            Duration::from_secs(30),
        ))?;

        let stdout = open_log(&spec.stdout_log)?;
        let stderr = open_log(&spec.stderr_log)?;
        let mut command = Command::new(&spec.program);
        command
            .args(&spec.arguments)
            .current_dir(&spec.working_directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .creation_flags(CREATE_NO_WINDOW);
        let entries = spec.environment_file.as_ref().map_or_else(
            || Ok(Vec::new()),
            |path| parse_environment_file(&fs::read_to_string(path)?),
        )?;
        configure_child_environment(&mut command, entries);
        // The server finishes its requests and stops when this host closes its standard input.
        command.env("TASTEGEO_STOP_ON_STDIN_CLOSE", "true");
        let mut child = command.spawn()?;
        status_handle.set_service_status(service_status(
            ServiceState::Running,
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            ServiceExitCode::Win32(0),
            0,
            Duration::default(),
        ))?;

        loop {
            if let Some(exit_status) = child.try_wait()? {
                let exit_code = exit_status
                    .code()
                    .and_then(|code| u32::try_from(code).ok())
                    .filter(|code| *code != 0)
                    .unwrap_or(1);
                status_handle.set_service_status(service_status(
                    ServiceState::Stopped,
                    ServiceControlAccept::empty(),
                    ServiceExitCode::ServiceSpecific(exit_code),
                    0,
                    Duration::default(),
                ))?;
                return Err(format!(
                    "managed process exited before a service stop request with status {exit_status}"
                )
                .into());
            }
            match shutdown_rx.recv_timeout(Duration::from_millis(250)) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }

        status_handle.set_service_status(service_status(
            ServiceState::StopPending,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            1,
            STOP_LIMIT + Duration::from_secs(5),
        ))?;
        stop_child(&mut child, &spec.program)?;
        let _ = child.wait()?;
        status_handle.set_service_status(service_status(
            ServiceState::Stopped,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            0,
            Duration::default(),
        ))?;
        Ok(())
    }

    /// Asks the server to stop and waits for it. The console's `node.exe` does not watch its
    /// standard input, so it is ended at once as before.
    fn stop_child(child: &mut Child, program: &Path) -> std::io::Result<()> {
        drop(child.stdin.take());
        let graceful = program
            .file_stem()
            .is_some_and(|name| name.eq_ignore_ascii_case("tastegeo-server"));
        let started = Instant::now();
        while graceful && started.elapsed() < STOP_LIMIT {
            if child.try_wait()?.is_some() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if child.try_wait()?.is_none() {
            child.kill()?;
        }
        Ok(())
    }

    fn service_status(
        current_state: ServiceState,
        controls_accepted: ServiceControlAccept,
        exit_code: ServiceExitCode,
        checkpoint: u32,
        wait_hint: Duration,
    ) -> ServiceStatus {
        ServiceStatus {
            service_type: SERVICE_TYPE,
            current_state,
            controls_accepted,
            exit_code,
            checkpoint,
            wait_hint,
            process_id: None,
        }
    }

    fn open_log(path: &Path) -> Result<fs::File, Box<dyn Error>> {
        Ok(OpenOptions::new().create(true).append(true).open(path)?)
    }

    fn append_service_error(path: &Path, message: &str) -> Result<(), Box<dyn Error>> {
        let mut log = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(log, "Windows service host error: {message}")?;
        Ok(())
    }
}

#[cfg(not(windows))]
mod host {
    use std::error::Error;

    use super::WindowsServiceSpec;

    // 리눅스 · macOS 는 systemd · launchd 가 직접 프로세스를 띄운다. 이 호스트는 Windows 설치본에만 들어간다.
    pub fn run(_spec: WindowsServiceSpec) -> Result<(), Box<dyn Error>> {
        Err("tastegeo-service runs only under the Windows service control manager".into())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        WindowsServiceSpec, application_environment, configure_child_environment,
        parse_environment_file, validate_spec,
    };
    use std::{fs, path::PathBuf};
    use tempfile::tempdir;

    #[test]
    fn product_environment_is_removed_without_removing_windows_infrastructure() {
        for name in [
            "GEOSERVER_DATA_DIR",
            "geoserver_rs_config_file",
            "POSTGIS_URL",
            "TASTEGEO_OIDC_ISSUER",
            "PGPASSWORD",
            "NEXT_PUBLIC_SITE_URL",
            "NODE_OPTIONS",
        ] {
            assert!(application_environment(std::ffi::OsStr::new(name)));
        }
        for name in ["PATH", "SystemRoot", "ProgramData", "TEMP", "USERPROFILE"] {
            assert!(!application_environment(std::ffi::OsStr::new(name)));
        }
    }

    #[test]
    fn explicit_service_environment_is_applied_after_inherited_removals() {
        let mut command = std::process::Command::new("unused.exe");
        configure_child_environment(
            &mut command,
            vec![("GEOSERVER_DATA_DIR".to_owned(), "owned-data".to_owned())],
        );
        let found = command
            .get_envs()
            .find(|(name, _)| *name == "GEOSERVER_DATA_DIR");
        assert_eq!(
            found.map(|(_, value)| value),
            Some(Some(std::ffi::OsStr::new("owned-data")))
        );
        for (name, value) in command.get_envs() {
            if name != "GEOSERVER_DATA_DIR" && application_environment(name) {
                assert!(value.is_none());
            }
        }
    }

    #[test]
    fn accepts_existing_absolute_service_paths() {
        let directory = tempdir().expect("temporary directory");
        let program = directory.path().join("node.exe");
        let environment = directory.path().join("admin.env");
        fs::write(&program, b"program").expect("program fixture");
        fs::write(&environment, b"PORT=6740\n").expect("environment fixture");
        let spec = WindowsServiceSpec {
            service_name: "tastegeo_admin_0.1.4".to_owned(),
            program,
            arguments: vec!["server.js".to_owned()],
            working_directory: directory.path().to_path_buf(),
            environment_file: Some(environment),
            stdout_log: directory.path().join("stdout.log"),
            stderr_log: directory.path().join("stderr.log"),
        };
        validate_spec(&spec).expect("valid service specification");
    }

    #[test]
    fn rejects_relative_or_unsafe_service_contracts() {
        let directory = tempdir().expect("temporary directory");
        let program = directory.path().join("tastegeo-server.exe");
        fs::write(&program, b"program").expect("program fixture");
        let mut spec = WindowsServiceSpec {
            service_name: "unsafe service".to_owned(),
            program,
            arguments: Vec::new(),
            working_directory: directory.path().to_path_buf(),
            environment_file: None,
            stdout_log: directory.path().join("stdout.log"),
            stderr_log: directory.path().join("stderr.log"),
        };
        assert!(validate_spec(&spec).is_err());
        spec.service_name = "tastegeo_server_0.1.4".to_owned();
        spec.stdout_log = PathBuf::from("relative.log");
        assert!(validate_spec(&spec).is_err());
    }

    #[test]
    fn parses_environment_files_like_the_installer_writes_them() {
        let entries = parse_environment_file(
            "# TASTEGEO admin\n\nHOSTNAME=127.0.0.1\nPORT = 6740\nTASTEGEO_ADMIN_DISPLAY_NAME=\"TASTEGEO 운영자\"\nexport A_B='x=y'\n",
        )
        .expect("valid environment file");
        assert_eq!(
            entries,
            vec![
                ("HOSTNAME".to_owned(), "127.0.0.1".to_owned()),
                ("PORT".to_owned(), "6740".to_owned()),
                (
                    "TASTEGEO_ADMIN_DISPLAY_NAME".to_owned(),
                    "TASTEGEO 운영자".to_owned()
                ),
                ("A_B".to_owned(), "x=y".to_owned()),
            ]
        );
        assert!(parse_environment_file("NO_EQUALS\n").is_err());
        assert!(parse_environment_file("1BAD=x\n").is_err());
        assert!(parse_environment_file("BAD-NAME=x\n").is_err());
    }
}
