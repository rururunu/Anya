//! Minimal MCP stdio JSON-RPC client (tools/list + tools/call).

mod command;
mod manager;
mod process;
mod remote_auth;
mod runtime;

pub use manager::shared_mcp_manager;
pub use remote_auth::{
    clear_saved_credentials, init_mcp_remote_config_dir, is_builtin_github, normalize_mcp_servers,
    uses_mcp_remote, McpServerRuntimeStatus,
};
pub use runtime::{init_resource_dir, runtime_support, McpRuntimeSupport};

#[cfg(test)]
mod tests {
    use super::command::build_mcp_command;
    use super::runtime::{file_exists, find_node_exe, find_npm_js_cli};
    use crate::models::settings::McpServerConfig;

    #[test]
    fn settings_refresh_preserves_a_live_remote_and_prunes_disabled_tools() {
        use crate::core::tools::registry::ToolRegistry;
        use crate::models::settings::AppSettings;
        let manager = super::manager::McpManager::new();
        let registry = ToolRegistry::new();
        let mut settings = AppSettings::default();
        // Fake only the remote transport. Drive the actual handshake and registry.
        let script = r#"require("node:readline").createInterface({input:process.stdin}).on("line", line => {
            const m = JSON.parse(line);
            if (m.id) console.log(JSON.stringify({jsonrpc:"2.0", id:m.id,
                result:m.method === "tools/list" ? {tools:[{name:"demo"}]} : {}}));
        });"#;
        settings.mcp_servers = vec![McpServerConfig {
            id: "test".into(),
            enabled: true,
            command: find_node_exe().unwrap().to_string_lossy().into_owned(),
            args: ["-e", script, "--", "mcp-remote", "https://example.test/mcp"]
                .map(String::from)
                .to_vec(),
            ..Default::default()
        }];
        manager.configure(&settings);
        assert_eq!(manager.connect_by_id("test", &registry).unwrap(), 1);
        manager.configure(&settings);
        manager.register_enabled(&registry).unwrap();
        assert!(manager.is_server_connected("test"));
        assert!(registry.get("mcp__test__demo").is_some());
        settings.mcp_servers[0].enabled = false;
        manager.configure(&settings);
        manager.register_enabled(&registry).unwrap();
        assert!(!manager.is_server_connected("test"));
        assert!(registry.get("mcp__test__demo").is_none());
    }

    #[test]
    fn refuses_retired_proxy_before_spawning() {
        let config = McpServerConfig {
            command: "npx".into(),
            args: ["-y", "mcp-remote", "https://api.smithery.ai/connect"]
                .map(String::from)
                .to_vec(),
            ..Default::default()
        };
        assert!(super::command::spawn_config(&config)
            .unwrap_err()
            .message
            .contains("retired"));
    }

    #[test]
    fn finds_node_and_npx_cli() {
        let node = find_node_exe().expect("node.exe should be discoverable");
        assert!(file_exists(&node), "{node:?}");
        let cli = find_npm_js_cli("npx-cli.js").expect("npx-cli.js next to node");
        assert!(file_exists(&cli), "{cli:?}");
    }

    #[test]
    fn builds_npx_through_node_cli() {
        let config = McpServerConfig {
            id: "test".into(),
            command: "npx".into(),
            args: vec!["--version".into()],
            enabled: true,
            ..Default::default()
        };
        let (mut cmd, summary) = build_mcp_command(&config).expect("build npx command");
        assert!(
            summary.to_ascii_lowercase().contains("npx-cli.js")
                || summary.to_ascii_lowercase().contains("npx.cmd"),
            "unexpected launcher: {summary}"
        );
        let output = cmd.output().expect("spawn npx --version");
        assert!(
            output.status.success(),
            "npx --version failed: status={:?} stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
