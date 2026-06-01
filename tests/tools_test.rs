use serde_json::json;
use sett::tools::{bash::BashTool, filesystem::FileSystemTool, Tool, ToolRegistry};
use tempfile::TempDir;

#[tokio::test]
async fn test_bash_tool_name() {
    let tool = BashTool;
    assert_eq!(tool.name(), "bash");
}

#[tokio::test]
async fn test_bash_tool_description() {
    let tool = BashTool;
    assert!(!tool.description().is_empty());
}

#[tokio::test]
async fn test_bash_tool_parameters() {
    let tool = BashTool;
    let params = tool.parameters();
    assert!(params.is_object());
    let props = params["properties"].as_object().unwrap();
    assert!(props.contains_key("command"));
    assert!(props.contains_key("description"));
    assert!(props.contains_key("timeout"));
    assert!(props.contains_key("workdir"));
}

#[tokio::test]
async fn test_bash_tool_definition() {
    let tool = BashTool;
    let def = tool.definition();
    assert_eq!(def.type_field, "function");
    assert_eq!(def.function.name, "bash");
    assert!(!def.function.description.is_empty());
}

#[tokio::test]
async fn test_bash_tool_execute_simple() {
    let tool = BashTool;
    let args = json!({
        "command": "echo hello",
        "description": "Test echo"
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("hello"));
}

#[tokio::test]
async fn test_bash_tool_execute_with_exit_code() {
    let tool = BashTool;
    let args = json!({
        "command": "exit 1",
        "description": "Test exit code"
    });
    let result = tool.execute(args).await;
    assert!(!result.success);
    assert!(result.data.is_some());
    let data = result.data.unwrap();
    assert_eq!(data["exit_code"], 1);
}

#[tokio::test]
async fn test_bash_tool_execute_stderr() {
    let tool = BashTool;
    let args = json!({
        "command": "echo error >&2",
        "description": "Test stderr"
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("error"));
}

#[tokio::test]
async fn test_bash_tool_execute_timeout() {
    let tool = BashTool;
    let args = json!({
        "command": "sleep 10",
        "description": "Test timeout",
        "timeout": 100
    });
    let result = tool.execute(args).await;
    assert!(!result.success);
    assert!(result.output.contains("timed out"));
}

#[tokio::test]
async fn test_bash_tool_execute_missing_command() {
    let tool = BashTool;
    let args = json!({
        "description": "Missing command"
    });
    let result = tool.execute(args).await;
    assert!(!result.success);
    assert!(result.output.contains("Missing"));
}

#[tokio::test]
async fn test_bash_tool_execute_with_workdir() {
    let tool = BashTool;
    let args = json!({
        "command": "pwd",
        "description": "Test workdir",
        "workdir": "/tmp"
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    let trimmed = result.output.trim();
    assert!(
        trimmed == "/tmp" || trimmed == "/private/tmp",
        "Expected /tmp or /private/tmp, got: {trimmed}"
    );
}

#[tokio::test]
async fn test_filesystem_tool_name() {
    let tool = FileSystemTool;
    assert_eq!(tool.name(), "filesystem");
}

#[tokio::test]
async fn test_filesystem_tool_description() {
    let tool = FileSystemTool;
    assert!(!tool.description().is_empty());
}

#[tokio::test]
async fn test_filesystem_tool_parameters() {
    let tool = FileSystemTool;
    let params = tool.parameters();
    assert!(params.is_object());
    let props = params["properties"].as_object().unwrap();
    assert!(props.contains_key("operation"));
    assert!(props.contains_key("filePath"));
    assert!(props.contains_key("content"));
}

#[tokio::test]
async fn test_filesystem_tool_write_and_read() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test.txt");

    let tool = FileSystemTool;

    // Write file
    let args = json!({
        "operation": "write",
        "filePath": file_path.to_str().unwrap(),
        "content": "Hello, World!"
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("Successfully wrote"));

    // Read file
    let args = json!({
        "operation": "read",
        "filePath": file_path.to_str().unwrap()
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("Hello, World!"));
}

#[tokio::test]
async fn test_filesystem_tool_edit() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("edit_test.txt");

    let tool = FileSystemTool;

    // Write initial content
    let args = json!({
        "operation": "write",
        "filePath": file_path.to_str().unwrap(),
        "content": "Hello, World!"
    });
    let result = tool.execute(args).await;
    assert!(result.success);

    // Edit content
    let args = json!({
        "operation": "edit",
        "filePath": file_path.to_str().unwrap(),
        "oldString": "World",
        "newString": "Rust"
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("Successfully edited"));

    // Verify edit
    let args = json!({
        "operation": "read",
        "filePath": file_path.to_str().unwrap()
    });
    let result = tool.execute(args).await;
    assert!(result.output.contains("Hello, Rust!"));
}

#[tokio::test]
async fn test_filesystem_tool_edit_not_found() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("edit_test.txt");

    let tool = FileSystemTool;

    // Write initial content
    let args = json!({
        "operation": "write",
        "filePath": file_path.to_str().unwrap(),
        "content": "Hello, World!"
    });
    let result = tool.execute(args).await;
    assert!(result.success);

    // Try to edit with non-existent string
    let args = json!({
        "operation": "edit",
        "filePath": file_path.to_str().unwrap(),
        "oldString": "Nonexistent",
        "newString": "Something"
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("No changes made"));
}

#[tokio::test]
async fn test_filesystem_tool_list() {
    let temp_dir = TempDir::new().unwrap();

    let tool = FileSystemTool;

    // Create some files
    let args = json!({
        "operation": "write",
        "filePath": temp_dir.path().join("file1.txt").to_str().unwrap(),
        "content": "file 1"
    });
    let result = tool.execute(args).await;
    assert!(result.success);

    let args = json!({
        "operation": "write",
        "filePath": temp_dir.path().join("file2.txt").to_str().unwrap(),
        "content": "file 2"
    });
    let result = tool.execute(args).await;
    assert!(result.success);

    // List directory
    let args = json!({
        "operation": "list",
        "dirPath": temp_dir.path().to_str().unwrap()
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("file1.txt"));
    assert!(result.output.contains("file2.txt"));
}

#[tokio::test]
async fn test_filesystem_tool_info() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("info_test.txt");

    let tool = FileSystemTool;

    // Write file
    let args = json!({
        "operation": "write",
        "filePath": file_path.to_str().unwrap(),
        "content": "Hello, World!"
    });
    let result = tool.execute(args).await;
    assert!(result.success);

    // Get file info
    let args = json!({
        "operation": "info",
        "filePath": file_path.to_str().unwrap()
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("is_file"));
    assert!(result.output.contains("size"));
}

#[tokio::test]
async fn test_filesystem_tool_missing_operation() {
    let tool = FileSystemTool;
    let args = json!({});
    let result = tool.execute(args).await;
    assert!(!result.success);
    assert!(result.output.contains("Missing"));
}

#[tokio::test]
async fn test_filesystem_tool_unknown_operation() {
    let tool = FileSystemTool;
    let args = json!({
        "operation": "unknown"
    });
    let result = tool.execute(args).await;
    assert!(!result.success);
    assert!(result.output.contains("Unknown operation"));
}

#[tokio::test]
async fn test_tool_registry_register_and_get() {
    let mut registry = ToolRegistry::new();
    registry.register(Box::new(BashTool));
    registry.register(Box::new(FileSystemTool));

    assert!(registry.get("bash").is_some());
    assert!(registry.get("filesystem").is_some());
    assert!(registry.get("unknown").is_none());
}

#[tokio::test]
async fn test_tool_registry_definitions() {
    let mut registry = ToolRegistry::new();
    registry.register(Box::new(BashTool));
    registry.register(Box::new(FileSystemTool));

    let defs = registry.definitions();
    assert_eq!(defs.len(), 2);
    let names: Vec<&str> = defs.iter().map(|d| d.function.name.as_str()).collect();
    assert!(names.contains(&"bash"));
    assert!(names.contains(&"filesystem"));
}

#[tokio::test]
async fn test_tool_registry_execute() {
    let mut registry = ToolRegistry::new();
    registry.register(Box::new(BashTool));

    let args = json!({
        "command": "echo test",
        "description": "Test command"
    });
    let result = registry.execute("bash", args).await.unwrap();
    assert!(result.success);
    assert!(result.output.contains("test"));
}

#[tokio::test]
async fn test_tool_registry_execute_unknown() {
    let registry = ToolRegistry::new();
    let args = json!({});
    let result = registry.execute("unknown_tool", args).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("Unknown tool"));
}
