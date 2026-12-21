//! 命令行接口定义（clap derive 模式）。
//!
//! 全局参数 `--api` / `--secret` 支持环境变量回退（`MIHOMO_API` / `MIHOMO_SECRET`）。
//! 新增子命令的流程：在 `Command` 枚举加变体并写中文 doc 注释 → 在 `cmds/` 下建同名模块 → 在 `main.rs` 的 match 中分发。

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    version,
    about = "mihomo-cli — 管理本机 mihomo (Clash Meta) 实例",
    long_about = "通过 mihomo 外部控制器 REST API (默认 127.0.0.1:9090) 与 systemd 用户服务进行管理"
)]
pub struct Cli {
    /// mihomo 外部控制器地址
    #[arg(
        long,
        global = true,
        default_value = "http://127.0.0.1:9090",
        env = "MIHOMO_API"
    )]
    pub api: String,

    /// API secret（未提供时读取 ~/.config/mihomo/mihomo.env）
    #[arg(short, long, global = true, env = "MIHOMO_SECRET")]
    pub secret: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// 运行状态总览：版本、模式、端口、各策略组当前选中
    Status,

    /// 节点操作：列出 / 测速 / 切换
    Proxy {
        #[command(subcommand)]
        action: ProxyAction,
    },

    /// 策略组操作
    Group {
        #[command(subcommand)]
        action: GroupAction,
    },

    /// 分流规则
    Rule {
        #[command(subcommand)]
        action: RuleAction,
    },

    /// 活动连接
    Conn {
        #[command(subcommand)]
        action: ConnAction,
    },

    /// 实时跟踪 mihomo 日志（Ctrl-C 退出）
    Logs {
        /// 日志级别: info / warning / error / debug / silent
        #[arg(long, default_value = "info")]
        level: String,
    },

    /// 查看或切换运行模式
    Mode {
        /// 不提供时显示当前模式
        mode: Option<ModeArg>,
    },

    /// 配置操作
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// 管理 systemd 用户服务 mihomo.service
    Service {
        #[command(subcommand)]
        action: ServiceAction,
    },

    /// 订阅管理：命名保存多份订阅、切换当前订阅、拉取更新
    Sub {
        #[command(subcommand)]
        action: SubAction,
    },

    /// 查看 mihomo 当前版本并检查是否有新版本
    Version,

    /// 在线升级 mihomo 内核（调用 /upgrade 自升级端点）
    Upgrade,

    /// 升级 mihomo-cli 客户端自身（从 GitHub Releases 下载并校验 SHA256 后原地替换）
    SelfUpgrade {
        /// 仅检查是否有新版本，不下载安装
        #[arg(long)]
        check: bool,

        /// 指定要安装的版本，如 v0.2.0（默认最新）
        #[arg(long)]
        version: Option<String>,

        /// 已是最新也强制重新下载安装
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
pub enum ProxyAction {
    /// 列出节点；指定策略组名则列出该组节点，否则列出全部节点
    ///
    /// 组名支持唯一子串匹配（如 `国外` → `🌐 国外流量`），匹配不唯一时会列出候选。
    /// 默认按最近一次延迟升序排列（无延迟数据排最后），`--sort name` 改按名称排序
    List {
        group: Option<String>,
        /// 排序方式：delay（默认）按最近一次延迟升序，无数据排最后；name 按名称
        #[arg(long, value_enum, default_value = "delay")]
        sort: SortArg,
    },

    /// 延迟测试并排序；指定策略组名只测该组，否则测全部节点
    Test {
        /// 策略组名（支持唯一子串匹配）
        group: Option<String>,
        /// 超时时间（毫秒）
        #[arg(long, default_value_t = 5000)]
        timeout: u64,
    },

    /// 切换策略组的选中节点
    ///
    /// 组名与节点名均支持唯一子串匹配（如 `国外` / `香港`），匹配不唯一时会列出候选
    Select { group: String, name: String },

    /// 从订阅拉取最新节点并热更新（同 sub update）
    Update,
}

#[derive(Subcommand)]
pub enum GroupAction {
    /// 列出策略组、类型与当前选中
    List,
}

#[derive(Subcommand)]
pub enum RuleAction {
    /// 列出分流规则
    List,
}

#[derive(Subcommand)]
pub enum ConnAction {
    /// 列出活动连接
    List {
        /// 最多显示条数
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
    },

    /// 关闭连接
    Close {
        /// 关闭全部活动连接
        #[arg(long)]
        all: bool,
    },
}

#[derive(Subcommand)]
pub enum ConfigAction {
    /// 热重载 ~/.config/mihomo/config.yaml
    Reload,

    /// 查看当前运行时配置（GET /configs，不写 config.yaml）
    Show,

    /// 修改运行时配置（PATCH /configs，只发送指定字段，不写 config.yaml）
    Set {
        #[command(flatten)]
        args: ConfigSetArgs,
    },
}

/// `config set` 的可选修改项：全部可选，但至少提供一个；未指定的字段不会发送。
#[derive(Args, Clone, Debug, Default)]
pub struct ConfigSetArgs {
    /// 局域网访问：on 允许局域网设备访问代理端口，off 仅本机访问
    #[arg(long, value_enum, ignore_case = true, value_name = "on|off")]
    pub allow_lan: Option<SwitchArg>,

    /// IPv6：on 允许 IPv6 解析与连接，off 关闭
    #[arg(long, value_enum, ignore_case = true, value_name = "on|off")]
    pub ipv6: Option<SwitchArg>,

    /// 域名嗅探：on 开启，off 关闭（实际效果取决于配置中的嗅探器）
    #[arg(long, value_enum, ignore_case = true, value_name = "on|off")]
    pub sniffing: Option<SwitchArg>,

    /// TCP 并发：on 并发尝试多个目标地址，off 关闭
    #[arg(long, value_enum, ignore_case = true, value_name = "on|off")]
    pub tcp_concurrent: Option<SwitchArg>,

    /// TUN 模式：on 开启，off 关闭（需要可用 TUN 配置与系统权限）
    #[arg(long, value_enum, ignore_case = true, value_name = "on|off")]
    pub tun: Option<SwitchArg>,

    /// 日志级别：silent / error / warning / info / debug
    #[arg(
        long,
        value_enum,
        ignore_case = true,
        value_name = "silent|error|warning|info|debug"
    )]
    pub log_level: Option<LogLevelArg>,

    /// HTTP 监听端口（0-65535；0 表示关闭该监听）
    #[arg(long, value_parser = parse_port, allow_negative_numbers = true, value_name = "PORT")]
    pub http_port: Option<u16>,

    /// SOCKS 监听端口（0-65535；0 表示关闭该监听）
    #[arg(long, value_parser = parse_port, allow_negative_numbers = true, value_name = "PORT")]
    pub socks_port: Option<u16>,

    /// Mixed 监听端口（0-65535；0 表示关闭该监听）
    #[arg(long, value_parser = parse_port, allow_negative_numbers = true, value_name = "PORT")]
    pub mixed_port: Option<u16>,

    /// Redir 监听端口（0-65535；0 表示关闭该监听）
    #[arg(long, value_parser = parse_port, allow_negative_numbers = true, value_name = "PORT")]
    pub redir_port: Option<u16>,

    /// TProxy 监听端口（0-65535；0 表示关闭该监听）
    #[arg(long, value_parser = parse_port, allow_negative_numbers = true, value_name = "PORT")]
    pub tproxy_port: Option<u16>,
}

/// 运行时开关取值：on / off；兼容 enable / disable、true / false，且大小写不敏感。
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum SwitchArg {
    /// 开启
    #[value(alias = "enable", alias = "true")]
    On,
    /// 关闭
    #[value(alias = "disable", alias = "false")]
    Off,
}

impl SwitchArg {
    pub fn as_bool(self) -> bool {
        matches!(self, SwitchArg::On)
    }
}

/// 运行时日志级别（与 mihomo `/configs` 的 log-level 取值一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum LogLevelArg {
    Silent,
    Error,
    Warning,
    Info,
    Debug,
}

impl LogLevelArg {
    pub fn as_str(self) -> &'static str {
        match self {
            LogLevelArg::Silent => "silent",
            LogLevelArg::Error => "error",
            LogLevelArg::Warning => "warning",
            LogLevelArg::Info => "info",
            LogLevelArg::Debug => "debug",
        }
    }
}

/// 解析端口参数：必须是 0-65535 的十进制整数。
fn parse_port(raw: &str) -> Result<u16, String> {
    raw.parse::<u16>()
        .map_err(|_| format!("端口必须是 0-65535 的整数，收到: {raw}"))
}

#[derive(Subcommand)]
pub enum ServiceAction {
    /// 重启 mihomo 服务并等待 API 恢复
    Restart,

    /// 查看 mihomo 服务状态
    Status,
}

#[derive(Subcommand)]
pub enum SubAction {
    /// 列出命名订阅（地址默认脱敏），★ 标记当前生效的订阅
    List,

    /// 添加命名订阅（不自动切换）
    Add {
        /// 订阅名（1-64 字符，不能含 / \ : * ? " < > |）
        name: String,
        /// 订阅地址（http:// 或 https://）
        url: String,
        /// 同名订阅已存在时覆盖
        #[arg(long)]
        force: bool,
    },

    /// 切换当前订阅（同步更新脚本读取的 subscription.url）
    Use {
        /// 订阅名
        name: String,
        /// 切换后立即执行订阅更新脚本
        #[arg(long)]
        update: bool,
    },

    /// 删除命名订阅（正在生效的订阅需先切换走）
    Remove {
        /// 订阅名
        name: String,
    },

    /// 拉取订阅并热更新配置
    Update,

    /// 查看当前订阅地址（默认脱敏显示，隐藏 token）
    Url {
        /// 完整回显订阅地址（含 token，勿贴入公开渠道）
        #[arg(long)]
        reveal: bool,
    },

    /// 直接设置当前地址（不属于任何命名订阅；每小时定时更新同样生效）
    SetUrl { url: String },
}

#[derive(Clone, ValueEnum)]
pub enum ModeArg {
    Rule,
    Global,
    Direct,
}

impl ModeArg {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModeArg::Rule => "rule",
            ModeArg::Global => "global",
            ModeArg::Direct => "direct",
        }
    }
}

#[derive(Clone, ValueEnum)]
pub enum SortArg {
    /// 按最近一次延迟升序，无延迟数据的排最后
    Delay,
    /// 按名称排序
    Name,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    fn parse_set(extra: &[&str]) -> ConfigSetArgs {
        let mut argv = vec!["mihomo-cli", "config", "set"];
        argv.extend_from_slice(extra);
        let cli = Cli::try_parse_from(argv).expect("参数应能解析");
        match cli.command {
            Command::Config {
                action: ConfigAction::Set { args },
            } => args,
            _ => panic!("应解析为 config set"),
        }
    }

    #[test]
    fn 解析合法端口() {
        assert_eq!(parse_port("0").unwrap(), 0);
        assert_eq!(parse_port("7890").unwrap(), 7890);
        assert_eq!(parse_port("65535").unwrap(), 65535);
    }

    #[test]
    fn 非法端口报中文错误() {
        for raw in ["65536", "-1", "abc", "", " 80"] {
            let err = parse_port(raw).unwrap_err();
            assert!(err.contains("0-65535"), "{raw}: {err}");
        }
    }

    #[test]
    fn 开关支持_aliases_与大小写不敏感() {
        assert!(SwitchArg::On.as_bool());
        assert!(!SwitchArg::Off.as_bool());

        let args = parse_set(&[
            "--allow-lan",
            "enable",
            "--ipv6",
            "ON",
            "--sniffing",
            "true",
            "--tcp-concurrent",
            "FALSE",
            "--tun",
            "disable",
        ]);
        assert_eq!(args.allow_lan, Some(SwitchArg::On));
        assert_eq!(args.ipv6, Some(SwitchArg::On));
        assert_eq!(args.sniffing, Some(SwitchArg::On));
        assert_eq!(args.tcp_concurrent, Some(SwitchArg::Off));
        assert_eq!(args.tun, Some(SwitchArg::Off));
        assert!(args.log_level.is_none());
        assert!(args.http_port.is_none());
    }

    #[test]
    fn 解析全部_config_set_参数() {
        let args = parse_set(&[
            "--allow-lan",
            "off",
            "--ipv6",
            "on",
            "--sniffing",
            "off",
            "--tcp-concurrent",
            "on",
            "--tun",
            "on",
            "--log-level",
            "WARNING",
            "--http-port",
            "8080",
            "--socks-port",
            "0",
            "--mixed-port",
            "7890",
            "--redir-port",
            "7892",
            "--tproxy-port",
            "7893",
        ]);
        assert_eq!(args.allow_lan, Some(SwitchArg::Off));
        assert_eq!(args.ipv6, Some(SwitchArg::On));
        assert_eq!(args.sniffing, Some(SwitchArg::Off));
        assert_eq!(args.tcp_concurrent, Some(SwitchArg::On));
        assert_eq!(args.tun, Some(SwitchArg::On));
        assert_eq!(args.log_level, Some(LogLevelArg::Warning));
        assert_eq!(args.http_port, Some(8080));
        assert_eq!(args.socks_port, Some(0));
        assert_eq!(args.mixed_port, Some(7890));
        assert_eq!(args.redir_port, Some(7892));
        assert_eq!(args.tproxy_port, Some(7893));
    }

    #[test]
    fn config_set_无参数也能解析为空修改() {
        let args = parse_set(&[]);
        assert!(args.allow_lan.is_none());
        assert!(args.ipv6.is_none());
        assert!(args.sniffing.is_none());
        assert!(args.tcp_concurrent.is_none());
        assert!(args.tun.is_none());
        assert!(args.log_level.is_none());
        assert!(args.http_port.is_none());
        assert!(args.socks_port.is_none());
        assert!(args.mixed_port.is_none());
        assert!(args.redir_port.is_none());
        assert!(args.tproxy_port.is_none());
    }

    #[test]
    fn 非法开关与日志级别被_clap_拒绝() {
        for argv in [
            ["mihomo-cli", "config", "set", "--ipv6", "maybe"],
            ["mihomo-cli", "config", "set", "--log-level", "verbose"],
            ["mihomo-cli", "config", "set", "--tun", "2"],
        ] {
            let err = Cli::try_parse_from(argv).err().expect("非法取值应被拒绝");
            assert_eq!(err.kind(), ErrorKind::InvalidValue, "{argv:?}");
        }
    }

    #[test]
    fn 非法端口被_clap_拒绝且提示范围() {
        for argv in [
            ["mihomo-cli", "config", "set", "--http-port", "70000"],
            ["mihomo-cli", "config", "set", "--socks-port", "-1"],
            ["mihomo-cli", "config", "set", "--mixed-port", "abc"],
        ] {
            let err = Cli::try_parse_from(argv).err().expect("非法端口应被拒绝");
            assert!(
                matches!(
                    err.kind(),
                    ErrorKind::InvalidValue | ErrorKind::ValueValidation
                ),
                "{argv:?}: {err}"
            );
            assert!(err.to_string().contains("0-65535"), "{argv:?}: {err}");
        }
    }

    #[test]
    fn config_show_与_reload_子命令可解析() {
        let show = Cli::try_parse_from(["mihomo-cli", "config", "show"]).unwrap();
        assert!(matches!(
            show.command,
            Command::Config {
                action: ConfigAction::Show
            }
        ));
        let reload = Cli::try_parse_from(["mihomo-cli", "config", "reload"]).unwrap();
        assert!(matches!(
            reload.command,
            Command::Config {
                action: ConfigAction::Reload
            }
        ));
    }
}
