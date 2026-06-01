pub mod client;

use crate::tools::Tool;
use crate::tools::ToolResult;
use async_trait::async_trait;
use client::MCPClient;
use serde_json::Value;

pub struct MCPToolAdapter {
    client: std::sync::Arc<MCPClient>,
    tool_name: String,
    tool_description: String,
    tool_parameters: Value,
}

impl MCPToolAdapter {
    pub fn new(
        client: std::sync::Arc<MCPClient>,
        name: String,
        description: String,
        parameters: Value,
    ) -> Self {
        Self {
            client,
            tool_name: name,
            tool_description: description,
            tool_parameters: parameters,
        }
    }
}

#[async_trait]
impl Tool for MCPToolAdapter {
    fn name(&self) -> &str {
        &self.tool_name
    }

    fn description(&self) -> &str {
        &self.tool_description
    }

    fn parameters(&self) -> Value {
        self.tool_parameters.clone()
    }

    async fn execute(&self, args: Value) -> ToolResult {
        match self.client.call_tool(&self.tool_name, args).await {
            Ok(contents) => {
                let output: String = contents
                    .iter()
                    .map(|c| c.text.clone())
                    .collect::<Vec<_>>()
                    .join("\n");
                ToolResult {
                    success: true,
                    output,
                    data: None,
                }
            }
            Err(e) => ToolResult {
                success: false,
                output: e,
                data: None,
            },
        }
    }
}
