use crate::llm::types::*;
use crate::llm::{LLMError, LLMProvider, StreamEvent, ToolCallDelta};
use async_trait::async_trait;
use futures::StreamExt;

pub struct OpenRouterProvider {
    api_key: String,
    model: String,
    base_url: String,
    client: reqwest::Client,
}

impl OpenRouterProvider {
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            api_key,
            model,
            base_url: "https://openrouter.ai/api/v1".into(),
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .expect("Failed to create HTTP client"),
        }
    }
}

#[async_trait]
impl LLMProvider for OpenRouterProvider {
    fn model(&self) -> &str {
        &self.model
    }

    fn set_model(&mut self, model: String) {
        self.model = model;
    }

    fn set_base_url(&mut self, base_url: String) {
        self.base_url = base_url;
    }

    async fn chat_completion(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, LLMError> {
        let url = format!("{}/chat/completions", self.base_url);
        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| LLMError::RequestFailed(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".into());
            return Err(LLMError::ApiError(format!("HTTP {}: {}", status, body)));
        }

        response
            .json()
            .await
            .map_err(|e| LLMError::ParseError(e.to_string()))
    }

    async fn chat_completion_stream(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<StreamEvent>, LLMError> {
        let url = format!("{}/chat/completions", self.base_url);
        let stream_request = ChatCompletionRequest {
            stream: Some(true),
            ..request
        };

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream")
            .json(&stream_request)
            .send()
            .await
            .map_err(|e| LLMError::RequestFailed(format!("Stream request failed: {}", e)))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".into());
            return Err(LLMError::ApiError(format!("HTTP {}: {}", status, body)));
        }

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let mut stream = response.bytes_stream();

        tokio::spawn(async move {
            let mut buffer = String::new();
            let mut tool_call_buffers: std::collections::HashMap<u32, ToolCallDelta> =
                std::collections::HashMap::new();

            while let Some(chunk_result) = stream.next().await {
                match chunk_result {
                    Ok(bytes) => {
                        let chunk_str = String::from_utf8_lossy(&bytes);
                        buffer.push_str(&chunk_str);

                        while let Some(line_end) = buffer.find('\n') {
                            let line = buffer[..line_end].trim().to_string();
                            buffer = buffer[line_end + 1..].to_string();

                            if line.is_empty() {
                                continue;
                            }

                            if !line.starts_with("data: ") {
                                continue;
                            }

                            let data = &line[6..];

                            if data == "[DONE]" {
                                let _ = tx.send(StreamEvent::Done);
                                return;
                            }

                            match serde_json::from_str::<serde_json::Value>(data) {
                                Ok(json) => {
                                    if let Some(error) = json.get("error") {
                                        let msg = error
                                            .get("message")
                                            .and_then(|m| m.as_str())
                                            .unwrap_or("Unknown API error");
                                        let _ = tx.send(StreamEvent::Error(msg.to_string()));
                                        return;
                                    }

                                    if let Some(choices) = json.get("choices").and_then(|c| c.as_array()) {
                                        for choice in choices {
                                            if let Some(delta) =
                                                choice.get("delta").and_then(|d| d.as_object())
                                            {
                                                if let Some(content) =
                                                    delta.get("content").and_then(|c| c.as_str())
                                                {
                                                    if !content.is_empty() {
                                                        let _ = tx
                                                            .send(StreamEvent::Chunk(
                                                                content.to_string(),
                                                            ));
                                                    }
                                                }

                                                if let Some(tool_calls) = delta
                                                    .get("tool_calls")
                                                    .and_then(|t| t.as_array())
                                                {
                                                    for tc in tool_calls {
                                                        let index = tc
                                                            .get("index")
                                                            .and_then(|i| i.as_u64())
                                                            .unwrap_or(0) as u32;
                                                        let entry = tool_call_buffers
                                                            .entry(index)
                                                            .or_insert_with(|| ToolCallDelta {
                                                                index,
                                                                id: None,
                                                                name: None,
                                                                arguments: String::new(),
                                                            });

                                                        if let Some(id) = tc
                                                            .get("id")
                                                            .and_then(|i| i.as_str())
                                                        {
                                                            entry.id =
                                                                Some(id.to_string());
                                                        }

                                                        if let Some(func) = tc
                                                            .get("function")
                                                            .and_then(|f| f.as_object())
                                                        {
                                                            if let Some(name) = func
                                                                .get("name")
                                                                .and_then(|n| n.as_str())
                                                            {
                                                                entry.name =
                                                                    Some(name.to_string());
                                                            }

                                                            if let Some(args) = func
                                                                .get("arguments")
                                                                .and_then(|a| a.as_str())
                                                            {
                                                                entry.arguments
                                                                    .push_str(args);
                                                            }
                                                        }
                                                    }
                                                }

                                                if let Some(finish_reason) = choice
                                                    .get("finish_reason")
                                                    .and_then(|f| f.as_str())
                                                {
                                                    if finish_reason == "tool_calls"
                                                        && !tool_call_buffers.is_empty()
                                                    {
                                                        let mut sorted: Vec<_> =
                                                            tool_call_buffers
                                                                .into_values()
                                                                .collect();
                                                        sorted
                                                            .sort_by_key(|t| t.index);
                                                        for tc_delta in sorted {
                                                            let _ = tx.send(
                                                                StreamEvent::ToolCallDelta(
                                                                    tc_delta,
                                                                ),
                                                            );
                                                        }
                                                        tool_call_buffers =
                                                            std::collections::HashMap::new();
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    let _ = tx.send(StreamEvent::Error(format!(
                                        "Failed to parse SSE: {}",
                                        e
                                    )));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(StreamEvent::Error(format!(
                            "Stream read error: {}",
                            e
                        )));
                        return;
                    }
                }
            }

            let _ = tx.send(StreamEvent::Done);
        });

        Ok(rx)
    }
}
