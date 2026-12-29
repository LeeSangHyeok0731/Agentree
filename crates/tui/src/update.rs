//! 새 버전 확인과 CLI 자기 교체.
//!
//! 데스크톱 앱과 같은 `latest.json`을 읽는다. CLI용 항목은 `cli-<os>-<arch>` 키에 있고,
//! 앱 업데이트와 같은 키로 서명된 실행 파일 하나를 가리킨다. `cli-<os>-<arch>-gz`가 있으면
//! 같은 파일을 압축한 그것을 받는다. 받은 파일은 서명을 확인한 뒤 실행 중인 exe를
//! `.old`로 비켜 두고 그 자리에 넣는다 (설치 훅과 같은 방식).
//!
//! 데스크톱 앱과 함께 설치된 CLI(Windows의 `<설치 폴더>\bin\agentree.exe`)는 CLI만 바꾸면
//! 앱이 옛 버전으로 남는다. 그때는 앱 업데이트와 같은 설치 파일을 받아 실행해서 둘 다 바꾼다.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use agentree_core::i18n;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::read::GzDecoder;
use serde_json::Value;
use ureq::tls::TlsConfig;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// 앱 설정을 그대로 읽어 공개키와 주소를 한곳에서만 관리한다.
const TAURI_CONF: &str = include_str!("../../desktop/tauri.conf.json");
const CHECK_EVERY: Duration = Duration::from_hours(6);
/// 설치된 exe가 버전을 답할 때까지 기다리는 최대 시간.
const VERSION_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_DOWNLOAD: u64 = 128 * 1024 * 1024;
/// gzip 파일의 첫 두 바이트. 실행 파일은 이렇게 시작하지 않는다.
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub signature: String,
}

/// 감시/설치 스레드가 실행 루프에 보내는 소식.
#[derive(Debug, PartialEq)]
pub enum Msg {
    Available(Release),
    /// 직접 확인했는데 새 버전이 없다
    UpToDate,
    /// 직접 확인하다 실패했다 (주기 확인의 실패는 알리지 않는다)
    CheckFailed(String),
    /// exe 자리에 새 버전이 있다 (방금 설치했거나 이미 바뀌어 있었다). 다시 시작하면 된다
    Installed(String),
    Failed(String),
}

/// 이 실행 파일을 어떻게 업데이트하는지.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InstallKind {
    SelfReplace,
    /// 데스크톱 앱과 함께 설치됐다. 앱 설치 파일을 실행해 앱과 CLI를 같이 바꾼다.
    AppInstaller,
    /// 패키지(.deb)처럼 직접 바꾸면 안 되는 경우. 알림만 띄운다.
    Manual,
    /// macOS의 `.app` 안에 있다. 직접 바꾸면 앱 서명이 깨지므로 앱 업데이트에 맡기고 알림만 띄운다.
    AppBundle,
}

/// latest.json에서 받을 파일 항목의 키. 앱과 함께 설치됐으면 앱 설치 파일 항목을 쓴다.
pub fn platform_key(kind: InstallKind) -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH, kind) {
        ("windows", "x86_64", InstallKind::AppInstaller) => Some("windows-x86_64"),
        ("windows", "x86_64", _) => Some("cli-windows-x86_64"),
        ("linux", "x86_64", _) => Some("cli-linux-x86_64"),
        ("macos", "aarch64" | "x86_64", _) => Some("cli-darwin-universal"),
        _ => None,
    }
}

/// "0.3.2" 같은 버전을 비교한다. `-` 뒤(프리릴리스)는 무시한다.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(v: &str) -> Option<Vec<u64>> {
        let core = v.trim().trim_start_matches('v').split('-').next()?;
        core.split('.').map(|p| p.parse().ok()).collect()
    }
    match (parts(candidate), parts(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// latest.json에서 지금보다 새 버전의 `key` 항목이 있으면 돌려준다. 압축본(`<key>-gz`)이 먼저다.
pub fn parse_manifest(json: &str, key: &str, current: &str) -> Result<Option<Release>, String> {
    let v: Value = serde_json::from_str(json)
        .map_err(|e| i18n::fill("update.manifest_format", &[("reason", &e)]))?;
    let version = v["version"]
        .as_str()
        .ok_or_else(|| i18n::text("update.manifest_version"))?;
    if !is_newer(version, current) {
        return Ok(None);
    }
    let platforms = &v["platforms"];
    let p = platforms
        .get(format!("{key}-gz"))
        .unwrap_or(&platforms[key]);
    let (Some(url), Some(signature)) = (p["url"].as_str(), p["signature"].as_str()) else {
        // 이 플랫폼 CLI가 없는 릴리스(예전 형식)면 알리지 않는다
        return Ok(None);
    };
    Ok(Some(Release {
        version: version.trim_start_matches('v').to_owned(),
        url: url.to_owned(),
        signature: signature.to_owned(),
    }))
}

#[expect(
    clippy::expect_used,
    reason = "컴파일할 때 넣은 설정이라 테스트로 확인된다"
)]
fn conf() -> Value {
    serde_json::from_str(TAURI_CONF).expect("tauri.conf.json은 올바른 JSON이어야 합니다")
}

#[expect(
    clippy::expect_used,
    reason = "컴파일할 때 넣은 설정이라 테스트로 확인된다"
)]
pub fn pubkey() -> String {
    conf()["plugins"]["updater"]["pubkey"]
        .as_str()
        .expect("tauri.conf.json에 updater 공개키가 있어야 합니다")
        .to_owned()
}

#[expect(
    clippy::expect_used,
    reason = "컴파일할 때 넣은 설정이라 테스트로 확인된다"
)]
pub fn endpoint() -> String {
    conf()["plugins"]["updater"]["endpoints"][0]
        .as_str()
        .expect("tauri.conf.json에 updater 주소가 있어야 합니다")
        .to_owned()
}

/// Tauri 서명 형식(minisign 문서를 base64로 한 번 더 감싼 것)을 확인하고,
/// 서명이 함께 보증하는 설명(trusted comment)을 돌려준다.
pub fn verify(data: &[u8], signature_b64: &str, pubkey_b64: &str) -> Result<String, String> {
    let text = |b64: &str| -> Result<String, String> {
        let raw = STANDARD
            .decode(b64.trim())
            .map_err(|e| i18n::fill("update.base64", &[("reason", &e)]))?;
        String::from_utf8(raw).map_err(|e| i18n::fill("update.string", &[("reason", &e)]))
    };
    let pk = minisign_verify::PublicKey::decode(&text(pubkey_b64)?)
        .map_err(|e| i18n::fill("update.pubkey", &[("reason", &e)]))?;
    let sig = minisign_verify::Signature::decode(&text(signature_b64)?)
        .map_err(|e| i18n::fill("update.signature_format", &[("reason", &e)]))?;
    pk.verify(data, &sig, true)
        .map_err(|_| i18n::text("update.signature_mismatch").to_owned())?;
    Ok(sig.trusted_comment().to_owned())
}

/// 서명된 버전이 알림에 적힌 버전과 같은지 확인한다. `latest.json`은 서명되지 않으므로,
/// 이것이 없으면 옛 버전의 올바른 서명을 새 버전인 것처럼 내밀 수 있다.
/// 서명에는 0.6.0부터 `version:`이 들어 있다.
fn check_signed_version(trusted_comment: &str, version: &str) -> Result<(), String> {
    let signed = trusted_comment
        .split('\t')
        .find_map(|f| f.strip_prefix("version:"));
    match signed {
        Some(v) if v == version => Ok(()),
        Some(v) => Err(i18n::fill("update.signed_version", &[("version", &v)])),
        None => Err(i18n::text("update.signed_no_version").to_owned()),
    }
}

/// 데스크톱 설치 폴더에 있는 앱 실행 파일 이름 (설치 훅이 CLI를 그 아래 `bin`에 둔다).
const DESKTOP_EXE: &str = "agentree-desktop.exe";

/// `agentree --version`이 출력하는 줄.
pub fn version_line() -> String {
    format!("agentree {CURRENT}")
}

fn parse_version(output: &str) -> Option<String> {
    let version = output.lines().next()?.strip_prefix("agentree ")?;
    Some(version.trim().to_owned())
}

/// exe 자리에 `current`보다 높은 버전이 이미 설치돼 있으면 그 버전.
/// 데스크톱 앱이나 다른 TUI가 업데이트하면 켜져 있던 TUI만 옛 버전으로 남는다.
fn newer_on_disk(exe: &Path, current: &str) -> Option<String> {
    // --version을 모르는 예전 버전이 화면을 열지 않고 끝나도록 --dump를 같이 준다
    let mut child = Command::new(exe)
        .args(["--version", "--dump"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + VERSION_TIMEOUT;
    while !matches!(child.try_wait(), Ok(Some(_))) {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let mut output = String::new();
    child.stdout.take()?.read_to_string(&mut output).ok()?;
    parse_version(&output).filter(|v| is_newer(v, current))
}

/// 받으려는 버전이 exe 자리에 이미 있으면 그 버전. 다른 TUI에서 먼저 업데이트했으면 받을 것이 없다.
/// 디스크의 버전이 지금보다 새것이어도 받으려는 버전보다 낮으면 새로 받는다.
fn already_installed(exe: &Path, wanted: &str, current: &str) -> Option<String> {
    newer_on_disk(exe, current).filter(|v| !is_newer(wanted, v))
}

/// 패키지 관리자가 둔 파일(Linux의 /usr 아래)은 건드리지 않는다.
/// Windows에서 앱 설치 폴더의 `bin` 안이면 앱 설치 파일로 같이 바꾼다.
/// macOS에서는 링크로 실행했을 수 있어 진짜 위치로 판단한다.
pub fn install_kind(exe: &Path) -> InstallKind {
    if cfg!(target_os = "linux") && exe.starts_with("/usr") {
        InstallKind::Manual
    } else if cfg!(windows) && installed_with_app(exe) {
        InstallKind::AppInstaller
    } else if cfg!(target_os = "macos")
        && in_app_bundle(&exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf()))
    {
        InstallKind::AppBundle
    } else {
        InstallKind::SelfReplace
    }
}

/// exe가 `<이름>.app/Contents/MacOS/`에 있는지.
fn in_app_bundle(exe: &Path) -> bool {
    exe.parent()
        .filter(|dir| dir.ends_with("Contents/MacOS"))
        .and_then(|dir| dir.ancestors().nth(2))
        .and_then(Path::extension)
        .is_some_and(|e| e == "app")
}

/// exe가 `<설치 폴더>\bin\`에 있고 설치 폴더에 앱 실행 파일이 있는지.
fn installed_with_app(exe: &Path) -> bool {
    let Some(bin) = exe.parent() else {
        return false;
    };
    bin.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
        && bin
            .parent()
            .is_some_and(|dir| dir.join(DESKTOP_EXE).is_file())
}

fn sibling(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    exe.with_file_name(name)
}

/// `.old`가 아직 실행 중이라 못 지울 때 대신 쓰는 이름의 수 (`.old1`~`.old9`).
const OLD_SLOTS: usize = 10;

fn old_name(exe: &Path, slot: usize) -> PathBuf {
    if slot == 0 {
        sibling(exe, ".old")
    } else {
        sibling(exe, &format!(".old{slot}"))
    }
}

/// 지난 교체 때 남은 `.old`, `.old1`… 을 지운다. 실행 중이면 지워지지 않으니 오류는 무시한다.
/// (Windows에서 다시 시작한 TUI의 원래 프로세스는 자식이 끝날 때까지 옛 exe를 쥐고 있다.)
pub fn cleanup_old(exe: &Path) {
    for slot in 0..OLD_SLOTS {
        let _ = fs::remove_file(old_name(exe, slot));
    }
}

/// 실행 중인 exe를 비켜 둘 이름: 비어 있거나 지울 수 있는 첫 `.old*`.
fn free_old_name(exe: &Path) -> io::Result<PathBuf> {
    for slot in 0..OLD_SLOTS {
        let old = old_name(exe, slot);
        if fs::remove_file(&old).is_ok() || !old.exists() {
            return Ok(old);
        }
    }
    Err(io::Error::other(i18n::text("update.old_running")))
}

/// 실행 중인 exe를 새 내용으로 바꾼다. 실행 중인 파일은 덮어쓸 수 없지만 이름은 바꿀 수 있다.
pub fn replace_exe(exe: &Path, data: &[u8]) -> io::Result<()> {
    let new = sibling(exe, ".new");
    let old = free_old_name(exe)?;
    fs::write(&new, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
    }
    if let Err(e) = fs::rename(exe, &old) {
        let _ = fs::remove_file(&new);
        return Err(e);
    }
    if let Err(e) = fs::rename(&new, exe) {
        let _ = fs::rename(&old, exe);
        let _ = fs::remove_file(&new);
        return Err(e);
    }
    cleanup_old(exe);
    Ok(())
}

fn agent(timeout: Duration) -> ureq::Agent {
    #[expect(
        deprecated,
        reason = "양자 내성 암호가 없다는 경고다. 공개된 파일만 받고 위조는 서명으로 막으므로 문제없다"
    )]
    let crypto = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(crypto))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(timeout))
        .user_agent(concat!("agentree/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// 실패하면 이유만 돌려준다. "확인 실패"라는 말은 화면이 붙인다.
fn fetch_latest(url: &str, key: &str) -> Result<Option<Release>, String> {
    let body = agent(Duration::from_secs(30))
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| e.to_string())?;
    parse_manifest(&body, key, CURRENT)
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    agent(Duration::from_mins(10))
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(MAX_DOWNLOAD).read_to_vec())
        .map_err(|e| i18n::fill("update.download_failed", &[("reason", &e)]))
}

/// 압축본이면 푼다. 서명을 확인한 파일에만 쓴다.
fn unpack(data: Vec<u8>) -> io::Result<Vec<u8>> {
    if !data.starts_with(&GZIP_MAGIC) {
        return Ok(data);
    }
    let mut exe = Vec::new();
    GzDecoder::new(data.as_slice()).read_to_end(&mut exe)?;
    Ok(exe)
}

fn install(rel: &Release, exe: &Path, kind: InstallKind) -> Result<(), String> {
    let data = download(&rel.url)?;
    let comment = verify(&data, &rel.signature, &pubkey())?;
    check_signed_version(&comment, &rel.version)?;
    match kind {
        InstallKind::AppInstaller => run_app_installer(&data, &rel.version),
        _ => unpack(data)
            .and_then(|new| replace_exe(exe, &new))
            .map_err(|e| i18n::fill("update.replace_failed", &[("reason", &e)])),
    }
}

/// 앱 설치 파일을 앱 업데이터와 같은 인자(`/P` 진행 창만, `/UPDATE`)로 실행하고 끝날 때까지 기다린다.
/// 설치 훅이 실행 중인 CLI를 `.old`로 비켜 두고 새 CLI를 넣는다.
fn run_app_installer(data: &[u8], version: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join("agentree-update");
    fs::create_dir_all(&dir).map_err(|e| i18n::fill("update.temp_dir", &[("reason", &e)]))?;
    let setup = dir.join(format!("Agentree_{version}_x64-setup.exe"));
    fs::write(&setup, data).map_err(|e| i18n::fill("update.save_setup", &[("reason", &e)]))?;
    let status = Command::new(&setup).args(["/P", "/UPDATE"]).status();
    let _ = fs::remove_file(&setup);
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(i18n::fill("update.setup_failed", &[("status", &s)])),
        Err(e) => Err(i18n::fill("update.run_setup", &[("reason", &e)])),
    }
}

/// 백그라운드에서 새 버전을 확인하고 설치한다.
pub struct Updater {
    pub kind: InstallKind,
    exe: PathBuf,
    tx: Sender<Msg>,
    pub rx: Receiver<Msg>,
    trigger: Sender<()>,
}

impl Updater {
    /// 확인을 시작한다. 개발 빌드, 끈 경우, 지원하지 않는 플랫폼이면 None.
    /// `exe`는 시작할 때의 실행 파일 경로.
    pub fn start(exe: PathBuf) -> Option<Updater> {
        if cfg!(debug_assertions) || std::env::var_os(agentree_core::NO_UPDATE_ENV).is_some() {
            return None;
        }
        let kind = install_kind(&exe);
        let key = platform_key(kind)?;
        cleanup_old(&exe);
        let (tx, rx) = mpsc::channel();
        let (trigger, triggered) = mpsc::channel::<()>();
        let checker = tx.clone();
        let own_exe = exe.clone();
        thread::spawn(move || {
            let mut told: Option<String> = None;
            let mut manual = false;
            loop {
                // c 키: 이미 새 버전으로 바뀌어 있으면 받을 것 없이 다시 시작한다
                if manual && let Some(version) = newer_on_disk(&own_exe, CURRENT) {
                    let _ = checker.send(Msg::Installed(version));
                    return;
                }
                let msg = match fetch_latest(&endpoint(), key) {
                    Ok(Some(rel)) => {
                        // 주기 확인은 같은 버전을 한 번만 알린다
                        let new = told.as_deref() != Some(rel.version.as_str());
                        told = Some(rel.version.clone());
                        (manual || new).then_some(Msg::Available(rel))
                    }
                    Ok(None) => manual.then_some(Msg::UpToDate),
                    // 네트워크 오류는 직접 확인할 때만 알린다
                    Err(e) => manual.then_some(Msg::CheckFailed(e)),
                };
                if let Some(msg) = msg
                    && checker.send(msg).is_err()
                {
                    return;
                }
                // 주기가 지나거나 c 키로 확인을 요청하면 다시 본다
                manual = match triggered.recv_timeout(CHECK_EVERY) {
                    Ok(()) => true,
                    Err(mpsc::RecvTimeoutError::Timeout) => false,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                };
            }
        });
        Some(Updater {
            kind,
            exe,
            tx,
            rx,
            trigger,
        })
    }

    /// 지금 바로 확인한다. 결과는 Installed/UpToDate/Available/CheckFailed로 온다.
    pub fn check_now(&self) {
        let _ = self.trigger.send(());
    }

    /// 받아서 설치한다. 이미 설치돼 있으면 받지 않고 Installed만 보내 다시 시작하게 한다.
    pub fn install(&self, rel: Release) {
        let (tx, exe, kind) = (self.tx.clone(), self.exe.clone(), self.kind);
        thread::spawn(move || {
            if let Some(version) = already_installed(&exe, &rel.version, CURRENT) {
                let _ = tx.send(Msg::Installed(version));
                return;
            }
            let msg = match install(&rel, &exe, kind) {
                Ok(()) => Msg::Installed(rel.version),
                Err(e) => Msg::Failed(e),
            };
            let _ = tx.send(msg);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `tauri signer generate`로 만든 시험용 키와 "agentree test binary"의 서명
    const TEST_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEYxREM4MjM2RUM4NEZBMDIKUldRQytvVHNOb0xjOFJuNTVBVnlwMTZEbEJpYTJaMk5xdXFNN1BMZHRkeW0vUmpiRGtCNGhNSDMK";
    const TEST_SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRQytvVHNOb0xjOFhwcTYzd1g4VVgyKytJZ3BybjRMdmZkQ3FVNDcydmdybzgvRDdYalc5bkpZdk9zcnhrNmpHQXZqSWNKOGZQa1lxdzN5dzdKZ3dWcko4VjV5WjAxSXcwPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3ODE0NDY5CWZpbGU6ZGF0YS5iaW4KZW9vMGNrZ2t5a0ZtRHlzVUpYMXlUR05zUjdDbkNob2hReklQY1MxOXFCNFVzZ0kwQTBmTzRhUHMxQms4MGlNYis4bHlOSk5yWnNySjBWemNOVmlmQnc9PQo=";
    const TEST_DATA: &[u8] = b"agentree test binary";

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.3.2", "0.3.1"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.3.1", "0.3.1"));
        assert!(!is_newer("0.3.0", "0.3.1"));
        assert!(!is_newer("garbage", "0.3.1"));
    }

    fn manifest(version: &str) -> String {
        format!(
            r#"{{"version":"{version}","platforms":{{
                "windows-x86_64":{{"url":"https://x/setup.exe","signature":"s0"}},
                "cli-windows-x86_64":{{"url":"https://x/agentree.exe","signature":"s1"}}}}}}"#
        )
    }

    #[test]
    fn picks_cli_entry_only_when_newer() {
        let rel = parse_manifest(&manifest("0.4.0"), "cli-windows-x86_64", "0.3.1")
            .unwrap()
            .unwrap();
        assert_eq!(rel.version, "0.4.0");
        assert_eq!(rel.url, "https://x/agentree.exe");
        assert_eq!(rel.signature, "s1");
        assert_eq!(
            parse_manifest(&manifest("0.3.1"), "cli-windows-x86_64", "0.3.1"),
            Ok(None)
        );
        // 이 플랫폼 CLI 항목이 없으면 알리지 않는다
        assert_eq!(
            parse_manifest(&manifest("0.4.0"), "cli-linux-x86_64", "0.3.1"),
            Ok(None)
        );
        assert!(parse_manifest("not json", "k", "0.3.1").is_err());
    }

    #[test]
    fn prefers_the_compressed_cli_when_the_release_has_one() {
        let with_gz = manifest("0.4.0").replace(
            r#""cli-windows-x86_64":"#,
            r#""cli-windows-x86_64-gz":{"url":"https://x/agentree.exe.gz","signature":"s2"},"cli-windows-x86_64":"#,
        );
        let pick = |json: &str, key| parse_manifest(json, key, "0.3.1").unwrap().unwrap();
        let rel = pick(&with_gz, "cli-windows-x86_64");
        assert_eq!(rel.url, "https://x/agentree.exe.gz");
        assert_eq!(rel.signature, "s2");
        // 압축본이 없는 릴리스와 앱 설치 파일은 원래 항목을 쓴다
        assert_eq!(
            pick(&manifest("0.4.0"), "cli-windows-x86_64").url,
            "https://x/agentree.exe"
        );
        assert_eq!(pick(&with_gz, "windows-x86_64").url, "https://x/setup.exe");
    }

    fn gzip(data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn unpacks_compressed_downloads_and_keeps_others() {
        let exe = b"MZ agentree".repeat(1000);
        let packed = gzip(&exe);
        assert!(packed.len() < exe.len());
        assert_eq!(unpack(packed.clone()).unwrap(), exe);
        assert_eq!(unpack(exe.clone()).unwrap(), exe);
        // 덜 풀린 실행 파일을 설치하지 않는다
        assert!(unpack(packed[..packed.len() / 2].to_vec()).is_err());
    }

    #[test]
    fn https_does_not_rely_on_a_default_crypto_library() {
        // 지정하지 않으면 aws-lc가 함께 들어가 실행 파일이 약 1MB 커지고, 빼면 첫 요청에서 패닉한다
        let agent = agent(Duration::from_secs(1));
        let tls = agent.config().tls_config();
        assert!(tls.unversioned_rustls_crypto_provider().is_some());
    }

    #[test]
    fn check_failure_returns_only_the_reason() {
        // 주소가 잘못돼 네트워크에 나가지 않고 실패한다. "확인 실패"는 화면이 붙인다
        let reason = fetch_latest("not a url", "k").unwrap_err();
        assert!(
            !reason.is_empty() && !reason.contains("확인 실패"),
            "{reason}"
        );
    }

    #[test]
    fn app_installer_uses_the_desktop_setup_entry() {
        let rel = parse_manifest(&manifest("0.4.0"), "windows-x86_64", "0.3.1")
            .unwrap()
            .unwrap();
        assert_eq!(rel.url, "https://x/setup.exe");
        if cfg!(windows) {
            assert_eq!(
                platform_key(InstallKind::AppInstaller),
                Some("windows-x86_64")
            );
            assert_eq!(
                platform_key(InstallKind::SelfReplace),
                Some("cli-windows-x86_64")
            );
        }
    }

    #[test]
    fn detects_cli_installed_with_the_app() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("agentree.exe");
        assert!(!installed_with_app(&exe));
        fs::write(tmp.path().join(DESKTOP_EXE), "").unwrap();
        assert!(installed_with_app(&exe));
        // bin 폴더가 아니면 따로 받은 CLI다
        assert!(!installed_with_app(&tmp.path().join("agentree.exe")));
    }

    #[test]
    fn verifies_tauri_signatures() {
        assert!(verify(TEST_DATA, TEST_SIG, TEST_PUBKEY).is_ok());
        assert!(verify(b"tampered", TEST_SIG, TEST_PUBKEY).is_err());
        // 앱 공개키와 다른 키로 서명된 파일은 거부한다
        assert!(verify(TEST_DATA, TEST_SIG, &pubkey()).is_err());
    }

    #[test]
    fn signed_version_must_match_the_announced_one() {
        let comment = "timestamp:1797996366\tfile:agentree-0.6.0-x86_64-linux\tversion:0.6.0";
        assert!(check_signed_version(comment, "0.6.0").is_ok());
        assert!(check_signed_version(comment, "0.7.0").is_err());
        assert!(check_signed_version("timestamp:1\tfile:version:0.7.0", "0.7.0").is_err());
        // 검증된 서명에서 읽은 설명을 쓴다
        let old = verify(TEST_DATA, TEST_SIG, TEST_PUBKEY).unwrap();
        assert!(check_signed_version(&old, "0.7.0").is_err());
    }

    #[test]
    fn reads_pubkey_and_endpoint_from_app_config() {
        assert!(!pubkey().is_empty());
        assert!(endpoint().ends_with("/latest.json"));
    }

    #[test]
    fn replaces_file_and_cleans_old() {
        let dir = std::env::temp_dir().join(format!("agentree-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("agentree.exe");
        fs::write(&exe, b"old").unwrap();
        replace_exe(&exe, b"new").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert!(!sibling(&exe, ".old").exists());
        assert!(!sibling(&exe, ".new").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// 실행 중인 exe처럼 지울 수 없게 연 `.old`가 있어도 다음 이름으로 비켜 두고 바꾼다.
    #[cfg(windows)]
    #[test]
    fn replaces_even_when_old_is_locked() {
        use std::os::windows::fs::OpenOptionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("agentree.exe");
        fs::write(&exe, b"v2").unwrap();
        fs::write(sibling(&exe, ".old"), b"v1").unwrap();
        // 공유 모드 0: 열려 있는 동안 지우거나 이름을 바꿀 수 없다
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(sibling(&exe, ".old"))
            .unwrap();
        replace_exe(&exe, b"v3").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"v3");
        assert!(sibling(&exe, ".old").exists());
        drop(lock);
        cleanup_old(&exe);
        assert!(!sibling(&exe, ".old").exists());
        assert!(!sibling(&exe, ".old1").exists());
    }

    #[test]
    fn reads_version_output() {
        assert_eq!(parse_version("agentree 0.4.4\n"), Some("0.4.4".into()));
        assert_eq!(parse_version("agentree 0.4.4\r\n"), Some("0.4.4".into()));
        // --version을 모르는 예전 버전은 --dump 결과를 낸다
        assert_eq!(parse_version("● [opus] agentree 0.4.4 (1m)\n"), None);
        assert_eq!(parse_version(""), None);
    }

    /// `line`을 출력하고 끝나는 가짜 agentree.
    fn fake_exe(dir: &Path, line: &str) -> PathBuf {
        if cfg!(windows) {
            let exe = dir.join("agentree.cmd");
            fs::write(&exe, format!("@echo {line}\r\n")).unwrap();
            exe
        } else {
            let exe = dir.join("agentree");
            fs::write(&exe, format!("#!/bin/sh\necho '{line}'\n")).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
            }
            exe
        }
    }

    #[test]
    fn finds_newer_version_already_on_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_exe(tmp.path(), "agentree 0.5.0");
        assert_eq!(newer_on_disk(&exe, "0.4.9"), Some("0.5.0".into()));
        // 같거나 낮은 버전이면 다시 시작하지 않는다
        assert_eq!(newer_on_disk(&exe, "0.5.0"), None);
        assert_eq!(newer_on_disk(&exe, "0.6.0"), None);
        assert_eq!(newer_on_disk(&tmp.path().join("없는 파일"), "0.4.9"), None);
    }

    #[test]
    fn downloads_only_when_the_wanted_version_is_not_on_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = fake_exe(tmp.path(), "agentree 0.5.0");
        let found = |wanted, current| already_installed(&exe, wanted, current);
        assert_eq!(found("0.5.0", "0.3.0"), Some("0.5.0".into()));
        // 알림이 뜬 뒤에 더 새 버전이 설치됐다
        assert_eq!(found("0.4.0", "0.3.0"), Some("0.5.0".into()));
        // 디스크의 것도 최신이 아니다
        assert_eq!(found("0.6.0", "0.3.0"), None);
        // 아직 아무도 업데이트하지 않았다
        assert_eq!(found("0.6.0", "0.5.0"), None);
    }

    #[test]
    fn package_installs_are_manual() {
        if cfg!(target_os = "linux") {
            assert_eq!(
                install_kind(Path::new("/usr/bin/agentree")),
                InstallKind::Manual
            );
        }
        assert_eq!(
            install_kind(Path::new("/home/u/.local/bin/agentree")),
            InstallKind::SelfReplace
        );
    }

    #[test]
    fn detects_cli_inside_the_app_bundle() {
        assert!(in_app_bundle(Path::new(
            "/Applications/Agentree.app/Contents/MacOS/agentree"
        )));
        assert!(!in_app_bundle(Path::new("/usr/local/bin/agentree")));
        assert!(!in_app_bundle(Path::new("/Users/me/my.app/agentree")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_link_to_the_bundled_cli_is_updated_by_the_app() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Agentree.app/Contents/MacOS");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("agentree"), "").unwrap();
        let link = tmp.path().join("agentree");
        std::os::unix::fs::symlink(dir.join("agentree"), &link).unwrap();
        assert_eq!(install_kind(&link), InstallKind::AppBundle);
        assert_eq!(
            install_kind(Path::new("/usr/local/bin/agentree-none")),
            InstallKind::SelfReplace
        );
        assert_eq!(
            platform_key(InstallKind::SelfReplace),
            Some("cli-darwin-universal")
        );
    }
}
