#![allow(dead_code)]

mod agent;
mod config;
mod llm;
mod mcp;
mod tools;
mod ui;

use agent::{Agent, AgentEvent};
use config::Config;
use llm::openrouter::OpenRouterProvider;
use llm::LLMProvider;
use mcp::client::MCPClient;
use mcp::MCPToolAdapter;
use std::sync::Arc;
use tools::bash::BashTool;
use tools::filesystem::FileSystemTool;
use tools::ToolRegistry;
use ui::terminal::TerminalUI;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn".into()),
        )
        .init();

    let config = Config::load();
    let api_key = config.api_key().ok_or_else(|| {
        "No API key found. Set OPENROUTER_API_KEY or OPENAI_API_KEY environment variable, \
         or add api_key to your config file."
    })?;

    let mut provider: Box<dyn LLMProvider> = Box::new(OpenRouterProvider::new(
        api_key,
        config.model.model.clone(),
    ));
    if let Some(base_url) = &config.model.base_url {
        provider.set_base_url(base_url.clone());
    }

    let mut registry = ToolRegistry::new();
    registry.register(Box::new(BashTool));
    registry.register(Box::new(FileSystemTool));

    let mut mcp_clients: Vec<Arc<MCPClient>> = Vec::new();
    for mcp_cfg in &config.mcp_servers {
        let client = Arc::new(MCPClient::new(
            mcp_cfg.name.clone(),
            mcp_cfg.command.clone(),
            mcp_cfg.args.clone(),
        ));

        match client.connect().await {
            Ok(()) => {
                if let Ok(tools) = client.list_tools().await {
                    for tool_desc in tools {
                        let adapter = MCPToolAdapter::new(
                            client.clone(),
                            tool_desc.name.clone(),
                            tool_desc.description.clone(),
                            tool_desc.input_schema.clone(),
                        );
                        registry.register(Box::new(adapter));
                    }
                }
                mcp_clients.push(client);
            }
            Err(e) => {
                eprintln!("Warning: Failed to connect MCP server '{}': {}", mcp_cfg.name, e);
            }
        }
    }

    let agent = Agent::new(provider, registry, None);
    let mut ui = TerminalUI::new();

    ui.display_welcome();
    ui.display_info(&format!("Model: {}", agent.model()));

    run_repl(agent, &mut ui).await?;

    Ok(())
}

async fn run_repl(
    mut agent: Agent,
    ui: &mut TerminalUI,
) -> Result<(), Box<dyn std::error::Error>> {
    while !ui.should_quit() {
        let input = match ui.read_input("  > ") {
            Some(s) => s,
            None => continue,
        };
        if input.is_empty() {
            continue;
        }

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<AgentEvent>();

        let agent_result = agent.send_message_stream(&input, tx).await;
        let mut in_tool_call = false;

        ui.display_assistant_stream_start();

        while let Some(event) = rx.recv().await {
            match event {
                AgentEvent::TextChunk(text) => {
                    ui.display_assistant_stream_chunk(&text);
                }
                AgentEvent::ToolCallStart { name, args } => {
                    ui.display_assistant_stream_end();
                    in_tool_call = true;
                    let pretty_args = try_pretty_json(&args);
                    ui.display_tool_call(&name, &pretty_args);
                }
                AgentEvent::ToolCallEnd { name: _, result } => {
                    ui.display_tool_result(&result);
                }
                AgentEvent::TurnComplete => {
                    if !in_tool_call {
                        ui.display_assistant_stream_end();
                    }
                }
                AgentEvent::Error(e) => {
                    if !in_tool_call {
                        ui.display_assistant_stream_end();
                    }
                    ui.display_error(&e);
                }
            }
        }

        match agent_result {
            Ok(_) => {}
            Err(e) => {
                ui.display_error(&e.to_string());
            }
        }
    }

    Ok(())
}

fn try_pretty_json(s: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(s) {
        Ok(val) => serde_json::to_string_pretty(&val).unwrap_or_else(|_| s.to_string()),
        Err(_) => s.to_string(),
    }
}
