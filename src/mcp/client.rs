use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

pub struct MCPClient {
    process: Mutex<Option<Child>>,
    stdin: Mutex<Option<tokio::process::ChildStdin>>,
    name: String,
    command: String,
    args: Vec<String>,
    request_id: Mutex<u64>,
    pending_responses:
        std::sync::Arc<tokio::sync::Mutex<HashMap<String, tokio::sync::oneshot::Sender<Value>>>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct JSONRPCRequest {
    jsonrpc: String,
    id: u64,
    method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize)]
struct JSONRPCResponse {
    id: Option<u64>,
    result: Option<Value>,
    error: Option<JSONRPCError>,
}

#[derive(Debug, Serialize, Deserialize)]
struct JSONRPCError {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl MCPClient {
    pub fn new(name: String, command: String, args: Vec<String>) -> Self {
        Self {
            process: Mutex::new(None),
            stdin: Mutex::new(None),
            name,
            command,
            args,
            request_id: Mutex::new(0),
            pending_responses: std::sync::Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub async fn connect(&self) -> Result<(), String> {
        let mut child = Command::new(&self.command)
            .args(&self.args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::inherit())
            .spawn()
            .map_err(|e| format!("Failed to start MCP server '{}': {}", self.name, e))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to capture stdin".to_string())?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to capture stdout".to_string())?;

        *self.process.lock().await = Some(child);
        *self.stdin.lock().await = Some(stdin);

        let reader = BufReader::new(stdout);
        let pending = self.pending_responses.clone();
        let name = self.name.clone();

        tokio::spawn(async move {
            let mut lines = reader.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Ok(response) = serde_json::from_str::<JSONRPCResponse>(&line) {
                    if let Some(id) = response.id {
                        let key = format!("{}-{}", name, id);
                        let mut pending_lock = pending.lock().await;
                        if let Some(sender) = pending_lock.remove(&key) {
                            let val = response.result.unwrap_or(json!(null));
                            let _ = sender.send(val);
                        }
                    }
                }
            }
        });

        self.send_request(
            "initialize",
            Some(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {
                    "name": "sett",
                    "version": "0.1.0"
                }
            })),
        )
        .await?;

        Ok(())
    }

    async fn send_request(&self, method: &str, params: Option<Value>) -> Result<Value, String> {
        let mut id_lock = self.request_id.lock().await;
        *id_lock += 1;
        let id = *id_lock;
        drop(id_lock);

        let request = JSONRPCRequest {
            jsonrpc: "2.0".into(),
            id,
            method: method.into(),
            params,
        };

        let (tx, rx) = tokio::sync::oneshot::channel();
        let key = format!("{}-{}", self.name, id);
        self.pending_responses.lock().await.insert(key.clone(), tx);

        let json_str =
            serde_json::to_string(&request).map_err(|e| format!("Serialization error: {}", e))?;

        let mut stdin = self.stdin.lock().await;
        let stdin_stream = stdin
            .as_mut()
            .ok_or_else(|| "MCP server not connected".to_string())?;

        stdin_stream
            .write_all(format!("{}\n", json_str).as_bytes())
            .await
            .map_err(|e| format!("Failed to write to MCP server stdin: {}", e))?;

        stdin_stream
            .flush()
            .await
            .map_err(|e| format!("Failed to flush MCP server stdin: {}", e))?;
        let _ = stdin_stream;
        let _ = stdin;

        let result = tokio::time::timeout(std::time::Duration::from_secs(30), rx)
            .await
            .map_err(|_| "MCP request timed out".to_string())?
            .map_err(|_| "MCP response channel closed".to_string())?;

        Ok(result)
    }

    pub async fn list_tools(&self) -> Result<Vec<MCPToolDescription>, String> {
        let result = self.send_request("tools/list", None).await?;
        let tools = result
            .get("tools")
            .and_then(|t| t.as_array())
            .ok_or_else(|| "Invalid tools/list response".to_string())?;

        let mut descriptions = Vec::new();
        for tool in tools {
            descriptions.push(MCPToolDescription {
                name: tool
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                description: tool
                    .get("description")
                    .and_then(|d| d.as_str())
                    .unwrap_or("")
                    .to_string(),
                input_schema: tool
                    .get("inputSchema")
                    .or_else(|| tool.get("parameters"))
                    .cloned()
                    .unwrap_or(json!({})),
            });
        }

        Ok(descriptions)
    }

    pub async fn call_tool(
        &self,
        name: &str,
        arguments: Value,
    ) -> Result<Vec<MCPToolContent>, String> {
        let result = self
            .send_request(
                "tools/call",
                Some(json!({
                    "name": name,
                    "arguments": arguments
                })),
            )
            .await?;

        let content = result
            .get("content")
            .and_then(|c| c.as_array())
            .ok_or_else(|| "Invalid tools/call response".to_string())?;

        let mut contents = Vec::new();
        for item in content {
            contents.push(MCPToolContent {
                type_field: item
                    .get("type")
                    .and_then(|t| t.as_str())
                    .unwrap_or("text")
                    .to_string(),
                text: item
                    .get("text")
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string(),
            });
        }

        Ok(contents)
    }
}

#[derive(Debug, Clone)]
pub struct MCPToolDescription {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Debug, Clone)]
pub struct MCPToolContent {
    pub type_field: String,
    pub text: String,
}

impl Drop for MCPClient {
    fn drop(&mut self) {
        let process = self.process.get_mut();
        if let Some(child) = process {
            let _ = child.start_kill();
        }
    }
}
