//! Bounded local preflight; never loads a model or downloads assets.
use std::{
    fs::{self, File},
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};
const LIMIT: u64 = 64 * 1024;
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
pub struct Request {
    pub python: String,
    pub doctor: PathBuf,
    pub config: PathBuf,
    pub model: PathBuf,
    pub voices: Vec<PathBuf>,
}
pub struct Worker {
    tx: mpsc::SyncSender<Request>,
    rx: mpsc::Receiver<Result<String, String>>,
    stop: Arc<AtomicBool>,
}
impl Worker {
    pub fn new() -> Self {
        let (tx, requests) = mpsc::sync_channel::<Request>(1);
        let (updates, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let shutdown = stop.clone();
        std::thread::spawn(move || {
            while let Ok(request) = requests.recv() {
                let result = run(request, Duration::from_secs(30), &shutdown);
                if updates.send(result).is_err() {
                    break;
                }
            }
        });
        Self { tx, rx, stop }
    }
    pub fn submit(&self, request: Request) -> Result<(), String> {
        self.tx
            .try_send(request)
            .map_err(|e| format!("Esitarkistuksen työjono: {e}"))
    }
    pub fn poll(&self) -> Option<Result<String, String>> {
        self.rx.try_recv().ok()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
struct OutputDir(PathBuf);
impl Drop for OutputDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn output_dir() -> Result<OutputDir, String> {
    for _ in 0..100 {
        let path = std::env::temp_dir().join(format!(
            "kilsat-preflight-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(OutputDir(path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Esitarkistuksen tuloskansiota ei voi luoda: {e}")),
        }
    }
    Err("Esitarkistuksen tuloskansiota ei voi varata".into())
}
fn read_output(path: &PathBuf) -> Result<String, String> {
    let mut text = String::new();
    File::open(path)
        .map_err(|e| crate::fi_errors::localize(&e.to_string()))?
        .take(LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("Virheellinen esitarkistuksen tulos: {e}"))?;
    if text.len() as u64 > LIMIT {
        return Err("Esitarkistuksen tulos ylitti 64 KiB".into());
    }
    Ok(text)
}
fn run(request: Request, timeout: Duration, stop: &AtomicBool) -> Result<String, String> {
    if !request.doctor.is_file() {
        return Err(format!(
            "Esitarkistuksen skripti puuttuu: {}. Asenna doctor.py runtime.py:n viereen.",
            request.doctor.display()
        ));
    }
    let dir = output_dir()?;
    let stdout = dir.0.join("stdout");
    let stderr = dir.0.join("stderr");
    let mut command = Command::new(&request.python);
    command
        .arg(&request.doctor)
        .arg("--config")
        .arg(request.config)
        .arg("--model")
        .arg(request.model);
    for voice in request.voices {
        command.arg("--voice").arg(voice);
    }
    command
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1")
        .stdin(Stdio::null());
    command
        .stdout(File::create(&stdout).map_err(|e| crate::fi_errors::localize(&e.to_string()))?)
        .stderr(File::create(&stderr).map_err(|e| crate::fi_errors::localize(&e.to_string()))?);
    let mut child = command.spawn().map_err(|e| {
        format!("Asetettua Pythonia ei voi käynnistää: {e}. Valitse asennettu Python-ohjelma.")
    })?;
    let start = Instant::now();
    let status = loop {
        let excess = [&stdout, &stderr]
            .iter()
            .any(|p| fs::metadata(p).is_ok_and(|m| m.len() > LIMIT));
        if stop.load(Ordering::Relaxed) || start.elapsed() >= timeout || excess {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if excess {
                "Esitarkistuksen tulos ylitti 64 KiB"
            } else {
                "Esitarkistus pysähtyi tai aikakatkaistiin. Tarkista Python-ohjelma ja yritä uudelleen."
            }
            .into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Esitarkistuksen seuranta epäonnistui: {e}"));
            }
        }
    };
    let out = read_output(&stdout)?;
    let err = read_output(&stderr)?;
    summarize(&out, status.code(), &err)
}
fn summarize(output: &str, code: Option<i32>, stderr: &str) -> Result<String, String> {
    let report: serde_json::Value = serde_json::from_str(output).map_err(|_| {
        format!(
            "Python-esitarkistus palautti virheellisen JSONin (paluukoodi {code:?}). {}",
            stderr.chars().take(500).collect::<String>()
        )
    })?;
    if report["schema_version"] != 1 || !report["ok"].is_boolean() || !report["errors"].is_array() {
        return Err(
            "Esitarkistuksen raporttia ei tueta; päivitä doctor.py runtime.py:n viereen.".into(),
        );
    }
    if code == Some(0)
        && report["ok"] == true
        && report["errors"].as_array().is_some_and(Vec::is_empty)
    {
        Ok("Paikallinen esitarkistus läpäisty. Paketit ja resurssit tarkistettiin; varsinainen CPU-puhesynteesi ja äänen toisto on vielä testattava.".into())
    } else {
        let errors = report["errors"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v.to_string())
            })
            .collect::<Vec<_>>()
            .join("\n");
        Err(format!(
            "Paikallinen asennus on keskeneräinen (paluukoodi {code:?}):\n{errors}\nResursseja ei ladattu."
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol_rejects_false_success() {
        assert!(summarize(r#"{"schema_version":1,"ok":true,"errors":[]}"#, Some(1), "").is_err());
        assert!(summarize("{}", Some(0), "").is_err());
        assert!(summarize(
            r#"{"schema_version":1,"ok":true,"errors":[],"future":1}"#,
            Some(0),
            ""
        )
        .is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn subprocess_times_out_and_can_retry() {
        let dir = output_dir().unwrap();
        let script = dir.0.join("doctor.py");
        fs::write(&script, "while :; do :; done").unwrap();
        let request = || Request {
            python: "/bin/sh".into(),
            doctor: script.clone(),
            config: "c".into(),
            model: "m".into(),
            voices: vec![],
        };
        assert!(run(
            request(),
            Duration::from_millis(60),
            &AtomicBool::new(false)
        )
        .unwrap_err()
        .contains("aikakatkaistiin"));
        fs::write(
            &script,
            "printf '%s' '{\"schema_version\":1,\"ok\":true,\"errors\":[]}'",
        )
        .unwrap();
        assert!(run(request(), Duration::from_secs(2), &AtomicBool::new(false)).is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn subprocess_output_is_bounded() {
        let dir = output_dir().unwrap();
        let script = dir.0.join("doctor.py");
        fs::write(&script, "while :; do printf 'xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx'; done").unwrap();
        let request = Request {
            python: "/bin/sh".into(),
            doctor: script,
            config: "c".into(),
            model: "m".into(),
            voices: vec![],
        };
        assert!(
            run(request, Duration::from_secs(2), &AtomicBool::new(false))
                .unwrap_err()
                .contains("64 KiB")
        );
    }
}
