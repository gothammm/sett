use serde_json::json;
use sett::agent::Agent;
use sett::config::Config;
use sett::llm::types::*;
use sett::llm::{LLMError, LLMProvider, StreamEvent};
use sett::tools::ToolRegistry;
use tokio::sync::mpsc;

mod common;

#[tokio::test]
async fn test_full_agent_workflow_mock() {
    use mockall::mock;
    use sett::llm::types::*;
    use sett::llm::{LLMError, StreamEvent};
    use tokio::sync::mpsc;

    mock! {
        pub MockProvider {}

        #[async_trait::async_trait]
        impl LLMProvider for MockProvider {
            fn model(&self) -> &str;
            fn set_model(&mut self, model: String);
            fn set_base_url(&mut self, base_url: String);
            async fn chat_completion(
                &self,
                request: ChatCompletionRequest,
            ) -> Result<ChatCompletionResponse, LLMError>;
            async fn chat_completion_stream(
                &self,
                request: ChatCompletionRequest,
            ) -> Result<mpsc::UnboundedReceiver<StreamEvent>, LLMError>;
        }
    }

    let mut provider = MockMockProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider.expect_chat_completion().returning(|_| {
        Ok(ChatCompletionResponse {
            choices: vec![Choice {
                message: ChatMessage {
                    role: "assistant".into(),
                    content: Some("I've completed the task.".into()),
                    tool_calls: None,
                    tool_call_id: None,
                    name: None,
                },
                delta: None,
                finish_reason: Some("stop".into()),
            }],
            usage: Some(Usage {
                prompt_tokens: 100,
                completion_tokens: 50,
                total_tokens: 150,
            }),
        })
    });

    let registry = ToolRegistry::new();
    let mut agent = Agent::new(Box::new(provider), registry, None);

    let result = agent.send_message("Help me with a task").await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "I've completed the task.");
}

#[test]
fn test_config_loading_with_temp_file() {
    use std::fs;
    use tempfile::TempDir;

    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("sett.yaml");

    let yaml_content = r#"
model:
  provider: openrouter
  model: gpt-4o
  api_key: test-key
  base_url: https://custom.api.com

mcp_servers:
  - name: filesystem
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-filesystem"
      - "."
"#;

    fs::write(&config_path, yaml_content).unwrap();

    let content = fs::read_to_string(&config_path).unwrap();
    let config: Config = serde_yaml::from_str(&content).unwrap();

    assert_eq!(config.model.provider, "openrouter");
    assert_eq!(config.model.model, "gpt-4o");
    assert_eq!(config.model.api_key.as_deref(), Some("test-key"));
    assert_eq!(
        config.model.base_url.as_deref(),
        Some("https://custom.api.com")
    );
    assert_eq!(config.mcp_servers.len(), 1);
    assert_eq!(config.mcp_servers[0].name, "filesystem");
}

#[test]
fn test_tool_registry_with_multiple_tools() {
    use sett::tools::{bash::BashTool, filesystem::FileSystemTool};

    let mut registry = ToolRegistry::new();

    // Register tools
    registry.register(Box::new(BashTool));
    registry.register(Box::new(FileSystemTool));

    // Verify all tools are registered
    let definitions = registry.definitions();
    assert_eq!(definitions.len(), 2);

    let tool_names: Vec<&str> = definitions
        .iter()
        .map(|d| d.function.name.as_str())
        .collect();
    assert!(tool_names.contains(&"bash"));
    assert!(tool_names.contains(&"filesystem"));
}

#[tokio::test]
async fn test_bash_tool_real_execution() {
    use sett::tools::bash::BashTool;
    use sett::tools::Tool;

    let tool = BashTool;
    let args = json!({
        "command": "echo 'Hello from Sett'",
        "description": "Test bash execution"
    });

    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("Hello from Sett"));
}

#[tokio::test]
async fn test_filesystem_tool_real_operations() {
    use sett::tools::filesystem::FileSystemTool;
    use sett::tools::Tool;
    use tempfile::TempDir;

    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("integration_test.txt");
    let tool = FileSystemTool;

    // Write
    let args = json!({
        "operation": "write",
        "filePath": file_path.to_str().unwrap(),
        "content": "Integration test content"
    });
    let result = tool.execute(args).await;
    assert!(result.success);

    // Read
    let args = json!({
        "operation": "read",
        "filePath": file_path.to_str().unwrap()
    });
    let result = tool.execute(args).await;
    assert!(result.success);
    assert!(result.output.contains("Integration test content"));

    // Edit
    let args = json!({
        "operation": "edit",
        "filePath": file_path.to_str().unwrap(),
        "oldString": "Integration",
        "newString": "Updated"
    });
    let result = tool.execute(args).await;
    assert!(result.success);

    // Verify edit
    let args = json!({
        "operation": "read",
        "filePath": file_path.to_str().unwrap()
    });
    let result = tool.execute(args).await;
    assert!(result.output.contains("Updated test content"));
}

#[test]
fn test_config_default_api_key_fallback() {
    use std::env;
    use tempfile::TempDir;

    // Create a temp directory to use as HOME
    let temp_dir = TempDir::new().unwrap();
    env::set_var("HOME", temp_dir.path());

    // Set env var
    env::set_var("OPENROUTER_API_KEY", "env_test_key");

    let config = Config::default();
    let key = config.api_key();

    assert_eq!(key.as_deref(), Some("env_test_key"));

    // Cleanup
    env::remove_var("OPENROUTER_API_KEY");
    env::remove_var("HOME");
}

#[tokio::test]
async fn test_agent_with_real_tools_mock_llm() {
    use mockall::mock;
    use sett::llm::types::*;
    use sett::llm::{LLMError, StreamEvent};
    use sett::tools::bash::BashTool;
    use tokio::sync::mpsc;

    mock! {
        pub TestLLM {}

        #[async_trait::async_trait]
        impl LLMProvider for TestLLM {
            fn model(&self) -> &str;
            fn set_model(&mut self, model: String);
            fn set_base_url(&mut self, base_url: String);
            async fn chat_completion(
                &self,
                request: ChatCompletionRequest,
            ) -> Result<ChatCompletionResponse, LLMError>;
            async fn chat_completion_stream(
                &self,
                request: ChatCompletionRequest,
            ) -> Result<mpsc::UnboundedReceiver<StreamEvent>, LLMError>;
        }
    }

    let mut provider = MockTestLLM::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider.expect_chat_completion().returning(|_| {
        Ok(ChatCompletionResponse {
            choices: vec![Choice {
                message: ChatMessage {
                    role: "assistant".into(),
                    content: Some("Task completed successfully.".into()),
                    tool_calls: None,
                    tool_call_id: None,
                    name: None,
                },
                delta: None,
                finish_reason: Some("stop".into()),
            }],
            usage: Some(Usage {
                prompt_tokens: 50,
                completion_tokens: 25,
                total_tokens: 75,
            }),
        })
    });

    let mut registry = ToolRegistry::new();
    registry.register(Box::new(BashTool));

    let mut agent = Agent::new(Box::new(provider), registry, None);

    let result = agent.send_message("Execute a command").await;
    assert!(result.is_ok());
}

#[test]
fn test_config_yaml_comprehensive() {
    let yaml = r#"
model:
  provider: anthropic
  model: claude-3-5-sonnet
  api_key: sk-ant-xxx
  base_url: https://api.anthropic.com

mcp_servers:
  - name: filesystem
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-filesystem"
      - "."
  - name: github
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-github"
    "#;

    let config: Config = serde_yaml::from_str(yaml).unwrap();

    assert_eq!(config.model.provider, "anthropic");
    assert_eq!(config.model.model, "claude-3-5-sonnet");
    assert_eq!(config.model.api_key.as_deref(), Some("sk-ant-xxx"));
    assert_eq!(
        config.model.base_url.as_deref(),
        Some("https://api.anthropic.com")
    );
    assert_eq!(config.mcp_servers.len(), 2);
    assert_eq!(config.mcp_servers[0].name, "filesystem");
    assert_eq!(config.mcp_servers[1].name, "github");
}
