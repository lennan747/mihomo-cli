//! `config` 子命令：查看/修改运行时配置与热重载配置文件。
//!
//! - `config reload`：热重载 `~/.config/mihomo/config.yaml`（PUT `/configs?force=true`）；
//! - `config show`：查看当前运行时配置（GET `/configs`）；
//! - `config set`：按字段修改运行时配置（PATCH `/configs`，只发送指定字段，不写 config.yaml）。
//!
//! 运行时修改不写配置文件，重载或重启后可能恢复为 config.yaml 的值。mihomo 在监听器/TUN
//! 重建失败时仍可能返回成功，因此 `config set` 写入后会重新读取配置逐项核对。

use crate::api::ApiClient;
use crate::cli::{ConfigAction, ConfigSetArgs, LogLevelArg};
use crate::cmds::on_off;
use crate::models::Configs;
use crate::ui::{self, Column};
use anyhow::{bail, Context, Result};
use serde_json::{json, Map, Value};

/// 运行时配置修改的通用说明
const RUNTIME_NOTICE: &str =
    "仅运行时生效，不写入 config.yaml；重载/重启可能恢复为 config.yaml 的值";

pub async fn run(client: &ApiClient, action: ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Reload => reload(client).await,
        ConfigAction::Show => show(client).await,
        ConfigAction::Set { args } => set(client, args).await,
    }
}

async fn reload(client: &ApiClient) -> Result<()> {
    let home = std::env::var_os("HOME").unwrap_or_default();
    let path = std::path::Path::new(&home).join(".config/mihomo/config.yaml");
    if !path.exists() {
        bail!("配置文件不存在: {}", path.display());
    }
    client
        .put(&["configs"], &[("force", "true")], json!({ "path": path }))
        .await?;
    println!(
        "{}",
        ui::green(&format!("✓ 已热重载配置: {}", path.display()))
    );
    Ok(())
}

async fn show(client: &ApiClient) -> Result<()> {
    let configs = fetch_configs(client).await.context("获取运行时配置失败")?;
    let rows = config_rows_styled(&configs);
    let columns = [
        Column::flex("setting", 18),
        Column::new("value", 12),
        Column::new("description", 44),
    ];
    let summary = ui::dim(RUNTIME_NOTICE);
    ui::table_dashboard("Config", "runtime", &columns, &rows, Some(&summary));
    Ok(())
}

async fn set(client: &ApiClient, args: ConfigSetArgs) -> Result<()> {
    let changes = changes_from_args(&args);
    validate_changes(&changes)?;
    let body = build_patch_body(&changes);
    client
        .patch(&["configs"], body)
        .await
        .context("修改运行时配置失败")?;

    let configs = match fetch_configs(client).await {
        Ok(configs) => configs,
        Err(e) => bail!(
            "设置请求已提交，但重新读取配置确认失败: {e:#}；请稍后运行 `mihomo-cli config show` 核对实际值"
        ),
    };
    let mismatches = check_applied(&changes, &configs);
    if !mismatches.is_empty() {
        let details = mismatches
            .iter()
            .map(Mismatch::describe)
            .collect::<Vec<_>>()
            .join("、");
        bail!(
            "设置请求已提交，但以下字段未生效: {details}；请检查端口占用、TUN 权限或 mihomo 日志（`mihomo-cli logs`）"
        );
    }

    let summary = changes
        .iter()
        .map(Setting::summary)
        .collect::<Vec<_>>()
        .join(", ");
    println!("{}", ui::green(&format!("✓ 已更新运行时配置: {summary}")));
    println!("{}", ui::yellow(&format!("提示: {RUNTIME_NOTICE}")));
    for note in risk_notes(&changes) {
        println!("{}", ui::yellow(&format!("注意: {note}")));
    }
    Ok(())
}

async fn fetch_configs(client: &ApiClient) -> Result<Configs> {
    let value = client.get(&["configs"], &[]).await?;
    serde_json::from_value(value).context("解析 /configs 响应失败")
}

/// 展示用行：标签、当前值、中文说明（纯文本，便于测试；着色在渲染前处理）
fn config_rows(configs: &Configs) -> Vec<Vec<String>> {
    let row = |setting: &str, value: String, description: &str| {
        vec![setting.to_string(), value, description.to_string()]
    };
    vec![
        row("mode", configs.mode.clone(), "运行模式"),
        row("log-level", configs.log_level.clone(), "日志级别"),
        row(
            "allow-lan",
            on_off(configs.allow_lan).to_string(),
            "局域网访问",
        ),
        row("ipv6", on_off(configs.ipv6).to_string(), "IPv6 解析与连接"),
        row("sniffing", on_off(configs.sniffing).to_string(), "域名嗅探"),
        row(
            "tcp-concurrent",
            on_off(configs.tcp_concurrent).to_string(),
            "TCP 并发连接",
        ),
        row(
            "tun.enable",
            on_off(configs.tun.enable).to_string(),
            "TUN 虚拟网卡",
        ),
        row("http-port", port_display(configs.port), "HTTP 监听端口"),
        row(
            "socks-port",
            port_display(configs.socks_port),
            "SOCKS 监听端口",
        ),
        row(
            "mixed-port",
            port_display(configs.mixed_port),
            "混合监听端口",
        ),
        row(
            "redir-port",
            port_display(configs.redir_port),
            "Redir 透明代理端口",
        ),
        row(
            "tproxy-port",
            port_display(configs.tproxy_port),
            "TProxy 透明代理端口",
        ),
    ]
}

fn config_rows_styled(configs: &Configs) -> Vec<Vec<String>> {
    config_rows(configs)
        .into_iter()
        .map(|mut row| {
            row[1] = style_value(&row[0], &row[1]);
            row
        })
        .collect()
}

fn style_value(label: &str, value: &str) -> String {
    match label {
        "mode" => match value {
            "global" => ui::yellow(value),
            "direct" => ui::red(value),
            _ => ui::green(value),
        },
        "allow-lan" | "ipv6" | "sniffing" | "tcp-concurrent" | "tun.enable" => {
            if value == "on" {
                ui::green(value)
            } else {
                ui::dim(value)
            }
        }
        "http-port" | "socks-port" | "mixed-port" | "redir-port" | "tproxy-port" => {
            if value == "closed" {
                ui::dim(value)
            } else {
                value.to_string()
            }
        }
        _ => value.to_string(),
    }
}

/// 端口展示：`0` 或缺失视为未监听，显示 `closed`
fn port_display(port: Option<u16>) -> String {
    match port {
        Some(port) if port > 0 => port.to_string(),
        _ => "closed".to_string(),
    }
}

/// 一次 `config set` 中用户显式指定的修改项（只包含需要发送的字段）
#[derive(Debug, Clone, PartialEq, Eq)]
enum Setting {
    AllowLan(bool),
    Ipv6(bool),
    Sniffing(bool),
    TcpConcurrent(bool),
    Tun(bool),
    LogLevel(LogLevelArg),
    HttpPort(u16),
    SocksPort(u16),
    MixedPort(u16),
    RedirPort(u16),
    TproxyPort(u16),
}

impl Setting {
    /// 展示/错误信息中使用的字段名（与 `config show` 的 setting 列一致）
    fn label(&self) -> &'static str {
        match self {
            Setting::AllowLan(_) => "allow-lan",
            Setting::Ipv6(_) => "ipv6",
            Setting::Sniffing(_) => "sniffing",
            Setting::TcpConcurrent(_) => "tcp-concurrent",
            Setting::Tun(_) => "tun.enable",
            Setting::LogLevel(_) => "log-level",
            Setting::HttpPort(_) => "http-port",
            Setting::SocksPort(_) => "socks-port",
            Setting::MixedPort(_) => "mixed-port",
            Setting::RedirPort(_) => "redir-port",
            Setting::TproxyPort(_) => "tproxy-port",
        }
    }

    /// 映射为官方 PATCH `/configs` 的 kebab-case 字段；`tun` 只发送 `{"enable": bool}`
    fn body_entry(&self) -> (&'static str, Value) {
        match self {
            Setting::AllowLan(enabled) => ("allow-lan", Value::Bool(*enabled)),
            Setting::Ipv6(enabled) => ("ipv6", Value::Bool(*enabled)),
            Setting::Sniffing(enabled) => ("sniffing", Value::Bool(*enabled)),
            Setting::TcpConcurrent(enabled) => ("tcp-concurrent", Value::Bool(*enabled)),
            Setting::Tun(enabled) => ("tun", json!({ "enable": *enabled })),
            Setting::LogLevel(level) => ("log-level", Value::String(level.as_str().to_string())),
            Setting::HttpPort(port) => ("port", Value::from(*port)),
            Setting::SocksPort(port) => ("socks-port", Value::from(*port)),
            Setting::MixedPort(port) => ("mixed-port", Value::from(*port)),
            Setting::RedirPort(port) => ("redir-port", Value::from(*port)),
            Setting::TproxyPort(port) => ("tproxy-port", Value::from(*port)),
        }
    }

    fn expected_display(&self) -> String {
        match self {
            Setting::AllowLan(enabled)
            | Setting::Ipv6(enabled)
            | Setting::Sniffing(enabled)
            | Setting::TcpConcurrent(enabled)
            | Setting::Tun(enabled) => on_off(*enabled).to_string(),
            Setting::LogLevel(level) => level.as_str().to_string(),
            Setting::HttpPort(port)
            | Setting::SocksPort(port)
            | Setting::MixedPort(port)
            | Setting::RedirPort(port)
            | Setting::TproxyPort(port) => port_display(Some(*port)),
        }
    }

    fn actual_display(&self, configs: &Configs) -> String {
        match self {
            Setting::AllowLan(_) => on_off(configs.allow_lan).to_string(),
            Setting::Ipv6(_) => on_off(configs.ipv6).to_string(),
            Setting::Sniffing(_) => on_off(configs.sniffing).to_string(),
            Setting::TcpConcurrent(_) => on_off(configs.tcp_concurrent).to_string(),
            Setting::Tun(_) => on_off(configs.tun.enable).to_string(),
            Setting::LogLevel(_) => configs.log_level.clone(),
            Setting::HttpPort(_) => port_display(configs.port),
            Setting::SocksPort(_) => port_display(configs.socks_port),
            Setting::MixedPort(_) => port_display(configs.mixed_port),
            Setting::RedirPort(_) => port_display(configs.redir_port),
            Setting::TproxyPort(_) => port_display(configs.tproxy_port),
        }
    }

    fn summary(&self) -> String {
        format!("{}={}", self.label(), self.expected_display())
    }

    fn port(&self) -> Option<u16> {
        match self {
            Setting::HttpPort(port)
            | Setting::SocksPort(port)
            | Setting::MixedPort(port)
            | Setting::RedirPort(port)
            | Setting::TproxyPort(port) => Some(*port),
            _ => None,
        }
    }
}

/// 读回值与目标值不一致时的描述
#[derive(Debug, Clone, PartialEq, Eq)]
struct Mismatch {
    label: &'static str,
    expected: String,
    actual: String,
}

impl Mismatch {
    fn describe(&self) -> String {
        format!(
            "{}（期望 {}，实际 {}）",
            self.label, self.expected, self.actual
        )
    }
}

/// 仅收集用户显式指定的字段；未指定字段不会出现
fn changes_from_args(args: &ConfigSetArgs) -> Vec<Setting> {
    let mut changes = Vec::new();
    if let Some(value) = args.allow_lan {
        changes.push(Setting::AllowLan(value.as_bool()));
    }
    if let Some(value) = args.ipv6 {
        changes.push(Setting::Ipv6(value.as_bool()));
    }
    if let Some(value) = args.sniffing {
        changes.push(Setting::Sniffing(value.as_bool()));
    }
    if let Some(value) = args.tcp_concurrent {
        changes.push(Setting::TcpConcurrent(value.as_bool()));
    }
    if let Some(value) = args.tun {
        changes.push(Setting::Tun(value.as_bool()));
    }
    if let Some(level) = args.log_level {
        changes.push(Setting::LogLevel(level));
    }
    if let Some(port) = args.http_port {
        changes.push(Setting::HttpPort(port));
    }
    if let Some(port) = args.socks_port {
        changes.push(Setting::SocksPort(port));
    }
    if let Some(port) = args.mixed_port {
        changes.push(Setting::MixedPort(port));
    }
    if let Some(port) = args.redir_port {
        changes.push(Setting::RedirPort(port));
    }
    if let Some(port) = args.tproxy_port {
        changes.push(Setting::TproxyPort(port));
    }
    changes
}

/// 发请求前校验：至少有一个修改项，且同一次命令中非零端口不能重复
fn validate_changes(changes: &[Setting]) -> Result<()> {
    if changes.is_empty() {
        bail!(
            "没有指定任何要修改的配置项；请至少提供一个参数，如 `--ipv6 on` 或 `--mixed-port 7890`（全部参数见 `mihomo-cli config set --help`）"
        );
    }
    let mut occupied: Vec<(u16, &'static str)> = Vec::new();
    for change in changes {
        let Some(port) = change.port() else { continue };
        if port == 0 {
            continue;
        }
        if let Some((_, first)) = occupied.iter().find(|(used, _)| *used == port) {
            bail!(
                "端口冲突: 端口 {port} 不能同时用于多个监听器（{first}、{}）；未发送任何请求",
                change.label()
            );
        }
        occupied.push((port, change.label()));
    }
    Ok(())
}

/// 构造 PATCH `/configs` 请求体：只包含用户指定的字段
fn build_patch_body(changes: &[Setting]) -> Value {
    let mut body = Map::new();
    for change in changes {
        let (key, value) = change.body_entry();
        body.insert(key.to_string(), value);
    }
    Value::Object(body)
}

/// 逐项对比读回的配置与目标值；返回未生效的字段
fn check_applied(changes: &[Setting], configs: &Configs) -> Vec<Mismatch> {
    changes
        .iter()
        .filter_map(|change| {
            let expected = change.expected_display();
            let actual = change.actual_display(configs);
            (expected != actual).then(|| Mismatch {
                label: change.label(),
                expected,
                actual,
            })
        })
        .collect()
}

/// 根据本次修改内容生成风险提示（TUN / 局域网 / 端口）
fn risk_notes(changes: &[Setting]) -> Vec<&'static str> {
    let mut notes = Vec::new();
    if changes.iter().any(|change| change.port().is_some()) {
        notes.push("修改监听端口会重建对应监听器；若端口被占用，原监听可能中断");
    }
    if changes
        .iter()
        .any(|change| matches!(change, Setting::Tun(_)))
    {
        notes.push(
            "切换 TUN 会重建虚拟网卡、DNS 与路由，需要可用的 TUN 配置与系统权限，现有连接可能中断",
        );
    }
    if changes
        .iter()
        .any(|change| matches!(change, Setting::AllowLan(true)))
    {
        notes.push("开启局域网访问后，同网段设备可访问代理端口，请确认网络可信");
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::SwitchArg;

    fn args_with(configure: impl FnOnce(&mut ConfigSetArgs)) -> ConfigSetArgs {
        let mut args = ConfigSetArgs::default();
        configure(&mut args);
        args
    }

    fn parse_configs(value: Value) -> Configs {
        serde_json::from_value(value).expect("测试配置响应应能解析")
    }

    #[test]
    fn 空修改在构造阶段被拒绝() {
        let changes = changes_from_args(&ConfigSetArgs::default());
        let err = validate_changes(&changes).unwrap_err();
        assert!(err.to_string().contains("至少提供一个"));
    }

    #[test]
    fn 只发送用户指定的字段且_tun_仅含_enable() {
        let args = args_with(|args| {
            args.allow_lan = Some(SwitchArg::On);
            args.tun = Some(SwitchArg::On);
            args.http_port = Some(7890);
        });
        let changes = changes_from_args(&args);
        validate_changes(&changes).unwrap();
        let body = build_patch_body(&changes);
        assert_eq!(
            body,
            json!({
                "allow-lan": true,
                "tun": { "enable": true },
                "port": 7890
            })
        );
        let object = body.as_object().unwrap();
        assert_eq!(object.len(), 3);
        assert_eq!(object["tun"].as_object().unwrap().len(), 1);
        for key in [
            "ipv6",
            "sniffing",
            "tcp-concurrent",
            "log-level",
            "socks-port",
            "mixed-port",
            "redir-port",
            "tproxy-port",
        ] {
            assert!(!object.contains_key(key), "不应发送未指定字段 {key}");
        }
    }

    #[test]
    fn 全部字段映射为官方_patch_字段() {
        let args = args_with(|args| {
            args.allow_lan = Some(SwitchArg::Off);
            args.ipv6 = Some(SwitchArg::On);
            args.sniffing = Some(SwitchArg::Off);
            args.tcp_concurrent = Some(SwitchArg::On);
            args.tun = Some(SwitchArg::Off);
            args.log_level = Some(LogLevelArg::Debug);
            args.http_port = Some(0);
            args.socks_port = Some(7891);
            args.mixed_port = Some(7890);
            args.redir_port = Some(7892);
            args.tproxy_port = Some(7893);
        });
        let changes = changes_from_args(&args);
        validate_changes(&changes).unwrap();
        assert_eq!(
            build_patch_body(&changes),
            json!({
                "allow-lan": false,
                "ipv6": true,
                "sniffing": false,
                "tcp-concurrent": true,
                "tun": { "enable": false },
                "log-level": "debug",
                "port": 0,
                "socks-port": 7891,
                "mixed-port": 7890,
                "redir-port": 7892,
                "tproxy-port": 7893
            })
        );
    }

    #[test]
    fn 端口冲突在发请求前被拒绝() {
        let args = args_with(|args| {
            args.http_port = Some(7890);
            args.mixed_port = Some(7890);
        });
        let err = validate_changes(&changes_from_args(&args)).unwrap_err();
        let message = err.to_string();
        assert!(message.contains("7890"), "{message}");
        assert!(message.contains("http-port"), "{message}");
        assert!(message.contains("mixed-port"), "{message}");
        assert!(message.contains("未发送任何请求"), "{message}");
    }

    #[test]
    fn 零端口不参与冲突校验() {
        let args = args_with(|args| {
            args.http_port = Some(0);
            args.socks_port = Some(0);
            args.mixed_port = Some(0);
        });
        assert!(validate_changes(&changes_from_args(&args)).is_ok());
    }

    #[test]
    fn 读回全部匹配时无未生效项() {
        let args = args_with(|args| {
            args.ipv6 = Some(SwitchArg::On);
            args.sniffing = Some(SwitchArg::Off);
            args.tcp_concurrent = Some(SwitchArg::On);
            args.tun = Some(SwitchArg::On);
            args.log_level = Some(LogLevelArg::Warning);
            args.http_port = Some(0);
            args.mixed_port = Some(7890);
        });
        let changes = changes_from_args(&args);
        let readback = parse_configs(json!({
            "ipv6": true,
            "sniffing": false,
            "tcp-concurrent": true,
            "tun": { "enable": true },
            "log-level": "warning",
            "port": 0,
            "mixed-port": 7890
        }));
        assert!(check_applied(&changes, &readback).is_empty());
        // 读回响应省略 port 字段时等效于 0/closed，也应视为生效
        let readback_without_port = parse_configs(json!({
            "ipv6": true,
            "sniffing": false,
            "tcp-concurrent": true,
            "tun": { "enable": true },
            "log-level": "warning",
            "mixed-port": 7890
        }));
        assert!(check_applied(&changes, &readback_without_port).is_empty());
    }

    #[test]
    fn 读回不一致列出未生效字段() {
        let args = args_with(|args| {
            args.allow_lan = Some(SwitchArg::On);
            args.ipv6 = Some(SwitchArg::On);
            args.tun = Some(SwitchArg::On);
            args.log_level = Some(LogLevelArg::Debug);
            args.http_port = Some(7890);
        });
        let changes = changes_from_args(&args);
        let readback = parse_configs(json!({
            "allow-lan": true,
            "ipv6": false,
            "tun": { "enable": false },
            "log-level": "debug",
            "port": 0
        }));
        let mismatches = check_applied(&changes, &readback);
        let labels: Vec<&str> = mismatches.iter().map(|m| m.label).collect();
        assert_eq!(labels, vec!["ipv6", "tun.enable", "http-port"]);
        let descriptions: Vec<String> = mismatches.iter().map(Mismatch::describe).collect();
        assert_eq!(
            descriptions,
            vec![
                "ipv6（期望 on，实际 off）",
                "tun.enable（期望 on，实际 off）",
                "http-port（期望 7890，实际 closed）"
            ]
        );
    }

    #[test]
    fn 关闭端口未生效同样被列出() {
        let args = args_with(|args| args.http_port = Some(0));
        let changes = changes_from_args(&args);
        let readback = parse_configs(json!({ "port": 7890 }));
        let mismatches = check_applied(&changes, &readback);
        assert_eq!(mismatches.len(), 1);
        assert_eq!(
            mismatches[0].describe(),
            "http-port（期望 closed，实际 7890）"
        );
    }

    #[test]
    fn 展示行包含全部配置项且零端口显示_closed() {
        let configs = parse_configs(json!({
            "mode": "global",
            "log-level": "debug",
            "allow-lan": true,
            "ipv6": false,
            "sniffing": true,
            "tcp-concurrent": false,
            "tun": { "enable": true },
            "port": 8080,
            "socks-port": 0,
            "mixed-port": 7890,
            "redir-port": 0,
            "tproxy-port": 7893
        }));
        let rows = config_rows(&configs);
        let labels: Vec<&str> = rows.iter().map(|row| row[0].as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "mode",
                "log-level",
                "allow-lan",
                "ipv6",
                "sniffing",
                "tcp-concurrent",
                "tun.enable",
                "http-port",
                "socks-port",
                "mixed-port",
                "redir-port",
                "tproxy-port"
            ]
        );
        let values: Vec<&str> = rows.iter().map(|row| row[1].as_str()).collect();
        assert_eq!(
            values,
            vec![
                "global", "debug", "on", "off", "on", "off", "on", "8080", "closed", "7890",
                "closed", "7893"
            ]
        );
        assert_eq!(rows.len(), 12);
        assert!(rows.iter().all(|row| row.len() == 3));
    }

    #[test]
    fn 风险提示只针对相关修改() {
        let ipv6 = changes_from_args(&args_with(|args| args.ipv6 = Some(SwitchArg::On)));
        assert!(risk_notes(&ipv6).is_empty());

        let tun = changes_from_args(&args_with(|args| args.tun = Some(SwitchArg::Off)));
        let notes = risk_notes(&tun);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("TUN"));

        let lan_on = changes_from_args(&args_with(|args| args.allow_lan = Some(SwitchArg::On)));
        let notes = risk_notes(&lan_on);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("局域网"));

        let lan_off = changes_from_args(&args_with(|args| args.allow_lan = Some(SwitchArg::Off)));
        assert!(risk_notes(&lan_off).is_empty());

        let port = changes_from_args(&args_with(|args| args.mixed_port = Some(7890)));
        let notes = risk_notes(&port);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("监听"));
    }
}
