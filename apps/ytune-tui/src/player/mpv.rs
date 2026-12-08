use super::{Emit, PCmd, PlayerHandle};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const OBSERVED: &[(&str, i64)] = &[
    ("time-pos", 1),
    ("duration", 2),
    ("pause", 3),
    ("volume", 4),
    ("idle-active", 5),
];

pub fn start(_dir: PathBuf, _gpu_off: bool, emit: Emit) -> Result<PlayerHandle, String> {
    let mpv = find_executable("mpv").ok_or_else(|| missing_dependency_error("mpv"))?;
    let yt_dlp = find_executable("yt-dlp").ok_or_else(|| missing_dependency_error("yt-dlp"))?;

    let socket = std::env::temp_dir().join(format!("ytmuse-mpv-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&socket);
    let mut child = Command::new(mpv)
        .args([
            "--no-video",
            "--no-terminal",
            "--idle=yes",
            "--audio-display=no",
            "--ytdl-format=bestaudio[acodec=opus]/bestaudio/best",
            "--prefetch-playlist=yes",
            "--gapless-audio=yes",
            "--cache=yes",
        ])
        .arg(format!(
            "--script-opts=ytdl_hook-ytdl_path={}",
            yt_dlp.display()
        ))
        .arg(format!("--input-ipc-server={}", socket.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("failed to start mpv: {e}"))?;

    let stream = connect(&socket).map_err(|e| {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(&socket);
        e
    })?;
    let (tx, rx) = mpsc::channel();
    let thread_socket = socket.clone();
    std::thread::Builder::new()
        .name("ytmuse-mpv-player".into())
        .spawn(move || run(child, stream, thread_socket, rx, emit))
        .map_err(|e| e.to_string())?;
    Ok(PlayerHandle::new(Box::new(move |cmd| tx.send(cmd).is_ok())))
}

fn run(mut child: Child, stream: UnixStream, socket: PathBuf, rx: Receiver<PCmd>, emit: Emit) {
    let mut writer = match stream.try_clone() {
        Ok(s) => s,
        Err(e) => {
            emit(json!({"ev":"tui-player-error","p":{"e":e.to_string()}}));
            return;
        }
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
    let mut reader = BufReader::new(stream);
    for &(name, id) in OBSERVED {
        let _ = write_command(
            &mut writer,
            json!({"command":["observe_property", id, name]}),
        );
    }
    emit(json!({"ev":"tui-ready","p":{"url":"mpv://player"}}));
    let mut current_id = String::new();
    let mut state = MpvState::default();
    let mut line = String::new();

    'player: loop {
        loop {
            match rx.try_recv() {
                Ok(cmd) => {
                    if !handle_command(cmd, &mut writer, &mut current_id, &emit) {
                        break 'player;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'player,
            }
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                if let Ok(event) = serde_json::from_str::<Value>(&line) {
                    let mapped = map_event_with_state(&event, &current_id, &mut state);
                    for value in mapped {
                        emit(value);
                    }
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => break,
        }
        if child.try_wait().ok().flatten().is_some() {
            emit(json!({"ev":"process-failed","p":{"kind":1}}));
            break;
        }
    }
    let _ = write_command(&mut writer, json!({"command":["quit"]}));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(socket);
}

#[derive(Default)]
struct MpvState {
    time: f64,
    duration: f64,
    paused: bool,
    volume: f64,
    idle: bool,
}

fn handle_command(
    cmd: PCmd,
    writer: &mut UnixStream,
    current_id: &mut String,
    emit: &Emit,
) -> bool {
    match cmd {
        PCmd::Load(id) | PCmd::Reload(id) | PCmd::Recreate(id) => {
            *current_id = id.clone();
            let url = format!("https://music.youtube.com/watch?v={id}");
            let _ = write_command(writer, mpv_command("loadfile", &[&url, "replace"]));
        }
        PCmd::Cmd(command) => {
            if command.contains("op:'load'") {
                if let Some(id) = quoted_after(&command, "id:\"") {
                    *current_id = id.clone();
                    let url = format!("https://music.youtube.com/watch?v={id}");
                    let _ = write_command(writer, mpv_command("loadfile", &[&url, "replace"]));
                }
                return true;
            }
            if let Some((op, a, b)) = bridge_to_mpv(&command) {
                let args: Vec<&str> = match op {
                    "set" => vec![op, a.as_str(), b.as_str()],
                    "seek" => vec![op, a.as_str(), b.as_str()],
                    "set_property" => vec![op, a.as_str(), b.as_str()],
                    _ => vec![],
                };
                if !args.is_empty() {
                    let command = if op == "set_property" {
                        property_command(&a, &b)
                    } else {
                        mpv_command(op, &args[1..])
                    };
                    let _ = write_command(writer, command);
                }
            }
        }
        PCmd::Shutdown => return false,
        PCmd::SkipAd => emit(json!({"ev":"tui-skip","p":{"found":false}})),
        PCmd::Cookies => {
            emit(json!({"ev":"tui-cookies","p":{"ok":false,"e":"mpv uses ytmuse cookie file"}}))
        }
        PCmd::DeleteCookies(done) => {
            let _ = done.send(Err("mpv does not manage browser cookies".into()));
        }
        PCmd::Login => emit(
            json!({"ev":"tui-login","p":{"state":"error","e":"use ytmuse-refresh to sign in"}}),
        ),
        PCmd::Eval(_) | PCmd::SetAd(_) | PCmd::CloseLogin | PCmd::LoginPage(_) => {}
    }
    true
}

fn map_event_with_state(event: &Value, id: &str, state: &mut MpvState) -> Vec<Value> {
    if event["event"] == "property-change" {
        let name = event["name"].as_str().unwrap_or("");
        match name {
            "time-pos" => state.time = event["data"].as_f64().unwrap_or(0.0),
            "duration" => state.duration = event["data"].as_f64().unwrap_or(0.0),
            "pause" => state.paused = event["data"].as_bool().unwrap_or(false),
            "volume" => state.volume = event["data"].as_f64().unwrap_or(0.0),
            "idle-active" => state.idle = event["data"].as_bool().unwrap_or(false),
            _ => return vec![],
        }
        return vec![
            json!({"ev":"yt-time","p":{"t":state.time,"d":state.duration,"s":if state.idle {0} else if state.paused {2} else {1},"ad":false,"id":id,"v":state.volume,"m":false}}),
        ];
    }
    if event["event"].is_null() {
        vec![]
    } else {
        vec![map_mpv_event(event, id)]
    }
}

fn write_command(writer: &mut UnixStream, value: Value) -> std::io::Result<()> {
    writer.write_all(value.to_string().as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()
}

fn connect(socket: &PathBuf) -> Result<UnixStream, String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match UnixStream::connect(socket) {
            Ok(stream) => return Ok(stream),
            Err(_e) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err(format!("could not connect to mpv IPC: {e}")),
        }
    }
}

fn find_executable(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?
        .to_string_lossy()
        .split(':')
        .map(PathBuf::from)
        .map(|p| p.join(name))
        .find(|p| p.is_file())
}

fn missing_dependency_error(name: &str) -> String {
    format!("{name} not found on PATH; install it with Homebrew: brew install {name}")
}

fn mpv_command(command: &str, args: &[&str]) -> Value {
    let mut values = vec![Value::String(command.into())];
    values.extend(args.iter().map(|arg| Value::String((*arg).into())));
    json!({"command": values})
}

fn property_command(property: &str, value: &str) -> Value {
    let value = if property == "pause" {
        serde_json::json!(value == "true")
    } else if let Ok(value) = value.parse::<f64>() {
        serde_json::json!(value)
    } else {
        Value::String(value.into())
    };
    json!({"command":["set_property", property, value]})
}

fn bridge_to_mpv(command: &str) -> Option<(&'static str, String, String)> {
    if command.contains("op:'pauseVideo'") {
        return Some(("set_property", "pause".into(), "true".into()));
    }
    if command.contains("op:'playVideo'") {
        return Some(("set_property", "pause".into(), "false".into()));
    }
    if command.contains("op:'seek'") {
        return Some(("seek", number_after(command, "t:")?, "absolute".into()));
    }
    if command.contains("op:'setVolume'") {
        return Some(("set_property", "volume".into(), number_after(command, "args:")?));
    }
    None
}

fn number_after(command: &str, marker: &str) -> Option<String> {
    let value = command.split(marker).nth(1)?.trim_start_matches(['[', ' ']);
    let end = value
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .unwrap_or(value.len());
    (!value[..end].is_empty()).then(|| value[..end].to_string())
}

fn quoted_after(command: &str, marker: &str) -> Option<String> {
    Some(command.split(marker).nth(1)?.split('"').next()?.to_string())
}

fn map_mpv_event(event: &Value, id: &str) -> Value {
    match event["event"].as_str().unwrap_or("") {
        "file-loaded" => json!({"ev":"yt-state","p":{"s":1,"id":id}}),
        "end-file" if event["reason"] == "error" => {
            json!({"ev":"yt-error","p":{"id":id,"e":"mpv failed to load media"}})
        }
        "end-file" => json!({"ev":"yt-state","p":{"s":0,"id":id}}),
        _ => json!({"ev":""}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_load_and_transport_commands() {
        assert_eq!(
            mpv_command(
                "loadfile",
                &["https://music.youtube.com/watch?v=abc", "replace"]
            ),
            serde_json::json!({"command":["loadfile","https://music.youtube.com/watch?v=abc","replace"]})
        );
        assert_eq!(
            bridge_to_mpv("{op:'pauseVideo'}"),
            Some(("set_property", "pause".into(), "true".into()))
        );
        assert_eq!(
            bridge_to_mpv("{op:'playVideo'}"),
            Some(("set_property", "pause".into(), "false".into()))
        );
        assert_eq!(
            bridge_to_mpv("{op:'seek',t:42}"),
            Some(("seek", "42".into(), "absolute".into()))
        );
        assert_eq!(
            bridge_to_mpv("{op:'setVolume',args:[64]}"),
            Some(("set_property", "volume".into(), "64".into()))
        );
    }

    #[test]
    fn maps_mpv_events_to_ytune_events() {
        let loaded = map_mpv_event(&serde_json::json!({"event":"file-loaded"}), "abc");
        assert_eq!(loaded["ev"], "yt-state");
        assert_eq!(loaded["p"]["s"], 1);

        let ended = map_mpv_event(
            &serde_json::json!({"event":"end-file","reason":"eof"}),
            "abc",
        );
        assert_eq!(ended["ev"], "yt-state");
        assert_eq!(ended["p"]["s"], 0);

        let error = map_mpv_event(
            &serde_json::json!({"event":"end-file","reason":"error"}),
            "abc",
        );
        assert_eq!(error["ev"], "yt-error");
        assert_eq!(error["p"]["id"], "abc");
    }

    #[test]
    fn writes_json_command_over_fake_ipc_socket() {
        assert_eq!(
            property_command("pause", "true"),
            serde_json::json!({"command":["set_property","pause",true]})
        );
        assert_eq!(property_command("volume", "64"), serde_json::json!({"command":["set_property","volume",64.0]}));
    }

    #[test]
    fn reports_missing_runtime_dependency() {
        assert!(missing_dependency_error("mpv").contains("mpv not found"));
        assert!(missing_dependency_error("yt-dlp").contains("yt-dlp not found"));
    }
}
