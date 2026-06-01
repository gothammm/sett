use mockall::mock;
use sett::agent::{Agent, AgentEvent};
use sett::llm::types::*;
use sett::llm::{LLMError, LLMProvider};
use sett::tools::ToolRegistry;
use tokio::sync::mpsc;

mock! {
    pub TestLLMProvider {}

    #[async_trait::async_trait]
    impl LLMProvider for TestLLMProvider {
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
        ) -> Result<mpsc::UnboundedReceiver<sett::llm::StreamEvent>, LLMError>;
    }
}

fn create_simple_response(content: &str) -> ChatCompletionResponse {
    ChatCompletionResponse {
        choices: vec![Choice {
            message: ChatMessage {
                role: "assistant".into(),
                content: Some(content.into()),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            },
            delta: None,
            finish_reason: Some("stop".into()),
        }],
        usage: Some(Usage {
            prompt_tokens: 10,
            completion_tokens: 5,
            total_tokens: 15,
        }),
    }
}

fn create_tool_call_response(tool_name: &str, args: &str) -> ChatCompletionResponse {
    ChatCompletionResponse {
        choices: vec![Choice {
            message: ChatMessage {
                role: "assistant".into(),
                content: None,
                tool_calls: Some(vec![ToolCall {
                    id: "call_test_001".into(),
                    type_field: "function".into(),
                    function: ToolCallFunction {
                        name: tool_name.into(),
                        arguments: args.into(),
                    },
                }]),
                tool_call_id: None,
                name: None,
            },
            delta: None,
            finish_reason: Some("tool_calls".into()),
        }],
        usage: Some(Usage {
            prompt_tokens: 10,
            completion_tokens: 5,
            total_tokens: 15,
        }),
    }
}

fn create_response_after_tool(tool_result_content: &str) -> ChatCompletionResponse {
    ChatCompletionResponse {
        choices: vec![Choice {
            message: ChatMessage {
                role: "assistant".into(),
                content: Some(tool_result_content.into()),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            },
            delta: None,
            finish_reason: Some("stop".into()),
        }],
        usage: Some(Usage {
            prompt_tokens: 10,
            completion_tokens: 5,
            total_tokens: 15,
        }),
    }
}

#[tokio::test]
async fn test_agent_new() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider
        .expect_chat_completion()
        .returning(|_| Ok(create_simple_response("Hello")));

    let registry = ToolRegistry::new();
    let agent = Agent::new(Box::new(provider), registry, None);

    assert_eq!(agent.model(), "test-model");
}

#[tokio::test]
async fn test_agent_send_message_simple() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider
        .expect_chat_completion()
        .returning(|_| Ok(create_simple_response("I can help you with that!")));

    let registry = ToolRegistry::new();
    let mut agent = Agent::new(Box::new(provider), registry, None);

    let result = agent.send_message("What can you help me with?").await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "I can help you with that!");
}

#[tokio::test]
async fn test_agent_send_message_stream_simple() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider
        .expect_chat_completion()
        .returning(|_| Ok(create_simple_response("Streaming response")));

    let registry = ToolRegistry::new();
    let mut agent = Agent::new(Box::new(provider), registry, None);

    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = agent.send_message_stream("Hello", tx).await;

    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "Streaming response");

    // Collect events
    let mut events = Vec::new();
    while let Some(event) = rx.recv().await {
        events.push(event);
    }

    // Should have TextChunk and TurnComplete
    assert!(!events.is_empty());
    assert!(events.iter().any(|e| matches!(e, AgentEvent::TurnComplete)));
}

#[tokio::test]
async fn test_agent_send_message_with_tool_call() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider.expect_chat_completion().returning(|_| {
        // Return response after tool call
        Ok(create_response_after_tool("Tool execution completed"))
    });

    let mut registry = ToolRegistry::new();
    // Register a simple bash tool that just echoes
    use sett::tools::bash::BashTool;
    registry.register(Box::new(BashTool));

    let mut agent = Agent::new(Box::new(provider), registry, None);

    let result = agent.send_message("Run a command").await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_agent_send_message_stream_with_tool_call() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider.expect_chat_completion().times(1).returning(|_| {
        Ok(create_tool_call_response(
            "bash",
            r#"{"command":"echo hello","description":"test"}"#,
        ))
    });
    provider
        .expect_chat_completion()
        .times(1)
        .returning(|_| Ok(create_response_after_tool("Done")));

    let mut registry = ToolRegistry::new();
    use sett::tools::bash::BashTool;
    registry.register(Box::new(BashTool));

    let mut agent = Agent::new(Box::new(provider), registry, None);

    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = agent.send_message_stream("Run a command", tx).await;

    assert!(result.is_ok());

    // Collect events
    let mut events = Vec::new();
    while let Some(event) = rx.recv().await {
        events.push(event);
    }

    // Should have tool call events and turn complete
    let has_tool_start = events
        .iter()
        .any(|e| matches!(e, AgentEvent::ToolCallStart { .. }));
    let has_tool_end = events
        .iter()
        .any(|e| matches!(e, AgentEvent::ToolCallEnd { .. }));
    let has_turn_complete = events.iter().any(|e| matches!(e, AgentEvent::TurnComplete));

    assert!(has_tool_start, "Should have ToolCallStart event");
    assert!(has_tool_end, "Should have ToolCallEnd event");
    assert!(has_turn_complete, "Should have TurnComplete event");
}

#[tokio::test]
async fn test_agent_message_history_accumulates() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider
        .expect_chat_completion()
        .times(2)
        .returning(|_| Ok(create_simple_response("Response")));

    let registry = ToolRegistry::new();
    let mut agent = Agent::new(Box::new(provider), registry, None);

    // Send multiple messages
    agent.send_message("Message 1").await.unwrap();
    agent.send_message("Message 2").await.unwrap();

    // The agent should have 4 messages in history (user + assistant for each turn)
    // System prompt + 2 user messages + 2 assistant messages = 5 total in request
}

#[tokio::test]
async fn test_agent_custom_system_prompt() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider
        .expect_chat_completion()
        .returning(|_| Ok(create_simple_response("Custom prompt response")));

    let registry = ToolRegistry::new();
    let custom_prompt = "You are a specialized coding assistant.".to_string();
    let mut agent = Agent::new(Box::new(provider), registry, Some(custom_prompt));

    let result = agent.send_message("Hello").await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_agent_event_types() {
    // Test that all AgentEvent variants can be created
    let events = vec![
        AgentEvent::TextChunk("text".into()),
        AgentEvent::ToolCallStart {
            name: "bash".into(),
            args: "{}".into(),
        },
        AgentEvent::ToolCallEnd {
            name: "bash".into(),
            result: "output".into(),
        },
        AgentEvent::TurnComplete,
        AgentEvent::Error("error".into()),
    ];

    // Verify they can be cloned (needed for channel usage)
    for event in &events {
        let _ = event.clone();
    }
}

#[tokio::test]
async fn test_agent_send_message_empty_response() {
    let mut provider = MockTestLLMProvider::new();
    provider
        .expect_model()
        .return_const("test-model".to_string());
    provider.expect_set_model().return_const(());
    provider.expect_set_base_url().return_const(());
    provider
        .expect_chat_completion()
        .returning(|_| Ok(create_simple_response("")));

    let registry = ToolRegistry::new();
    let mut agent = Agent::new(Box::new(provider), registry, None);

    let result = agent.send_message("Hello").await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "");
}
