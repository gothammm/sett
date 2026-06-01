pub mod openrouter;
pub mod types;

use crate::llm::types::*;
use async_trait::async_trait;

#[derive(Debug, thiserror::Error)]
pub enum LLMError {
    #[error("HTTP request failed: {0}")]
    RequestFailed(String),
    #[error("API returned an error: {0}")]
    ApiError(String),
    #[error("Failed to parse response: {0}")]
    ParseError(String),
    #[error("Stream ended unexpectedly")]
    StreamEnded,
    #[error("No API key configured")]
    NoApiKey,
}

#[async_trait]
pub trait LLMProvider: Send + Sync {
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
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<StreamEvent>, LLMError>;
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Chunk(String),
    ToolCallDelta(ToolCallDelta),
    Done,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct ToolCallDelta {
    pub index: u32,
    pub id: Option<String>,
    pub name: Option<String>,
    pub arguments: String,
}
