//! mihomo REST API 响应的 serde 反序列化模型。
//!
//! 字段与 mihomo 外部控制器返回的 JSON 一一对应；API 返回的 kebab-case 字段通过
//! `#[serde(rename)]` 映射为 snake_case。列表/详情字段大量可选，缺失时降级为 `-`。
//!
//! `/configs` 在 mihomo 不同版本/配置下可能缺省字段或返回 `null`，因此 [`Configs`]
//! 对每个字段做容错映射：缺失或类型异常时回退合理默认值（mode=`rule`、log-level=`info`、
//! 开关=`false`、端口=未监听），避免单个字段导致整个配置无法展示或核对。

use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Version {
    pub version: String,
    #[serde(default)]
    pub meta: bool,
}

const DEFAULT_MODE: &str = "rule";
const DEFAULT_LOG_LEVEL: &str = "info";

/// `/configs` 中的 `tun` 子对象；目前仅关心 `enable`，其余 TUN 参数忽略。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TunConfig {
    pub enable: bool,
}

impl<'de> Deserialize<'de> for TunConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Self {
            enable: match Option::<Value>::deserialize(deserializer)? {
                Some(Value::Object(map)) => map.get("enable").is_some_and(bool_from_json),
                Some(Value::Bool(enabled)) => enabled,
                _ => false,
            },
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Configs {
    #[serde(default, deserialize_with = "port_or_none")]
    pub port: Option<u16>,
    #[serde(rename = "socks-port", default, deserialize_with = "port_or_none")]
    pub socks_port: Option<u16>,
    #[serde(rename = "redir-port", default, deserialize_with = "port_or_none")]
    pub redir_port: Option<u16>,
    #[serde(rename = "tproxy-port", default, deserialize_with = "port_or_none")]
    pub tproxy_port: Option<u16>,
    #[serde(rename = "mixed-port", default, deserialize_with = "port_or_none")]
    pub mixed_port: Option<u16>,
    #[serde(default = "default_mode", deserialize_with = "mode_or_default")]
    pub mode: String,
    #[serde(
        rename = "log-level",
        default = "default_log_level",
        deserialize_with = "log_level_or_default"
    )]
    pub log_level: String,
    #[serde(rename = "allow-lan", default, deserialize_with = "bool_or_false")]
    pub allow_lan: bool,
    #[serde(default, deserialize_with = "bool_or_false")]
    pub ipv6: bool,
    #[serde(default, deserialize_with = "bool_or_false")]
    pub sniffing: bool,
    #[serde(rename = "tcp-concurrent", default, deserialize_with = "bool_or_false")]
    pub tcp_concurrent: bool,
    #[serde(default)]
    pub tun: TunConfig,
}

fn default_mode() -> String {
    DEFAULT_MODE.to_string()
}

fn default_log_level() -> String {
    DEFAULT_LOG_LEVEL.to_string()
}

/// 将 JSON 值容错解析为布尔值：布尔原样；数字非 0 为真；字符串 true/1/on/yes 为真；
/// `null`、缺失或其他类型一律为假。
fn bool_from_json(value: &Value) -> bool {
    match value {
        Value::Bool(enabled) => *enabled,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => matches!(
            text.trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "on" | "yes"
        ),
        _ => false,
    }
}

fn bool_or_false<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<Value>::deserialize(deserializer)?
        .as_ref()
        .is_some_and(bool_from_json))
}

/// 将 JSON 值容错解析为端口：接受 `u16` 数字或十进制字符串，其余返回 `None`。
fn port_from_json(value: &Value) -> Option<u16> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|n| u16::try_from(n).ok()),
        Value::String(text) => text.trim().parse::<u16>().ok(),
        _ => None,
    }
}

fn port_or_none<'de, D>(deserializer: D) -> Result<Option<u16>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<Value>::deserialize(deserializer)?
        .as_ref()
        .and_then(port_from_json))
}

fn string_or(value: Option<Value>, default: &str) -> String {
    value
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|text| !text.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn mode_or_default<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(string_or(
        Option::<Value>::deserialize(deserializer)?,
        DEFAULT_MODE,
    ))
}

fn log_level_or_default<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(string_or(
        Option::<Value>::deserialize(deserializer)?,
        DEFAULT_LOG_LEVEL,
    ))
}

#[derive(Deserialize, Clone)]
pub struct HistoryItem {
    pub delay: Option<u64>,
}

#[derive(Deserialize, Clone)]
pub struct Proxy {
    pub name: String,
    #[serde(rename = "type")]
    pub ptype: String,
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub all: Option<Vec<String>>,
    #[serde(default)]
    pub history: Vec<HistoryItem>,
}

impl Proxy {
    /// 组类型（Selector/Fallback/URLTest 等）的节点带有 all 列表
    pub fn is_group(&self) -> bool {
        self.all.is_some()
    }

    pub fn last_delay(&self) -> Option<u64> {
        self.history.last().and_then(|h| h.delay).filter(|d| *d > 0)
    }
}

#[derive(Deserialize)]
pub struct ProxiesResp {
    pub proxies: HashMap<String, Proxy>,
}

/// /providers/proxies 中的 provider：vehicleType 为 HTTP/File/Inline；
/// 内置的 Compatible provider 是顶层节点副本，使用方需自行跳过
#[derive(Deserialize)]
pub struct Provider {
    #[serde(rename = "vehicleType")]
    pub vehicle_type: String,
    #[serde(default)]
    pub proxies: Vec<Proxy>,
}

#[derive(Deserialize)]
pub struct ProvidersResp {
    pub providers: HashMap<String, Provider>,
}

#[derive(Deserialize)]
pub struct Rule {
    #[serde(rename = "type")]
    pub rtype: String,
    pub payload: String,
    pub proxy: String,
}

#[derive(Deserialize)]
pub struct RulesResp {
    pub rules: Vec<Rule>,
}

#[derive(Deserialize)]
pub struct ConnectionMeta {
    pub network: Option<String>,
    #[serde(rename = "type")]
    pub ctype: Option<String>,
    pub host: Option<String>,
    #[serde(rename = "destinationIP")]
    pub destination_ip: Option<String>,
    #[serde(rename = "destinationPort")]
    pub destination_port: Option<String>,
}

#[derive(Deserialize)]
pub struct Connection {
    pub metadata: ConnectionMeta,
    #[serde(default)]
    pub chains: Vec<String>,
    pub rule: Option<String>,
    #[serde(default)]
    pub download: u64,
    #[serde(default)]
    pub upload: u64,
}

#[derive(Deserialize)]
pub struct ConnectionsResp {
    pub connections: Option<Vec<Connection>>,
    #[serde(rename = "downloadTotal")]
    pub download_total: u64,
    #[serde(rename = "uploadTotal")]
    pub upload_total: u64,
}

#[cfg(test)]
mod tests {
    use super::Configs;
    use serde_json::json;

    fn parse(value: serde_json::Value) -> Configs {
        serde_json::from_value(value).expect("配置响应应能解析")
    }

    #[test]
    fn 解析完整配置响应() {
        let configs = parse(json!({
            "port": 7890,
            "socks-port": 7891,
            "redir-port": 7892,
            "tproxy-port": 7893,
            "mixed-port": 7894,
            "allow-lan": true,
            "mode": "global",
            "log-level": "debug",
            "ipv6": true,
            "sniffing": true,
            "tcp-concurrent": true,
            "tun": { "enable": true, "device": "Meta", "stack": "system" }
        }));
        assert_eq!(configs.port, Some(7890));
        assert_eq!(configs.socks_port, Some(7891));
        assert_eq!(configs.redir_port, Some(7892));
        assert_eq!(configs.tproxy_port, Some(7893));
        assert_eq!(configs.mixed_port, Some(7894));
        assert_eq!(configs.mode, "global");
        assert_eq!(configs.log_level, "debug");
        assert!(configs.allow_lan);
        assert!(configs.ipv6);
        assert!(configs.sniffing);
        assert!(configs.tcp_concurrent);
        assert!(configs.tun.enable);
    }

    #[test]
    fn 缺失字段回退默认值() {
        let configs = parse(json!({}));
        assert_eq!(configs.port, None);
        assert_eq!(configs.socks_port, None);
        assert_eq!(configs.redir_port, None);
        assert_eq!(configs.tproxy_port, None);
        assert_eq!(configs.mixed_port, None);
        assert_eq!(configs.mode, "rule");
        assert_eq!(configs.log_level, "info");
        assert!(!configs.allow_lan);
        assert!(!configs.ipv6);
        assert!(!configs.sniffing);
        assert!(!configs.tcp_concurrent);
        assert!(!configs.tun.enable);
    }

    #[test]
    fn 字段为_null或类型异常时容错() {
        let configs = parse(json!({
            "port": "7890",
            "socks-port": null,
            "mixed-port": 70000,
            "redir-port": -1,
            "tproxy-port": "abc",
            "mode": null,
            "log-level": "",
            "allow-lan": "on",
            "ipv6": 1,
            "sniffing": null,
            "tcp-concurrent": "false",
            "tun": null
        }));
        assert_eq!(configs.port, Some(7890));
        assert_eq!(configs.socks_port, None);
        assert_eq!(configs.mixed_port, None);
        assert_eq!(configs.redir_port, None);
        assert_eq!(configs.tproxy_port, None);
        assert_eq!(configs.mode, "rule");
        assert_eq!(configs.log_level, "info");
        assert!(configs.allow_lan);
        assert!(configs.ipv6);
        assert!(!configs.sniffing);
        assert!(!configs.tcp_concurrent);
        assert!(!configs.tun.enable);
    }

    #[test]
    fn 端口零保留为已关闭() {
        assert_eq!(parse(json!({ "port": 0 })).port, Some(0));
        assert_eq!(parse(json!({ "mixed-port": "0" })).mixed_port, Some(0));
    }

    #[test]
    fn tun对象与布尔值均可识别() {
        assert!(parse(json!({ "tun": { "enable": true } })).tun.enable);
        assert!(!parse(json!({ "tun": { "enable": false } })).tun.enable);
        assert!(!parse(json!({ "tun": {} })).tun.enable);
        assert!(parse(json!({ "tun": true })).tun.enable);
        assert!(!parse(json!({ "tun": false })).tun.enable);
    }
}
