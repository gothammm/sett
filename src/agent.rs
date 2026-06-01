use crate::llm::types::*;
use crate::llm::LLMProvider;
use crate::tools::ToolRegistry;
use serde_json::Value;

const MAX_TOOL_CALLS: u32 = 25;

pub struct Agent {
    provider: Box<dyn LLMProvider>,
    tools: ToolRegistry,
    messages: Vec<ChatMessage>,
    system_prompt: String,
}

#[derive(Debug, Clone)]
pub enum AgentEvent {
    TextChunk(String),
    ToolCallStart { name: String, args: String },
    ToolCallEnd { name: String, result: String },
    TurnComplete,
    Error(String),
}

impl Agent {
    pub fn new(
        provider: Box<dyn LLMProvider>,
        tools: ToolRegistry,
        system_prompt: Option<String>,
    ) -> Self {
        let default_prompt = "You are Sett, an AI coding agent. You have access to bash and filesystem tools to help users with software engineering tasks.

When using tools:
- Use 'bash' to execute shell commands (grep, ls, find, etc.)
- Use 'filesystem' to read, write, and edit files
- Always provide clear descriptions of what each command does
- Work in the user's project directory
- When the user asks you to complete a task, use the available tools to explore the codebase, make changes, and verify your work.

Do not ask for confirmation before making changes. Just do what the user asks.

When you are finished with a task, summarize what you did.

Important: After making edits to files, always verify the changes by reading the edited file back and verifying the content is correct.

Do not ask the user for their input before deciding on the approach. Just figure out the best approach and do it. If you are unsure about something, use a tool to check.

When you are absolutely done and the task is complete, provide a brief summary of the task and the steps you took.".to_string();

        Self {
            provider,
            tools,
            messages: Vec::new(),
            system_prompt: system_prompt.unwrap_or(default_prompt),
        }
    }

    pub fn model(&self) -> &str {
        self.provider.model()
    }

    fn build_request(&self, stream: bool) -> ChatCompletionRequest {
        let mut messages = vec![ChatMessage::system(&self.system_prompt)];
        messages.extend(self.messages.clone());

        let tools = self.tools.definitions();

        ChatCompletionRequest {
            model: self.provider.model().to_string(),
            messages,
            tools: if tools.is_empty() { None } else { Some(tools) },
            max_tokens: Some(16384),
            temperature: Some(0.0),
            stream: Some(stream),
        }
    }

    pub async fn send_message(
        &mut self,
        input: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        self.messages.push(ChatMessage::user(input));

        let mut tool_call_count = 0;

        loop {
            let request = self.build_request(false);
            let response = self.provider.chat_completion(request).await?;

            let choice = response
                .choices
                .into_iter()
                .next()
                .ok_or("No response from model")?;

            let content = choice.message.content.unwrap_or_default();
            let tool_calls = choice.message.tool_calls.unwrap_or_default();

            if tool_calls.is_empty() {
                self.messages
                    .push(ChatMessage::assistant(Some(content.clone())));
                return Ok(content);
            }

            self.messages
                .push(ChatMessage::assistant(Some(content)));

            tool_call_count += tool_calls.len() as u32;
            if tool_call_count > MAX_TOOL_CALLS {
                return Err("Exceeded maximum tool call limit".into());
            }

            for tc in &tool_calls {
                let args: Value =
                    serde_json::from_str(&tc.function.arguments).unwrap_or(Value::Null);

                let result = self.tools.execute(&tc.function.name, args).await?;

                self.messages.push(ChatMessage::tool_result(
                    &tc.id,
                    serde_json::json!({
                        "success": result.success,
                        "output": result.output
                    })
                    .to_string(),
                ));
            }
        }
    }

    pub async fn send_message_stream(
        &mut self,
        input: &str,
        tx: tokio::sync::mpsc::UnboundedSender<AgentEvent>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        self.messages.push(ChatMessage::user(input));

        let mut tool_call_count = 0;
        let mut full_response = String::new();

        loop {
            let request = self.build_request(false);
            let response = self.provider.chat_completion(request).await?;

            let choice = response
                .choices
                .into_iter()
                .next()
                .ok_or("No response from model")?;

            let content = choice.message.content.unwrap_or_default();
            let tool_calls = choice.message.tool_calls.unwrap_or_default();

            let has_tool_calls = !tool_calls.is_empty();

            if !content.is_empty() {
                full_response.push_str(&content);
                let _ = tx.send(AgentEvent::TextChunk(content.clone()));
            }

            if !has_tool_calls {
                if full_response.is_empty() {
                    full_response = content;
                }
                let _ = tx.send(AgentEvent::TurnComplete);
                return Ok(full_response);
            }

            let _ = tx.send(AgentEvent::TextChunk("\n".to_string()));

            tool_call_count += tool_calls.len() as u32;
            if tool_call_count > MAX_TOOL_CALLS {
                let err = "Exceeded maximum tool call limit".to_string();
                let _ = tx.send(AgentEvent::Error(err.clone()));
                return Err(err.into());
            }

            for tc in &tool_calls {
                let _ = tx.send(AgentEvent::ToolCallStart {
                    name: tc.function.name.clone(),
                    args: tc.function.arguments.clone(),
                });

                let args: Value =
                    serde_json::from_str(&tc.function.arguments).unwrap_or(Value::Null);

                let result = self.tools.execute(&tc.function.name, args).await?;

                let _ = tx.send(AgentEvent::ToolCallEnd {
                    name: tc.function.name.clone(),
                    result: result.output.clone(),
                });

                self.messages.push(ChatMessage::tool_result(
                    &tc.id,
                    serde_json::json!({
                        "success": result.success,
                        "output": result.output
                    })
                    .to_string(),
                ));
            }
        }
    }
}
