//! CLI đã đăng nhập sẵn. Chỉ nhận đường dẫn tuyệt đối từ bước tìm CLI của app.

mod auth;
mod find;
mod process;

use std::{
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use rc_contract::{CLAUDE_MIN_VERSION, EngineState, ErrorKind};
use serde::Deserialize;
use serde_json::{Value, value::RawValue};
use tempfile::{NamedTempFile, TempDir};

use crate::{AiFailure, AiRequest, CancelFlag, Engine, failure};

pub use self::find::{find, find_in};
use self::process::{Output, run};

const CODEX_VERSION: &str = "codex-cli 0.180.0";
const CODEX_DISABLED: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "apps",
    "plugins",
    "remote_plugin",
    "browser_use",
    "browser_use_external",
    "browser_use_full_cdp_access",
    "browser_annotation_api",
    "computer_use",
    "in_app_browser",
    "image_generation",
    "multi_agent",
    "hooks",
    "goals",
    "view_image",
    "sleep_tool",
    "tool_suggest",
    "code_mode_host",
    "workspace_dependencies",
    "shell_snapshot",
    "skill_mcp_dependency_install",
    "daemon_auto_start",
];

#[derive(Clone, Copy)]
pub enum CliKind {
    Claude,
    Codex,
}

pub struct CliEngine {
    kind: CliKind,
    path: PathBuf,
    /// Chỉ dùng cho Claude; Codex phải đúng bản đã đo.
    min_version: [u32; 3],
}

impl CliEngine {
    pub fn new(kind: CliKind, path: PathBuf) -> Self {
        Self {
            kind,
            path,
            min_version: CLAUDE_MIN_VERSION,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn with_min_version(mut self, min: [u32; 3]) -> Self {
        self.min_version = min;
        self
    }

    /// Chỉ gọi khi mở khu người lớn. Không tự chạy đăng nhập.
    pub fn status(&self, cancel: &CancelFlag) -> EngineState {
        self.inspect(cancel).0
    }

    /// Trạng thái kèm phiên bản CLI đọc được.
    pub fn inspect(&self, cancel: &CancelFlag) -> (EngineState, Option<String>) {
        let end = deadline(Duration::from_secs(8));
        let version = run(&self.path, &["--version"], "", cancel, end, None, None);
        let found = version.as_ref().ok().and_then(parse_version);
        let output = version.and_then(|version| match self.kind {
            CliKind::Claude => {
                self.check_claude(&version)?;
                run(
                    &self.path,
                    &["auth", "status", "--json"],
                    "",
                    cancel,
                    end,
                    None,
                    None,
                )
            }
            CliKind::Codex => {
                check_codex(&version)?;
                run(
                    &self.path,
                    &["login", "status"],
                    "",
                    cancel,
                    end,
                    None,
                    None,
                )
            }
        });
        let state = match output {
            Ok(output) => match self.kind {
                CliKind::Claude => claude_status(&output),
                CliKind::Codex => codex_status(&output),
            },
            Err(AiFailure::App(error)) => match error.kind {
                ErrorKind::CliMissing => EngineState::NotInstalled,
                ErrorKind::CliTooOld { .. } => EngineState::CliTooOld,
                ErrorKind::CliUnmeasured { .. } => EngineState::CliUnmeasured,
                _ => EngineState::Unknown,
            },
            Err(_) => EngineState::Unknown,
        };
        (state, found)
    }

    fn check_claude(&self, version: &Output) -> Result<(), AiFailure> {
        let found = parse_version(version);
        match found.as_deref().and_then(numbers) {
            Some(number) if number >= self.min_version => Ok(()),
            Some(_) => Err(failure(
                ErrorKind::CliTooOld {
                    found: found.unwrap_or_default(),
                },
                false,
            )),
            None => Err(unmeasured(version)),
        }
    }
}

fn check_codex(version: &Output) -> Result<(), AiFailure> {
    if !version.success || version.stdout.trim() != CODEX_VERSION {
        return Err(unmeasured(version));
    }
    Ok(())
}

fn unmeasured(version: &Output) -> AiFailure {
    let found = parse_version(version).unwrap_or_default();
    failure(ErrorKind::CliUnmeasured { found }, false)
}

/// Chỉ nhận chuỗi ngắn giống số phiên bản, vì nó được hiện lên giao diện.
fn parse_version(output: &Output) -> Option<String> {
    if !output.success {
        return None;
    }
    let text = output.stdout.trim();
    let word = text
        .strip_prefix("codex-cli ")
        .unwrap_or(text)
        .split_whitespace()
        .next()?;
    let plain = word.len() <= 32
        && word.starts_with(|c: char| c.is_ascii_digit())
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    plain.then(|| word.to_owned())
}

/// Ba số đầu; phần đuôi như `-beta` hay `+build` không so.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split(['-', '+']).next()?.split('.');
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

impl Engine for CliEngine {
    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure> {
        let end = deadline(req.timeout);
        if matches!(self.kind, CliKind::Claude) {
            let version = run(&self.path, &["--version"], "", cancel, end, None, None)?;
            self.check_claude(&version)?;
        }
        let result = match self.kind {
            CliKind::Claude => run(
                &self.path,
                &[
                    "-p",
                    "--tools",
                    "",
                    "--strict-mcp-config",
                    "--setting-sources",
                    "",
                    "--no-session-persistence",
                    "--disable-slash-commands",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--json-schema",
                    req.schema,
                    "--model",
                    "sonnet",
                    "--effort",
                    "low",
                    "--system-prompt",
                    &req.instructions,
                ],
                &without_mentions(&req.passage),
                cancel,
                end,
                None,
                None,
            )?,
            CliKind::Codex => {
                check_codex(&run(
                    &self.path,
                    &["--version"],
                    "",
                    cancel,
                    end,
                    None,
                    None,
                )?)?;
                let schema = NamedTempFile::new().map_err(|_| failure(ErrorKind::Storage, true))?;
                std::fs::write(schema.path(), req.schema)
                    .map_err(|_| failure(ErrorKind::Storage, true))?;
                let work = tempfile::tempdir().map_err(|_| failure(ErrorKind::Storage, true))?;
                let args = codex_args(work.path(), schema.path())?;
                let home = login_only_home()?;
                let passage = without_mentions(&req.passage);
                let stdin = format!("{}\n\n{passage}", req.instructions);
                run(
                    &self.path,
                    &args,
                    &stdin,
                    cancel,
                    end,
                    Some(work.path()),
                    Some(home.path()),
                )?
            }
        };
        if !result.success {
            return Err(failure(ErrorKind::EngineCrashed, true));
        }
        match self.kind {
            CliKind::Claude => claude_reply(&result.stdout),
            CliKind::Codex => codex_reply(&result.stdout),
        }
    }
}

fn deadline(timeout: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(timeout).unwrap_or(now)
}

/// Cả hai CLI tự nạp file khi thấy vài ký tự trong lời nhắc, kể cả khi mọi công cụ
/// đã tắt: Claude Code với `@đường-dẫn`, Codex với `$tên-skill` (nạp `SKILL.md`).
/// `passage` là JSON nên hai ký tự này chỉ nằm trong chuỗi; viết thành `\uXXXX`
/// thì mô hình vẫn đọc ra cùng nội dung.
fn without_mentions(passage: &str) -> String {
    passage.replace('@', "\\u0040").replace('$', "\\u0024")
}

/// `CODEX_HOME` riêng cho một lần tạo câu hỏi. Codex luôn gửi `AGENTS.md` trong đó
/// và không có cờ tắt, nên chỉ liên kết hai tệp đăng nhập. codex-cli 0.180.0 ghi
/// xuyên qua liên kết, và dùng chung `auth.lock` để không làm mới token chồng nhau.
fn login_only_home() -> Result<TempDir, AiFailure> {
    let storage = || failure(ErrorKind::Storage, true);
    let real = PathBuf::from(std::env::var_os("HOME").ok_or_else(storage)?).join(".codex");
    let home = tempfile::tempdir().map_err(|_| storage())?;
    for name in ["auth.json", "auth.lock"] {
        symlink(real.join(name), home.path().join(name)).map_err(|_| storage())?;
    }
    Ok(home)
}

fn codex_args<'a>(work: &'a Path, schema: &'a Path) -> Result<Vec<&'a str>, AiFailure> {
    let work = work
        .to_str()
        .ok_or_else(|| failure(ErrorKind::Storage, false))?;
    let schema = schema
        .to_str()
        .ok_or_else(|| failure(ErrorKind::Storage, false))?;
    let mut args = vec![
        "exec",
        // `apply_patch` không tắt được và đọc file để đối chiếu, nên cấm đọc mọi
        // thứ ngoài phần hệ thống mà Codex luôn mở. Không dùng kèm `--sandbox`.
        "-c",
        r#"default_permissions="readclue""#,
        "-c",
        r#"permissions.readclue.filesystem={":root"="deny"}"#,
        "-c",
        r#"approval_policy="never""#,
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--skip-git-repo-check",
        "--web-search",
        "disabled",
        "--no-subagents",
        "-c",
        "project_doc_max_bytes=0",
        // Không kê skill của người dùng (kể cả `~/.agents/skills`) vào lời nhắc.
        "-c",
        "skills.include_instructions=false",
        "--output-schema",
        schema,
        "--json",
        "-m",
        "gpt-6.2-sol",
        "--effort",
        "low",
        "-C",
        work,
    ];
    for feature in CODEX_DISABLED {
        args.extend(["--disable", feature]);
    }
    args.push("-");
    Ok(args)
}

fn claude_status(output: &Output) -> EngineState {
    match serde_json::from_str::<Value>(&output.stdout)
        .ok()
        .and_then(|value| value.get("loggedIn")?.as_bool())
    {
        Some(false) => EngineState::SignedOut,
        Some(true) if output.success => EngineState::Ready,
        _ => EngineState::Unknown,
    }
}

fn codex_status(output: &Output) -> EngineState {
    match (output.success, output.stdout.trim(), output.stderr.trim()) {
        (true, "Logged in using ChatGPT", "") | (true, "", "Logged in using ChatGPT") => {
            EngineState::Ready
        }
        (false, "Not logged in", "") | (false, "", "Not logged in") => EngineState::SignedOut,
        _ => EngineState::Unknown,
    }
}

#[derive(Deserialize)]
struct ClaudeResult<'a> {
    is_error: bool,
    #[serde(borrow)]
    structured_output: &'a RawValue,
}

fn claude_reply(stdout: &str) -> Result<String, AiFailure> {
    let mut result = None;
    for line in stdout.lines().filter(|line| !line.trim().is_empty()) {
        let event: Value = serde_json::from_str(line).map_err(|_| bad_output())?;
        if event["type"] == "assistant"
            && event["message"]["content"]
                .as_array()
                .is_some_and(|blocks| {
                    blocks.iter().any(|block| {
                        block["type"] == "tool_use" && block["name"] != "StructuredOutput"
                    })
                })
        {
            return Err(failure(ErrorKind::Refused, false));
        }
        if event["type"] == "result" {
            let output: ClaudeResult<'_> = serde_json::from_str(line).map_err(|_| bad_output())?;
            if result.is_some()
                || output.is_error
                || !output.structured_output.get().starts_with('{')
            {
                return Err(bad_output());
            }
            result = Some(output.structured_output.get().to_owned());
        }
    }
    result.ok_or_else(bad_output)
}

/// Vì app tắt `code_mode_host`, codex-cli 0.180.0 báo một cảnh báo trước khi
/// trả lời. Chỉ đúng mục đó được bỏ qua; mục lạ khác vẫn là từ chối.
fn is_code_mode_warning(event: &Value) -> bool {
    let item = &event["item"];
    event["type"] == "item.completed"
        && item["severity"] == "warning"
        && item["message"].as_str().is_some_and(|message| {
            message.starts_with("Code Mode is unavailable because code-mode host is disabled.")
        })
}

fn codex_reply(stdout: &str) -> Result<String, AiFailure> {
    let mut message = None;
    let mut completed = false;
    for event in stdout.lines().filter(|line| !line.trim().is_empty()) {
        let event: Value = serde_json::from_str(event).map_err(|_| bad_output())?;
        match event["type"].as_str() {
            Some("item.started" | "item.updated" | "item.completed") => {
                let item = &event["item"];
                match item["type"].as_str() {
                    Some("agent_message") if event["type"] == "item.completed" && !completed => {
                        message = item["text"].as_str().map(str::to_owned);
                    }
                    Some("reasoning" | "agent_message") => {}
                    Some("error") if is_code_mode_warning(&event) => {}
                    _ => return Err(failure(ErrorKind::Refused, false)),
                }
            }
            Some("turn.completed") if !completed => completed = true,
            Some("thread.started" | "turn.started") if !completed => {}
            _ => return Err(bad_output()),
        }
    }
    let message = message.filter(|_| completed).ok_or_else(bad_output)?;
    let parsed: Value = serde_json::from_str(&message).map_err(|_| bad_output())?;
    if !parsed.is_object() {
        return Err(bad_output());
    }
    // Giữ nguyên JSON để bộ lọc còn phát hiện khóa lặp.
    Ok(message)
}

fn bad_output() -> AiFailure {
    failure(ErrorKind::BadModelOutput, true)
}
