use super::ToolResult;
use crate::tools::Tool;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use tokio::fs;
use tokio::io::AsyncWriteExt;

pub struct FileSystemTool;

#[async_trait]
impl Tool for FileSystemTool {
    fn name(&self) -> &str {
        "filesystem"
    }

    fn description(&self) -> &str {
        "Read, write, edit, and manage files on the filesystem. Supports operations: read, read_multiple, write, edit, list, glob, grep, info, tree"
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["read", "read_multiple", "write", "edit", "list", "glob", "grep", "info", "tree"],
                    "description": "The filesystem operation to perform"
                },
                "filePath": {
                    "type": "string",
                    "description": "Path to the file (required for read, write, edit, info)"
                },
                "paths": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "Array of file paths (required for read_multiple)"
                },
                "content": {
                    "type": "string",
                    "description": "Content to write (required for write)"
                },
                "oldString": {
                    "type": "string",
                    "description": "Text to replace (required for edit)"
                },
                "newString": {
                    "type": "string",
                    "description": "Replacement text (required for edit)"
                },
                "dirPath": {
                    "type": "string",
                    "description": "Directory path (required for list)"
                },
                "pattern": {
                    "type": "string",
                    "description": "Glob or grep pattern (required for glob, grep)"
                },
                "path": {
                    "type": "string",
                    "description": "Base path for glob/grep/tree"
                },
                "depth": {
                    "type": "integer",
                    "description": "Max depth for tree"
                },
                "offset": {
                    "type": "integer",
                    "description": "Line offset for read"
                },
                "limit": {
                    "type": "integer",
                    "description": "Max lines for read"
                }
            },
            "required": ["operation"]
        })
    }

    async fn execute(&self, args: Value) -> ToolResult {
        let operation = match args.get("operation").and_then(|o| o.as_str()) {
            Some(op) => op,
            None => {
                return ToolResult {
                    success: false,
                    output: "Missing 'operation' argument".into(),
                    data: None,
                };
            }
        };

        match operation {
            "read" => op_read(&args).await,
            "read_multiple" => op_read_multiple(&args).await,
            "write" => op_write(&args).await,
            "edit" => op_edit(&args).await,
            "list" => op_list(&args).await,
            "glob" => op_glob(&args).await,
            "grep" => op_grep(&args).await,
            "info" => op_info(&args).await,
            "tree" => op_tree(&args).await,
            _ => ToolResult {
                success: false,
                output: format!("Unknown operation: {}", operation),
                data: None,
            },
        }
    }
}

async fn op_read(args: &Value) -> ToolResult {
    let file_path = match args.get("filePath").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return err("Missing 'filePath' argument"),
    };

    let offset = args.get("offset").and_then(|o| o.as_u64()).unwrap_or(0);
    let limit = args.get("limit").and_then(|l| l.as_u64());

    match read_file(file_path, offset, limit).await {
        Ok(content) => ok(content),
        Err(e) => err(&e),
    }
}

async fn op_read_multiple(args: &Value) -> ToolResult {
    let paths = match args.get("paths").and_then(|p| p.as_array()) {
        Some(p) => p,
        None => return err("Missing 'paths' argument"),
    };

    let mut results = Vec::new();
    for path in paths {
        let p = path.as_str().unwrap_or("");
        match read_file(p, 0, None).await {
            Ok(content) => {
                results.push(json!({"path": p, "content": content, "success": true}));
            }
            Err(e) => {
                results.push(json!({"path": p, "error": e, "success": false}));
            }
        }
    }

    let output = serde_json::to_string_pretty(&results).unwrap_or_default();
    ok(output)
}

async fn op_write(args: &Value) -> ToolResult {
    let file_path = match args.get("filePath").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return err("Missing 'filePath' argument"),
    };

    let content = match args.get("content").and_then(|c| c.as_str()) {
        Some(c) => c,
        None => return err("Missing 'content' argument"),
    };

    match write_file(file_path, content).await {
        Ok(_) => ok(format!(
            "Successfully wrote {} bytes to {}",
            content.len(),
            file_path
        )),
        Err(e) => err(&e),
    }
}

async fn op_edit(args: &Value) -> ToolResult {
    let file_path = match args.get("filePath").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return err("Missing 'filePath' argument"),
    };

    let old_string = match args.get("oldString").and_then(|s| s.as_str()) {
        Some(s) => s,
        None => return err("Missing 'oldString' argument"),
    };

    let new_string = match args.get("newString").and_then(|s| s.as_str()) {
        Some(s) => s,
        None => return err("Missing 'newString' argument"),
    };

    match edit_file(file_path, old_string, new_string).await {
        Ok(changed) => {
            if changed {
                ok(format!("Successfully edited {}", file_path))
            } else {
                ok("No changes made: oldString not found in file".into())
            }
        }
        Err(e) => err(&e),
    }
}

async fn op_list(args: &Value) -> ToolResult {
    let dir_path = match args.get("dirPath").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return err("Missing 'dirPath' argument"),
    };

    match list_dir(dir_path).await {
        Ok(entries) => {
            let output = entries.join("\n");
            ok(output)
        }
        Err(e) => err(&e),
    }
}

async fn op_glob(args: &Value) -> ToolResult {
    let pattern = match args.get("pattern").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return err("Missing 'pattern' argument"),
    };

    let path = args.get("path").and_then(|p| p.as_str()).unwrap_or(".");

    let output = tokio::process::Command::new("find")
        .arg(path)
        .arg("-name")
        .arg(pattern)
        .output()
        .await;

    match output {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout);
            let files: Vec<&str> = stdout.lines().filter(|l| !l.is_empty()).collect();
            if files.is_empty() {
                ok("No files found".into())
            } else {
                ok(files.join("\n"))
            }
        }
        Err(e) => err(&format!("Glob failed: {}", e)),
    }
}

async fn op_grep(args: &Value) -> ToolResult {
    let pattern = match args.get("pattern").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return err("Missing 'pattern' argument"),
    };

    let path = args.get("path").and_then(|p| p.as_str()).unwrap_or(".");

    let output = tokio::process::Command::new("rg")
        .arg("-n")
        .arg(pattern)
        .arg(path)
        .output()
        .await;

    match output {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout);
            let stderr = String::from_utf8_lossy(&o.stderr);
            if !stdout.is_empty() {
                ok(stdout.to_string())
            } else if !stderr.is_empty() {
                err(stderr.trim())
            } else {
                ok("No matches found".into())
            }
        }
        Err(_) => {
            let output = tokio::process::Command::new("grep")
                .arg("-rn")
                .arg(pattern)
                .arg(path)
                .output()
                .await;

            match output {
                Ok(o) => {
                    let stdout = String::from_utf8_lossy(&o.stdout);
                    if stdout.is_empty() {
                        ok("No matches found".into())
                    } else {
                        ok(stdout.to_string())
                    }
                }
                Err(e) => err(&format!("Grep failed: {}", e)),
            }
        }
    }
}

async fn op_info(args: &Value) -> ToolResult {
    let file_path = match args.get("filePath").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return err("Missing 'filePath' argument"),
    };

    match fs::metadata(file_path).await {
        Ok(meta) => {
            let info = json!({
                "path": file_path,
                "size": meta.len(),
                "is_file": meta.is_file(),
                "is_dir": meta.is_dir(),
                "is_symlink": meta.is_symlink(),
                "permissions": format!("{:o}", meta.permissions().mode() & 0o777),
            });
            ok(serde_json::to_string_pretty(&info).unwrap_or_default())
        }
        Err(e) => err(&format!("Failed to get file info: {}", e)),
    }
}

async fn op_tree(args: &Value) -> ToolResult {
    let path = args.get("path").and_then(|p| p.as_str()).unwrap_or(".");
    let depth = args.get("depth").and_then(|d| d.as_u64()).unwrap_or(3);

    let output = tokio::process::Command::new("find")
        .arg(path)
        .arg("-maxdepth")
        .arg(depth.to_string())
        .output()
        .await;

    match output {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout);
            ok(stdout.to_string())
        }
        Err(e) => err(&format!("Tree failed: {}", e)),
    }
}

async fn read_file(path: &str, offset: u64, limit: Option<u64>) -> Result<String, String> {
    let content = fs::read_to_string(path)
        .await
        .map_err(|e| format!("Failed to read {}: {}", path, e))?;

    let lines: Vec<&str> = content.lines().collect();
    let offset_us = offset as usize;

    if offset_us >= lines.len() {
        return Ok("".into());
    }

    let result: String = match limit {
        Some(l) => lines
            .iter()
            .skip(offset_us)
            .take(l as usize)
            .enumerate()
            .map(|(i, line)| format!("{}: {}", offset_us + i + 1, line))
            .collect::<Vec<_>>()
            .join("\n"),
        None => lines
            .iter()
            .skip(offset_us)
            .enumerate()
            .map(|(i, line)| format!("{}: {}", offset_us + i + 1, line))
            .collect::<Vec<_>>()
            .join("\n"),
    };

    Ok(result)
}

async fn write_file(path: &str, content: &str) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create directory {}: {}", parent.display(), e))?;
    }

    let mut file = fs::File::create(path)
        .await
        .map_err(|e| format!("Failed to create {}: {}", path, e))?;

    file.write_all(content.as_bytes())
        .await
        .map_err(|e| format!("Failed to write to {}: {}", path, e))?;

    Ok(())
}

async fn edit_file(path: &str, old_string: &str, new_string: &str) -> Result<bool, String> {
    let content = fs::read_to_string(path)
        .await
        .map_err(|e| format!("Failed to read {}: {}", path, e))?;

    if !content.contains(old_string) {
        return Ok(false);
    }

    let new_content = content.replace(old_string, new_string);
    let mut file = fs::File::create(path)
        .await
        .map_err(|e| format!("Failed to write {}: {}", path, e))?;

    file.write_all(new_content.as_bytes())
        .await
        .map_err(|e| format!("Failed to write {}: {}", path, e))?;

    Ok(true)
}

async fn list_dir(path: &str) -> Result<Vec<String>, String> {
    let mut entries = fs::read_dir(path)
        .await
        .map_err(|e| format!("Failed to read directory {}: {}", path, e))?;

    let mut result = Vec::new();
    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|e| format!("Failed to read entry: {}", e))?
    {
        let file_name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry
            .file_type()
            .await
            .map(|ft| ft.is_dir())
            .unwrap_or(false);
        if is_dir {
            result.push(format!("{}/", file_name));
        } else {
            result.push(file_name);
        }
    }
    result.sort();
    Ok(result)
}

fn ok(output: String) -> ToolResult {
    ToolResult {
        success: true,
        output,
        data: None,
    }
}

fn err(msg: &str) -> ToolResult {
    ToolResult {
        success: false,
        output: msg.to_string(),
        data: None,
    }
}
