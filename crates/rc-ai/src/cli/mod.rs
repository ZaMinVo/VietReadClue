//! CLI đã đăng nhập sẵn. Chỉ nhận đường dẫn tuyệt đối từ bước tìm CLI của app.

mod auth;
mod find;
mod process;

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use rc_contract::{EngineState, ErrorKind};
use serde::Deserialize;
use serde_json::{Value, value::RawValue};
use tempfile::NamedTempFile;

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
}

impl CliEngine {
    pub fn new(kind: CliKind, path: PathBuf) -> Self {
        Self { kind, path }
    }

    /// Chỉ gọi khi mở khu người lớn. Không tự chạy đăng nhập.
    pub fn status(&self, cancel: &CancelFlag) -> EngineState {
        let end = deadline(Duration::from_secs(8));
        let output = match self.kind {
            CliKind::Claude => run(
                &self.path,
                &["auth", "status", "--json"],
                "",
                cancel,
                end,
                None,
            ),
            CliKind::Codex => self
                .verify_codex(cancel, end)
                .and_then(|()| run(&self.path, &["login", "status"], "", cancel, end, None)),
        };
        match output {
            Ok(output) => match self.kind {
                CliKind::Claude => claude_status(&output),
                CliKind::Codex => codex_status(&output),
            },
            Err(AiFailure::App(error)) if error.kind == ErrorKind::CliMissing => {
                EngineState::NotInstalled
            }
            Err(AiFailure::App(error)) if error.kind == ErrorKind::NotInThisBuild => {
                EngineState::NotInThisBuild
            }
            Err(_) => EngineState::Unknown,
        }
    }

    fn verify_codex(&self, cancel: &CancelFlag, end: Instant) -> Result<(), AiFailure> {
        let version = run(&self.path, &["--version"], "", cancel, end, None)?;
        if !version.success || version.stdout.trim() != CODEX_VERSION {
            return Err(failure(ErrorKind::NotInThisBuild, false));
        }
        Ok(())
    }
}

impl Engine for CliEngine {
    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure> {
        let end = deadline(req.timeout);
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
                &req.passage,
                cancel,
                end,
                None,
            )?,
            CliKind::Codex => {
                self.verify_codex(cancel, end)?;
                let schema = NamedTempFile::new().map_err(|_| failure(ErrorKind::Storage, true))?;
                std::fs::write(schema.path(), req.schema)
                    .map_err(|_| failure(ErrorKind::Storage, true))?;
                let work = tempfile::tempdir().map_err(|_| failure(ErrorKind::Storage, true))?;
                let args = codex_args(work.path(), schema.path())?;
                let stdin = format!("{}\n\n{}", req.instructions, req.passage);
                run(&self.path, &args, &stdin, cancel, end, Some(work.path()))?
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

fn codex_args<'a>(work: &'a Path, schema: &'a Path) -> Result<Vec<&'a str>, AiFailure> {
    let work = work
        .to_str()
        .ok_or_else(|| failure(ErrorKind::Storage, false))?;
    let schema = schema
        .to_str()
        .ok_or_else(|| failure(ErrorKind::Storage, false))?;
    let mut args = vec![
        "exec",
        "--sandbox",
        "read-only",
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--skip-git-repo-check",
        "--web-search",
        "disabled",
        "--no-subagents",
        "-c",
        "project_doc_max_bytes=0",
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
