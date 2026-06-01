use serial_test::serial;
use std::env;
use tempfile::TempDir;

fn temp_home<F: FnOnce()>(f: F) {
    let temp_dir = TempDir::new().unwrap();
    env::set_var("HOME", temp_dir.path());
    f();
    env::remove_var("HOME");
}

#[test]
fn test_config_default_values() {
    let config = sett::config::Config::default();
    assert_eq!(config.model.provider, "openrouter");
    assert_eq!(config.model.model, "openai/gpt-4o-mini");
    assert!(config.model.api_key.is_none());
    assert!(config.model.base_url.is_none());
    assert!(config.mcp_servers.is_empty());
}

#[test]
#[serial]
fn test_config_api_key_from_env_openrouter() {
    temp_home(|| {
        env::set_var("OPENROUTER_API_KEY", "test_key_123");
        let mut config = sett::config::Config::default();
        config.model.provider = "openrouter".to_string();
        let key = config.api_key();
        assert_eq!(key.as_deref(), Some("test_key_123"));
        env::remove_var("OPENROUTER_API_KEY");
    });
}

#[test]
#[serial]
fn test_config_api_key_from_env_openai() {
    temp_home(|| {
        env::set_var("OPENAI_API_KEY", "test_key_456");
        let mut config = sett::config::Config::default();
        config.model.provider = "openai".to_string();
        let key = config.api_key();
        assert_eq!(key.as_deref(), Some("test_key_456"));
        env::remove_var("OPENAI_API_KEY");
    });
}

#[test]
fn test_config_api_key_from_config_file() {
    let config = sett::config::Config {
        model: sett::config::LLMConfig {
            provider: "openrouter".into(),
            model: "gpt-4o".into(),
            api_key: Some("file_key_789".into()),
            base_url: None,
        },
        mcp_servers: vec![],
    };
    let key = config.api_key();
    assert_eq!(key.as_deref(), Some("file_key_789"));
}

#[test]
#[serial]
fn test_config_api_key_empty_string_falls_back_to_env() {
    temp_home(|| {
        env::set_var("OPENROUTER_API_KEY", "env_key");
        let config = sett::config::Config {
            model: sett::config::LLMConfig {
                provider: "openrouter".into(),
                model: "gpt-4o".into(),
                api_key: Some("".into()),
                base_url: None,
            },
            mcp_servers: vec![],
        };
        let key = config.api_key();
        // Empty string should fall through to env var
        assert_eq!(key.as_deref(), Some("env_key"));
        env::remove_var("OPENROUTER_API_KEY");
    });
}

#[test]
fn test_config_yaml_serialization_roundtrip() {
    let config = sett::config::Config {
        model: sett::config::LLMConfig {
            provider: "openrouter".into(),
            model: "gpt-4o".into(),
            api_key: Some("key".into()),
            base_url: Some("https://custom.api.com".into()),
        },
        mcp_servers: vec![sett::config::MCPServerConfig {
            name: "filesystem".into(),
            command: "npx".into(),
            args: vec![
                "-y".into(),
                "@modelcontextprotocol/server-filesystem".into(),
                ".".into(),
            ],
        }],
    };

    let yaml = serde_yaml::to_string(&config).unwrap();
    assert!(yaml.contains("openrouter"));
    assert!(yaml.contains("filesystem"));

    let parsed: sett::config::Config = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(parsed.model.provider, "openrouter");
    assert_eq!(parsed.mcp_servers.len(), 1);
    assert_eq!(parsed.mcp_servers[0].name, "filesystem");
}

#[test]
fn test_config_yaml_deserialization() {
    let yaml = r#"
model:
  provider: openrouter
  model: gpt-4o
  api_key: test
  base_url: https://custom.api.com
mcp_servers:
  - name: filesystem
    command: npx
    args:
      - "-y"
      - "@modelcontextprotocol/server-filesystem"
      - "."
"#;

    let config: sett::config::Config = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(config.model.provider, "openrouter");
    assert_eq!(config.model.model, "gpt-4o");
    assert_eq!(
        config.model.base_url.as_deref(),
        Some("https://custom.api.com")
    );
    assert_eq!(config.mcp_servers.len(), 1);
    assert_eq!(config.mcp_servers[0].name, "filesystem");
    assert_eq!(config.mcp_servers[0].command, "npx");
}

#[test]
fn test_config_yaml_minimal() {
    let yaml = r#"
model:
  provider: openrouter
  model: gpt-4o
"#;

    let config: sett::config::Config = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(config.model.provider, "openrouter");
    assert!(config.model.api_key.is_none());
    assert!(config.mcp_servers.is_empty());
}

#[test]
fn test_config_yaml_empty() {
    let yaml = "";
    let config: sett::config::Config = serde_yaml::from_str(yaml).unwrap();
    // Should use defaults
    assert_eq!(config.model.provider, "openrouter");
    assert_eq!(config.model.model, "openai/gpt-4o-mini");
}

#[test]
fn test_config_yaml_with_defaults() {
    let yaml = r#"
mcp_servers:
  - name: test
    command: echo
"#;

    let config: sett::config::Config = serde_yaml::from_str(yaml).unwrap();
    // Model fields should use defaults
    assert_eq!(config.model.provider, "openrouter");
    assert_eq!(config.model.model, "openai/gpt-4o-mini");
    assert_eq!(config.mcp_servers.len(), 1);
}

#[test]
fn test_config_mcp_server_parsing() {
    let yaml = r#"
mcp_servers:
  - name: server1
    command: npx
    args: ["-y", "package1"]
  - name: server2
    command: python
    args: ["-m", "server2"]
    "#;

    let config: sett::config::Config = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(config.mcp_servers.len(), 2);

    assert_eq!(config.mcp_servers[0].name, "server1");
    assert_eq!(config.mcp_servers[0].command, "npx");
    assert_eq!(config.mcp_servers[0].args, vec!["-y", "package1"]);

    assert_eq!(config.mcp_servers[1].name, "server2");
    assert_eq!(config.mcp_servers[1].command, "python");
    assert_eq!(config.mcp_servers[1].args, vec!["-m", "server2"]);
}

#[test]
fn test_config_mcp_server_empty_args() {
    let yaml = r#"
mcp_servers:
  - name: server
    command: echo
"#;

    let config: sett::config::Config = serde_yaml::from_str(yaml).unwrap();
    assert!(config.mcp_servers[0].args.is_empty());
}

#[test]
fn test_config_invalid_yaml() {
    let yaml = "invalid: yaml: content: [";
    let result = serde_yaml::from_str::<sett::config::Config>(yaml);
    assert!(result.is_err());
}
