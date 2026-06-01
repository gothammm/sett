use serde_json::json;
use sett::llm::types::*;

#[test]
fn test_chat_message_system() {
    let msg = ChatMessage::system("You are a helpful assistant");
    assert_eq!(msg.role, "system");
    assert_eq!(msg.content.as_deref(), Some("You are a helpful assistant"));
    assert!(msg.tool_calls.is_none());
    assert!(msg.tool_call_id.is_none());
}

#[test]
fn test_chat_message_user() {
    let msg = ChatMessage::user("Hello world");
    assert_eq!(msg.role, "user");
    assert_eq!(msg.content.as_deref(), Some("Hello world"));
    assert!(msg.tool_calls.is_none());
}

#[test]
fn test_chat_message_assistant_with_content() {
    let msg = ChatMessage::assistant(Some("I can help with that".to_string()));
    assert_eq!(msg.role, "assistant");
    assert_eq!(msg.content.as_deref(), Some("I can help with that"));
}

#[test]
fn test_chat_message_assistant_without_content() {
    let msg = ChatMessage::assistant(None);
    assert_eq!(msg.role, "assistant");
    assert!(msg.content.is_none());
}

#[test]
fn test_chat_message_tool_result() {
    let msg = ChatMessage::tool_result("call_123", "Tool output here");
    assert_eq!(msg.role, "tool");
    assert_eq!(msg.content.as_deref(), Some("Tool output here"));
    assert_eq!(msg.tool_call_id.as_deref(), Some("call_123"));
}

#[test]
fn test_chat_message_serialization_roundtrip() {
    let msg = ChatMessage::user("Test message");
    let json = serde_json::to_string(&msg).unwrap();
    let parsed: ChatMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.role, "user");
    assert_eq!(parsed.content.as_deref(), Some("Test message"));
}

#[test]
fn test_chat_message_with_tool_calls() {
    let msg = ChatMessage {
        role: "assistant".into(),
        content: Some("Let me check that".into()),
        tool_calls: Some(vec![ToolCall {
            id: "call_abc".into(),
            type_field: "function".into(),
            function: ToolCallFunction {
                name: "bash".into(),
                arguments: r#"{"command": "ls"}"#.into(),
            },
        }]),
        tool_call_id: None,
        name: None,
    };

    let json = serde_json::to_string(&msg).unwrap();
    assert!(json.contains("tool_calls"));
    assert!(json.contains("bash"));
}

#[test]
fn test_tool_call_serialization() {
    let tc = ToolCall {
        id: "call_xyz".into(),
        type_field: "function".into(),
        function: ToolCallFunction {
            name: "filesystem".into(),
            arguments: r#"{"operation": "read", "filePath": "/tmp/test"}"#.into(),
        },
    };

    let json = serde_json::to_string(&tc).unwrap();
    let parsed: ToolCall = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.id, "call_xyz");
    assert_eq!(parsed.function.name, "filesystem");
}

#[test]
fn test_tool_definition_serialization() {
    let def = ToolDefinition {
        type_field: "function".into(),
        function: ToolFunction {
            name: "bash".into(),
            description: "Execute bash commands".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": {"type": "string"}
                }
            }),
        },
    };

    let json = serde_json::to_string(&def).unwrap();
    let parsed: ToolDefinition = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.function.name, "bash");
    assert!(parsed.function.parameters.is_object());
}

#[test]
fn test_chat_completion_request_serialization() {
    let req = ChatCompletionRequest {
        model: "gpt-4o-mini".into(),
        messages: vec![ChatMessage::system("You are helpful")],
        tools: None,
        max_tokens: Some(1024),
        temperature: Some(0.0),
        stream: None,
    };

    let json = serde_json::to_string(&req).unwrap();
    assert!(json.contains("gpt-4o-mini"));
    assert!(json.contains("max_tokens"));
    // stream should be omitted when None
    assert!(!json.contains("stream"));
}

#[test]
fn test_chat_completion_response_deserialization() {
    let json = r#"{
        "choices": [{
            "message": {
                "role": "assistant",
                "content": "Hello!"
            },
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": 10,
            "completion_tokens": 5,
            "total_tokens": 15
        }
    }"#;

    let resp: ChatCompletionResponse = serde_json::from_str(json).unwrap();
    assert_eq!(resp.choices.len(), 1);
    assert_eq!(resp.choices[0].message.content.as_deref(), Some("Hello!"));
    assert!(resp.usage.is_some());
    let usage = resp.usage.unwrap();
    assert_eq!(usage.total_tokens, 15);
}

#[test]
fn test_chat_completion_response_with_tool_calls() {
    let json = r#"{
        "choices": [{
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_001",
                    "type": "function",
                    "function": {
                        "name": "bash",
                        "arguments": "{\"command\": \"ls -la\"}"
                    }
                }]
            },
            "finish_reason": "tool_calls"
        }]
    }"#;

    let resp: ChatCompletionResponse = serde_json::from_str(json).unwrap();
    let choice = &resp.choices[0];
    assert!(choice.message.tool_calls.is_some());
    let tool_calls = choice.message.tool_calls.as_ref().unwrap();
    assert_eq!(tool_calls.len(), 1);
    assert_eq!(tool_calls[0].function.name, "bash");
    assert_eq!(choice.finish_reason.as_deref(), Some("tool_calls"));
}

#[test]
fn test_chat_completion_response_multiple_tool_calls() {
    let json = r#"{
        "choices": [{
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [
                    {
                        "id": "call_001",
                        "type": "function",
                        "function": {
                            "name": "bash",
                            "arguments": "{\"command\": \"ls\"}"
                        }
                    },
                    {
                        "id": "call_002",
                        "type": "function",
                        "function": {
                            "name": "filesystem",
                            "arguments": "{\"operation\": \"read\", \"filePath\": \"/tmp/test\"}"
                        }
                    }
                ]
            },
            "finish_reason": "tool_calls"
        }]
    }"#;

    let resp: ChatCompletionResponse = serde_json::from_str(json).unwrap();
    let tool_calls = resp.choices[0].message.tool_calls.as_ref().unwrap();
    assert_eq!(tool_calls.len(), 2);
    assert_eq!(tool_calls[0].id, "call_001");
    assert_eq!(tool_calls[1].id, "call_002");
}

#[test]
fn test_delta_tool_call() {
    let delta = Delta {
        role: None,
        content: None,
        tool_calls: Some(vec![DeltaToolCall {
            index: 0,
            id: Some("call_001".into()),
            type_field: Some("function".into()),
            function: Some(DeltaToolCallFunction {
                name: Some("bash".into()),
                arguments: Some(r#"{"command":"ls"}"#.into()),
            }),
        }]),
    };

    let json = serde_json::to_string(&delta).unwrap();
    assert!(json.contains("tool_calls"));
    let parsed: Delta = serde_json::from_str(&json).unwrap();
    let tc = &parsed.tool_calls.as_ref().unwrap()[0];
    assert_eq!(tc.index, 0);
    assert_eq!(tc.id.as_deref(), Some("call_001"));
}

#[test]
fn test_usage_serialization() {
    let usage = Usage {
        prompt_tokens: 100,
        completion_tokens: 50,
        total_tokens: 150,
    };

    let json = serde_json::to_string(&usage).unwrap();
    let parsed: Usage = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.prompt_tokens, 100);
    assert_eq!(parsed.completion_tokens, 50);
    assert_eq!(parsed.total_tokens, 150);
}

#[test]
fn test_chat_message_optional_fields_omitted() {
    let msg = ChatMessage::system("test");
    let json = serde_json::to_string(&msg).unwrap();
    // tool_calls and tool_call_id should be omitted
    assert!(!json.contains("tool_calls"));
    assert!(!json.contains("tool_call_id"));
    assert!(!json.contains("name"));
}

#[test]
fn test_tool_call_function_arguments_json_parsing() {
    let args_str = r#"{"command": "echo hello", "timeout": 5000}"#;
    let parsed: serde_json::Value = serde_json::from_str(args_str).unwrap();
    assert_eq!(parsed["command"], "echo hello");
    assert_eq!(parsed["timeout"], 5000);
}
