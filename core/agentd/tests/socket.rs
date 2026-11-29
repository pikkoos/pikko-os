use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn(socket: &std::path::Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_agentd"))
        .arg("--socket")
        .arg(socket)
        .arg("--fake-system")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn wait_for(socket: &std::path::Path) {
    let end = Instant::now() + Duration::from_secs(10);
    while UnixStream::connect(socket).is_err() {
        assert!(Instant::now() < end, "daemon did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn an_existing_parent_folder_keeps_its_permissions() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let socket = dir.path().join("agentd.sock");
    let _d = Guard(spawn(&socket));
    wait_for(&socket);
    let mode = std::fs::metadata(dir.path()).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o755);
    let sock_mode = std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777;
    assert_eq!(sock_mode, 0o600);
}

#[test]
fn a_folder_the_daemon_creates_is_private() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("run").join("agentd.sock");
    let _d = Guard(spawn(&socket));
    wait_for(&socket);
    let mode = std::fs::metadata(dir.path().join("run")).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
}

#[test]
fn a_second_daemon_does_not_steal_a_live_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("run").join("agentd.sock");
    let _first = Guard(spawn(&socket));
    wait_for(&socket);

    let second = spawn(&socket);
    let out = second.wait_with_output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("already running"), "{err}");
    // The first daemon still answers.
    assert!(UnixStream::connect(&socket).is_ok());
}

#[test]
fn a_stale_socket_file_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("run").join("agentd.sock");
    {
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        let _l = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    } // dropped: the file stays but nobody listens
    assert!(socket.exists());
    let _d = Guard(spawn(&socket));
    wait_for(&socket);
}

fn spawn_with(socket: &std::path::Path, extra: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_agentd"))
        .arg("--socket")
        .arg(socket)
        .args(extra)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// One connection: send a line, read lines back.
struct Conn {
    write: UnixStream,
    read: std::io::BufReader<UnixStream>,
}

impl Conn {
    fn open(socket: &std::path::Path) -> Conn {
        let write = UnixStream::connect(socket).unwrap();
        write.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let read = std::io::BufReader::new(write.try_clone().unwrap());
        Conn { write, read }
    }
    fn send(&mut self, line: &str) {
        use std::io::Write;
        self.write.write_all(format!("{line}\n").as_bytes()).unwrap();
    }
    fn line(&mut self) -> serde_json::Value {
        use std::io::BufRead;
        let mut s = String::new();
        self.read.read_line(&mut s).unwrap();
        serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s:?}"))
    }
}

#[cfg(debug_assertions)]
#[test]
fn socket_streams_working_lines() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agentd.sock");
    let _d = Guard(spawn_with(&socket, &["--fake-system", "--fake-cloud"]));
    wait_for(&socket);
    let mut c = Conn::open(&socket);

    c.send(r#"{"type":"ask","text":"make 3 slides about my bakery","stream":true}"#);
    use pikko_agent::ipc::{Response, Where};
    let as_response = |v: serde_json::Value| serde_json::from_value::<Response>(v).unwrap();
    assert_eq!(as_response(c.line()), Response::Working { place: None });
    assert_eq!(as_response(c.line()), Response::Working { place: Some(Where::Cloud) });
    let done = c.line();
    assert_eq!(done["type"], "done", "{done}");
    assert_eq!(done["data"]["message"], "(pretend cloud reply)");
    assert_eq!(done["data"]["where"], "cloud");

    // A 0.3.0 client (no stream field) gets exactly one line, as before.
    c.send(r#"{"type":"ask","text":"make 3 slides about my bakery"}"#);
    let only = c.line();
    assert_eq!(only["type"], "done", "{only}");
    // The next reply on the same connection is the answer to the next request.
    c.send(r#"{"type":"ask","text":"brightness up"}"#);
    let next = c.line();
    assert_eq!(next["type"], "done", "{next}");
    assert_eq!(next["data"]["where"], "device");
    assert!(next["data"]["change_id"].is_string(), "{next}");
    assert!(next["data"]["message"].as_str().unwrap().contains("brightness"), "{next}");
}

#[test]
fn undo_by_change_id_over_the_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agentd.sock");
    let _d = Guard(spawn(&socket));
    wait_for(&socket);
    let mut c = Conn::open(&socket);

    c.send(r#"{"type":"ask","text":"free up space"}"#);
    let ask = c.line();
    assert_eq!(ask["type"], "needs_approval", "{ask}");
    assert!(ask["data"]["approve_label"].as_str().unwrap().starts_with("Free up "), "{ask}");
    let id = ask["data"]["id"].as_str().unwrap().to_string();
    c.send(&format!(r#"{{"type":"approve","id":"{id}"}}"#));
    let done = c.line();
    let change = done["data"]["change_id"].as_str().expect("change id").to_string();

    c.send(&format!(r#"{{"type":"undo","change_id":"{}"}}"#, uuid_like_other(&change)));
    let unknown = c.line();
    assert_eq!(unknown, serde_json::json!({"type":"error","data":{"message":"That change can't be put back any more."}}));

    c.send(&format!(r#"{{"type":"undo","change_id":"{change}"}}"#));
    let back = c.line();
    assert_eq!(back["type"], "done", "{back}");
    c.send(&format!(r#"{{"type":"undo","change_id":"{change}"}}"#));
    assert_eq!(c.line(), serde_json::json!({"type":"error","data":{"message":"That was already put back."}}));
}

/// A different, well-formed id.
fn uuid_like_other(id: &str) -> String {
    let last = if id.ends_with('0') { '1' } else { '0' };
    format!("{}{last}", &id[..id.len() - 1])
}

#[test]
fn fake_cloud_needs_the_fake_system() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("agentd.sock");
    let out = spawn_with(&socket, &["--fake-cloud"]).wait_with_output().unwrap();
    assert!(!out.status.success());
}
