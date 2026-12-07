//! A one-shot external launchd watchdog. It never loads a job the owner stopped and never reads credentials.
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::dash_flags::{self, Flag, Kind};
use crate::watchdog_state::{self, Phase, Sample, State};

struct Config {
    addr: String,
    service: String,
    state: PathBuf,
    maintenance: PathBuf,
}

fn parse(args: &[String]) -> Result<Config, String> {
    let f = |name, default: &str, usage| Flag {
        name,
        kind: Kind::Str,
        default: default.to_owned(),
        usage,
    };
    let defs = vec![
        f("addr", "127.0.0.1:4320", "the local Remit HTTP address to check"),
        f(
            "service",
            "",
            "the existing launchd service, for example gui/501/remit; never bootstrapped by this command",
        ),
        f(
            "state",
            "",
            "absolute path of the watchdog's status and persisted backoff JSON",
        ),
        f(
            "maintenance",
            "",
            "absolute path of the owner's maintenance marker; while present no recovery is attempted",
        ),
    ];
    let p = dash_flags::parse(&defs, args).map_err(|e| match e {
        dash_flags::Error::Help => format!(
            "usage: remit watchdog -service <domain/job> -state <file> -maintenance <file>\n{}",
            dash_flags::usage(&defs)
        ),
        dash_flags::Error::Bad(why) => why,
    })?;
    let cfg = Config {
        addr: p.str("addr"),
        service: p.str("service"),
        state: PathBuf::from(p.str("state")),
        maintenance: PathBuf::from(p.str("maintenance")),
    };
    let addr: std::net::SocketAddr = cfg.addr.parse().map_err(|e| format!("-addr: {e}"))?;
    if !addr.ip().is_loopback() {
        return Err("-addr must be loopback: the watchdog only supervises this machine".to_owned());
    }
    if !p.rest.is_empty()
        || !cfg.service.contains('/')
        || !cfg.state.is_absolute()
        || !cfg.maintenance.is_absolute()
        || cfg.state == cfg.maintenance
    {
        return Err(
            "give -service and distinct absolute -state and -maintenance paths, with no positional arguments"
                .to_owned(),
        );
    }
    Ok(cfg)
}

async fn launchctl(args: &[&str]) -> Result<std::process::Output, String> {
    let mut command = procgroup::command("/bin/launchctl", args);
    // The bootstrap domain is explicit; launchctl needs no inherited credentials or shell configuration.
    command.env_clear();
    tokio::time::timeout(Duration::from_secs(5), command.output())
        .await
        .map_err(|_| "launchctl did not answer in 5s".to_owned())?
        .map_err(|e| format!("launchctl: {e}"))
}

/// None: deliberately unloaded. Some(None): loaded, without a running process.
async fn job(service: &str) -> Result<Option<Option<u32>>, String> {
    let out = launchctl(&["print", service]).await?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        if why.contains("Could not find service") {
            return Ok(None);
        }
        return Err(format!("launchctl print: {}", why.trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let pid = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("pid = ").and_then(|s| s.parse().ok()));
    Ok(Some(pid))
}

async fn maintenance(c: &Config) -> Result<bool, String> {
    if c.maintenance
        .try_exists()
        .map_err(|e| format!("maintenance marker: {e}"))?
    {
        return Ok(true);
    }
    let (domain, label) = c.service.rsplit_once('/').ok_or("-service needs a domain and job")?;
    let out = launchctl(&["print-disabled", domain]).await?;
    if !out.status.success() {
        return Err("launchctl print-disabled failed; nothing is restarted".to_owned());
    }
    watchdog_state::disabled(&String::from_utf8_lossy(&out.stdout), label)
}

fn load(path: &Path) -> Result<State, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("watchdog status is unreadable: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(format!("read watchdog status: {e}")),
    }
}
fn save(path: &Path, s: &State) -> Result<(), String> {
    let bytes = serde_json::to_vec(s).map_err(|e| format!("encode watchdog status: {e}"))?;
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, bytes).map_err(|e| format!("write watchdog status: {e}"))?;
    std::fs::rename(&temp, path).map_err(|e| format!("replace watchdog status: {e}"))
}

/// Recheck the owner's stop immediately before each signal or kickstart. A job stopped during recovery stays stopped.
async fn allowed(c: &Config) -> Result<Option<Option<u32>>, String> {
    if maintenance(c).await? {
        return Ok(None);
    }
    job(&c.service).await
}

async fn recover(c: &Config, was: Option<u32>) -> Result<(), String> {
    let Some(current) = allowed(c).await? else {
        return Ok(());
    };
    if current != was {
        return Ok(());
    }
    if current.is_some() {
        let sent = launchctl(&["kill", "SIGTERM", &c.service]).await?;
        if !sent.status.success() {
            return Err("launchctl could not send SIGTERM".to_owned());
        }
        let until = tokio::time::Instant::now()
            .checked_add(Duration::from_secs(15))
            .ok_or("recovery deadline overflow")?;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let Some(pid) = allowed(c).await? else { return Ok(()) };
            if pid != current {
                break;
            }
            if tokio::time::Instant::now() >= until {
                // A process that cannot drain (including a suspended one) is ended; persisted chain rails are untouched.
                let killed = launchctl(&["kill", "SIGKILL", &c.service]).await?;
                if !killed.status.success() {
                    return Err("launchctl could not end the unresponsive process".to_owned());
                }
                break;
            }
        }
    }
    if allowed(c).await?.is_some() {
        let started = launchctl(&["kickstart", &c.service]).await?;
        if !started.status.success() {
            return Err("launchctl kickstart failed; the job remains under its existing supervisor".to_owned());
        }
    }
    Ok(())
}

pub async fn run(args: &[String]) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("remit watchdog uses macOS launchd".to_owned());
    }
    let c = parse(args)?;
    let mut s = load(&c.state)?;
    let before = s.phase;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("clock: {e}"))?
        .as_secs();
    let held = job(&c.service).await?;
    let stopped = maintenance(&c).await?;
    let (healthy, reason) = if held.is_some() && !stopped {
        match crate::probe::healthz(&c.addr).await {
            Ok(h) => {
                let runtime = h
                    .body
                    .get("runtime")
                    .and_then(|r| r.get("connected"))
                    .and_then(serde_json::Value::as_bool)
                    == Some(true);
                (h.ok() && runtime, format!("HTTP {}: {}", h.status, h.reason()))
            }
            Err(why) => (false, why),
        }
    } else {
        (
            false,
            "recovery suspended: maintenance, disabled or unloaded service".to_owned(),
        )
    };
    s.reason = reason;
    let repair = watchdog_state::observe(
        &mut s,
        Sample {
            loaded: held.is_some(),
            maintenance: stopped,
            pid: held.flatten(),
            healthy,
        },
        now,
    );
    save(&c.state, &s)?;
    if repair {
        println!("{}", serde_json::to_string(&s).map_err(|e| e.to_string())?);
        if let Err(why) = recover(&c, s.pid).await {
            s.phase = Phase::RecoveryFailed;
            s.reason = why;
            save(&c.state, &s)?;
        }
    }
    if before != s.phase || repair {
        println!("{}", serde_json::to_string(&s).map_err(|e| e.to_string())?);
    }
    Ok(())
}
