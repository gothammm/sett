use super::ToolResult;
use crate::tools::Tool;
use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::process::Command;

pub struct BashTool;

#[async_trait]
impl Tool for BashTool {
    fn name(&self) -> &str {
        "bash"
    }

    fn description(&self) -> &str {
        "Execute a bash command in the shell. Returns stdout, stderr, and exit code."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "The bash command to execute"
                },
                "description": {
                    "type": "string",
                    "description": "Clear, concise description of what this command does"
                },
                "timeout": {
                    "type": "integer",
                    "description": "Timeout in milliseconds (default: 120000)",
                    "default": 120000
                },
                "workdir": {
                    "type": "string",
                    "description": "Working directory for the command"
                }
            },
            "required": ["command", "description"]
        })
    }

    async fn execute(&self, args: Value) -> ToolResult {
        let command = match args.get("command").and_then(|c| c.as_str()) {
            Some(c) => c.to_string(),
            None => {
                return ToolResult {
                    success: false,
                    output: "Missing 'command' argument".into(),
                    data: None,
                };
            }
        };

        let _description = args
            .get("description")
            .and_then(|d| d.as_str())
            .unwrap_or("Execute bash command");

        let timeout_ms = args
            .get("timeout")
            .and_then(|t| t.as_u64())
            .unwrap_or(120000);

        let workdir = args.get("workdir").and_then(|w| w.as_str());

        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = Command::new("cmd");
            c.args(["/C", &command]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", &command]);
            c
        };

        if let Some(dir) = workdir {
            cmd.current_dir(dir);
        }

        let result = tokio::time::timeout(
            std::time::Duration::from_millis(timeout_ms),
            cmd.output(),
        )
        .await;

        match result {
            Ok(Ok(output)) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let exit_code = output.status.code().unwrap_or(-1);
                let success = output.status.success();

                let mut full_output = String::new();
                if !stdout.is_empty() {
                    full_output.push_str(&stdout);
                }
                if !stderr.is_empty() {
                    if !full_output.is_empty() {
                        full_output.push('\n');
                    }
                    full_output.push_str(&stderr);
                }

                ToolResult {
                    success,
                    output: full_output,
                    data: Some(json!({
                        "exit_code": exit_code,
                        "stdout": stdout,
                        "stderr": stderr,
                        "success": success,
                    })),
                }
            }
            Ok(Err(e)) => ToolResult {
                success: false,
                output: format!("Command failed to execute: {}", e),
                data: None,
            },
            Err(_) => ToolResult {
                success: false,
                output: format!("Command timed out after {}ms", timeout_ms),
                data: None,
            },
        }
    }
}
