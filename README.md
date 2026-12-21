# mihomo-cli

[![GitHub Release](https://img.shields.io/github/v/release/lennan747/mihomo-cli)](https://github.com/lennan747/mihomo-cli/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/lennan747/mihomo-cli/ci.yml?branch=master&label=ci)](https://github.com/lennan747/mihomo-cli/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

管理本机 mihomo (Clash Meta) 实例的命令行工具。通过 mihomo 的外部控制器 REST API（默认 `http://127.0.0.1:9090`）与 `systemctl --user` 用户服务进行交互，提供状态查看、节点切换、延迟测试、日志跟踪、运行时设置、订阅更新、内核升级等功能。

> **能力边界**：mihomo-cli 只是 mihomo 内核的控制端，**不包含内核本体**，也不提供 GUI 或系统代理/TUN 接管实现（`config set --tun on` 仅切换内核已有的 TUN 运行时开关，前提是 `config.yaml` 已配置可用的 TUN 参数且具备相应权限）。它管理的是本机已部署并运行的 mihomo 实例；若尚未部署内核，请先按 mihomo 官方文档安装并启动，再用本工具管理。它也**不替代** Clash Verge 等「内核 + GUI + 系统代理/TUN」一体化客户端。

## 特性

- **状态总览**：版本、运行模式、监听端口、各策略组当前选中，一屏可见。
- **节点管理**：节点/策略组列表、延迟测试（单节点并发测或按组整体测）、切换选中节点。
- **分流与连接**：分流规则列表、活动连接查看（含链路与流量）、一键关闭全部连接。
- **实时日志**：WebSocket 跟踪 mihomo 日志流，按级别过滤，Ctrl-C 退出。
- **运行时设置**：`config show` 查看当前运行配置（mode、日志级别、局域网、IPv6、嗅探、TCP 并发、TUN 与各监听端口）；`config set` 按字段热修改（`PATCH /configs`），只发送指定字段、不写 `config.yaml`，写入后重新读取逐项核对并报告未生效字段。
- **热操作**：运行模式切换、运行时配置修改、配置热重载，均不重启服务。
- **服务与订阅**：systemd 用户服务重启/状态查询；命名保存多份订阅、一键切换，手动更新与每小时定时任务走同一脚本。
- **版本与升级**：对照 GitHub 最新 release 检查更新，调用 `/upgrade` 端点在线升级内核；`self-upgrade` 从 GitHub Releases 下载并 SHA256 校验后原地升级 CLI 自身。
- **终端样式**：统一的圆角框 dashboard（标题内嵌顶边、底栏汇总），按可见宽度对齐（中文/emoji 不错位），TTY 自适应颜色。

## 目录

- [安装](#安装)
- [快速开始](#快速开始)
- [命令](#命令)
  - [通用](#通用)
  - [status](#status)
  - [proxy](#proxy)
  - [group](#group)
  - [rule](#rule)
  - [conn](#conn)
  - [logs](#logs)
  - [mode](#mode)
  - [config](#config)
  - [service](#service)
  - [sub](#sub)
  - [version](#version)
  - [upgrade](#upgrade)
  - [self-upgrade](#self-upgrade)
- [运行时环境](#运行时环境)
- [配置与凭据安全](#配置与凭据安全)
- [退出码](#退出码)
- [故障排查](#故障排查)
- [开发](#开发)

## 安装

> 要求：Linux / macOS arm64 / Windows x86_64（`service` 依赖 systemd 用户服务，`sub update` / `sub use --update` 依赖本机订阅更新脚本，仅 Linux 可用；其余命令跨平台）；源码安装要求 Rust >= 1.80；一键安装支持 SHA256 校验。

### 一键安装（推荐）

从 GitHub Releases 拉取最新二进制，自动校验 SHA256。

Linux / macOS：

```bash
curl -fsSL https://raw.githubusercontent.com/lennan747/mihomo-cli/master/install.sh | sh
```

- 安装到 `~/.local/bin/mihomo-cli`（可用 `MIHOMO_CLI_INSTALL_DIR` 覆盖）。
- 指定版本：`MIHOMO_CLI_VERSION=v0.5.0 curl -fsSL https://raw.githubusercontent.com/lennan747/mihomo-cli/master/install.sh | sh`。

Windows（PowerShell 5.1+，x86_64）：

```powershell
irm https://raw.githubusercontent.com/lennan747/mihomo-cli/master/install.ps1 | iex
```

- 安装到 `%LOCALAPPDATA%\mihomo-cli\bin\mihomo-cli.exe`，并自动加入用户 PATH（**新开终端生效**）。
- 可用环境变量覆盖：`MIHOMO_CLI_VERSION`（指定版本）、`MIHOMO_CLI_INSTALL_DIR`（安装目录）、`MIHOMO_CLI_NO_PATH=1`（跳过 PATH 写入）。

### cargo 安装

```bash
cargo install --git https://github.com/lennan747/mihomo-cli.git --locked
```

### 手动构建

```bash
git clone https://github.com/lennan747/mihomo-cli.git
cd mihomo-cli
cargo build --release --locked
install -m 0755 target/release/mihomo-cli ~/.local/bin/
```

安装后运行 `mihomo-cli status` 验证（见[快速开始](#快速开始)）；面向 AI Agent 的完整分步说明见 [docs/install-guide.md](docs/install-guide.md)。本工具强耦合于本机的 mihomo 部署环境（见[运行时环境](#运行时环境)），大多数命令需要 mihomo 已在本机运行。

## 快速开始

```bash
# 1. 状态总览：版本、模式、端口、各策略组当前选中
mihomo-cli status

# 2. 查看某策略组的节点与延迟
mihomo-cli proxy list PROXY
mihomo-cli proxy test PROXY

# 3. 切换节点
mihomo-cli proxy select PROXY "香港 01"

# 4. 跟踪实时日志（Ctrl-C 退出）
mihomo-cli logs

# 5. 订阅：查看命名订阅、切换并热重载
mihomo-cli sub list
mihomo-cli sub use 机场A --update

# 6. 运行时配置：查看与按字段修改（仅运行时生效，不写 config.yaml）
mihomo-cli config show
mihomo-cli config set --ipv6 off --log-level info
```

## 命令

### 通用

**全局选项**（所有子命令均可用）：

| 选项 | 说明 |
|---|---|
| `--api <url>` | mihomo 外部控制器地址，默认 `http://127.0.0.1:9090`；环境变量 `MIHOMO_API` |
| `-s, --secret <secret>` | API 鉴权密钥；环境变量 `MIHOMO_SECRET`；均未提供时读 `~/.config/mihomo/mihomo.env`（见[配置与凭据安全](#配置与凭据安全)） |

**输出样式**：表格统一为圆角框 dashboard（`╭── 标题 · 元信息 ──╮` / `├─┤` 分隔 / `╰──╯` 底边），面板标题与表头用英文，底栏为统计或提示；列宽按可见宽度对齐（中文按 2 列、几何符号按 1 列，ANSI 色码不计），超长内容截断补 `…`。延迟测试结果按延迟升序排列，超时节点排在末尾并显示 `timeout`；流量字节数按 1024 进制转为人类可读。

颜色仅当 stdout 为终端且未设置 `NO_COLOR` 时启用（延迟绿/黄/红、选中 `★` 绿、类型与规则灰）；管道或重定向到文件时自动降级为无色，框线布局不变。

```
╭───────────────── Status · mihomo v1.19.32 · meta=true ─────────────────╮
│ mode                                                              rule │
│ log-level                                                         info │
│ mixed-port                                                        7890 │
│ redir-port                                                        7892 │
╰────────────────────────────────────────────────────────────────────────╯
```

---

### status

运行状态总览。

```
mihomo-cli status
```

输出：mihomo 版本、运行模式、日志级别、局域网开关、监听端口（混合/SOCKS/HTTP/redir/tproxy，仅显示已启用的），以及全部策略组的类型与当前选中。

---

### proxy

节点操作：列出 / 测速 / 切换 / 更新。

#### proxy list

列出节点；指定策略组名则列出该组节点（标记当前选中 `★`），否则列出全部节点（含 proxy-providers 订阅节点，与顶层节点按名称去重合并）。默认按最近一次延迟**升序**排列，无延迟数据的节点排最后。

```
mihomo-cli proxy list [group] [--sort <delay|name>]
```

| 选项 | 必填 | 说明 |
|---|---|---|
| `--sort <delay\|name>` | 否 | 排序方式，默认 `delay`：按最近一次延迟升序，无数据排最后；`name`：按名称排序 |

```bash
mihomo-cli proxy list          # 全部节点，按最近一次延迟升序（无数据排最后）
mihomo-cli proxy list PROXY    # 某策略组的节点，★ 标记当前选中
mihomo-cli proxy list 国外     # 组名支持唯一子串匹配（→ 🌐 国外流量）
mihomo-cli proxy list --sort name  # 改按名称排序
```

> 延迟取 mihomo 缓存的最近一次测速记录（`proxy test` 或内核 url-test 产生），未测过的节点显示 `-` 并排最后；
> 想要**实时**排序结果用 [`proxy test`](#proxy-test)，它会主动测速并按延迟输出。
>
> mihomo 的代理/策略组**没有 ID，只能用名称寻址**；名称多带 emoji 前缀（如 `🌐 国外流量`），
> 因此组名与节点名支持**唯一子串匹配**（大小写不敏感），匹配不唯一时会列出候选让你写得更具体。

#### proxy test

延迟测试并按延迟排序；指定策略组名只测该组（mihomo 组内整体测），否则并发测全部节点。

```
mihomo-cli proxy test [group] [--timeout <毫秒>]
```

| 选项 | 必填 | 说明 |
|---|---|---|
| `--timeout <毫秒>` | 否 | 超时时间，默认 5000 |

```bash
mihomo-cli proxy test
mihomo-cli proxy test PROXY --timeout 3000
mihomo-cli proxy test 国外 --timeout 3000      # 组名同样支持唯一子串匹配
```

> 按组测试时无响应的节点不会出现在结果里，末尾汇总会给出 `responded` / `timeout` 计数。

#### proxy select

切换策略组的选中节点。

```
mihomo-cli proxy select <group> <name>
```

```bash
mihomo-cli proxy select PROXY "香港 01"
mihomo-cli proxy select 国外 新加坡             # 组名/节点名均支持唯一子串匹配
```

> 组名与节点名都支持唯一子串匹配；匹配不唯一（如 `香港`）或不存在时会报错并列出候选，**不会**误切。
> 匹配到的节点必然是目标组的成员，因此无需再手动核对。

#### proxy update

从订阅拉取最新节点并热更新，等价于 [`sub update`](#sub-update)。

```
mihomo-cli proxy update
```

---

### group

#### group list

列出全部策略组、类型、节点数与当前选中。

```
mihomo-cli group list
```

---

### rule

#### rule list

列出分流规则，按配置文件中的顺序编号展示。

```
mihomo-cli rule list
```

---

### conn

活动连接操作。

#### conn list

列出活动连接。

```
mihomo-cli conn list [-l <条数>]
```

| 选项 | 必填 | 说明 |
|---|---|---|
| `-l, --limit <条数>` | 否 | 最多显示条数，默认 20 |

输出：目标（域名优先，否则 IP:端口）、网络（tcp/udp）、命中规则、上下行流量、代理链路；顶部汇总累计流量。

#### conn close

关闭连接。影响面大，必须显式指定 `--all`。

```
mihomo-cli conn close --all
```

---

### logs

实时跟踪 mihomo 日志（WebSocket 日志流），Ctrl-C 退出。

```
mihomo-cli logs [--level <级别>]
```

| 选项 | 必填 | 说明 |
|---|---|---|
| `--level <级别>` | 否 | info / warning / error / debug / silent，默认 info |

---

### mode

查看或切换运行模式。切换经 API 热生效，不写配置文件（重启后回落到 `config.yaml` 的值）。

```
mihomo-cli mode [rule|global|direct]
```

```bash
mihomo-cli mode          # 查看当前模式
mihomo-cli mode global   # 切换为全局代理
```

---

### config

运行时配置的查看、修改与热重载。`config show` / `config set` 通过 mihomo 外部控制器读取和修改**当前运行状态**，不会写入 `~/.config/mihomo/config.yaml`；要让修改持久化，请修改 `config.yaml` 后执行 `config reload`（或重启服务）。

#### config show

查看当前运行时配置：`mode`、`log-level`、`allow-lan`（局域网）、`ipv6`、`sniffing`（域名嗅探）、`tcp-concurrent`（TCP 并发）、`tun.enable`（TUN），以及 HTTP / SOCKS / Mixed / Redir / TProxy 五个监听端口；端口为 `0` 时显示 `closed`。

```
mihomo-cli config show
```

```
╭────────────────────────────── Config · runtime ──────────────────────────────╮
│ setting            value        description                                  │
├──────────────────────────────────────────────────────────────────────────────┤
│ mode               rule         运行模式                                     │
│ log-level          info         日志级别                                     │
│ allow-lan          off          局域网访问                                   │
│ ipv6               off          IPv6 解析与连接                              │
│ sniffing           off          域名嗅探                                     │
│ tcp-concurrent     off          TCP 并发连接                                 │
│ tun.enable         off          TUN 虚拟网卡                                 │
│ http-port          8080         HTTP 监听端口                                │
│ socks-port         closed       SOCKS 监听端口                               │
│ mixed-port         7890         混合监听端口                                 │
│ redir-port         closed       Redir 透明代理端口                           │
│ tproxy-port        closed       TProxy 透明代理端口                          │
╰──────────────────────────────────────────────────────────────────────────────╯
  仅运行时生效，不写入 config.yaml；重载/重启可能恢复为 config.yaml 的值
```

> 缺失或类型异常的字段会容错回退：`mode=rule`、`log-level=info`、开关=`off`、端口=`closed`。

#### config set

按字段修改运行时配置（`PATCH /configs`）。只有命令行**显式指定**的字段会发送到内核，请求体使用官方 kebab-case 字段名；`--tun` 只发送 `{"tun": {"enable": <bool>}}`，不会覆盖其他 TUN 参数。**不会写入 `config.yaml`**。

```
mihomo-cli config set [选项]
```

| 选项 | 说明 | PATCH 字段 |
|---|---|---|
| `--allow-lan <on\|off>` | 局域网访问：允许局域网设备访问代理端口 | `allow-lan` |
| `--ipv6 <on\|off>` | IPv6 解析与连接 | `ipv6` |
| `--sniffing <on\|off>` | 域名嗅探（实际效果取决于配置中的嗅探器） | `sniffing` |
| `--tcp-concurrent <on\|off>` | TCP 并发连接 | `tcp-concurrent` |
| `--tun <on\|off>` | TUN 模式（仅发送 `enable`） | `tun.enable` |
| `--log-level <silent\|error\|warning\|info\|debug>` | 日志级别 | `log-level` |
| `--http-port <0-65535>` | HTTP 监听端口（0 表示关闭该监听） | `port` |
| `--socks-port <0-65535>` | SOCKS 监听端口（0 表示关闭该监听） | `socks-port` |
| `--mixed-port <0-65535>` | Mixed 监听端口（0 表示关闭该监听） | `mixed-port` |
| `--redir-port <0-65535>` | Redir 监听端口（0 表示关闭该监听） | `redir-port` |
| `--tproxy-port <0-65535>` | TProxy 监听端口（0 表示关闭该监听） | `tproxy-port` |

- 所有选项均可选，但**至少提供一个**；未指定的字段不会出现在请求体里，也不会被改动。
- 开关值使用 `on` / `off`（同时兼容 `enable` / `disable`、`true` / `false`，大小写不敏感）；日志级别使用 `silent` / `error` / `warning` / `info` / `debug`（大小写不敏感）。
- 端口范围为 `0`–`65535` 的整数；同一次命令中非零端口不能重复用于多个监听器（如同时给 `--http-port` 与 `--mixed-port` 设同一端口）。
- 没有指定任何字段、取值非法、端口越界或端口冲突时会在发送请求前直接报错退出，不会改动内核。
- 示例：

```bash
mihomo-cli config set --ipv6 off --sniffing on
mihomo-cli config set --log-level debug --tcp-concurrent on
mihomo-cli config set --mixed-port 7890 --http-port 7891
mihomo-cli config set --tun on --allow-lan off
```

**生效确认与失败处理**：写入（`PATCH /configs`）返回成功后会重新 `GET /configs` 并逐项核对目标值。

- 若某些字段读回后与目标不一致——例如端口被占用或 TUN 无法启动时，mihomo 仍可能返回成功（`204`）——命令以非零退出码报错，并列出未生效字段及其期望值/实际值。
- 若写入后的读回请求失败，会明确提示「设置请求已提交，但重新读取配置确认失败」，不会误报为请求未执行；此时请稍后用 `mihomo-cli config show` 核对实际状态。

**运行态限制与风险**：

- **仅运行时生效**：`config set` 不写 `config.yaml`。执行 `config reload`、重启服务或订阅更新脚本触发重载后，相关设置可能恢复为 `config.yaml` 中的值；需要持久化请编辑 `config.yaml` 再 `config reload`。
- **TUN**：开启/切换 TUN 需要当前配置包含可用的 TUN 参数（如 `tun` 段、`stack`、`auto-route` 等）以及相应的系统权限（创建虚拟网卡/修改路由与 DNS 通常需要 root 或 `CAP_NET_ADMIN` 等能力）；内核会重建虚拟网卡、DNS 劫持与路由，现有连接可能中断，权限或配置不足时可能无法启动（随后由读回校验报告未生效）。
- **端口**：修改监听端口会让内核重建相关监听器；端口已被占用或配置冲突时可能失败，**原监听可能中断**（即使内核返回成功，读回校验也会报告未生效）。
- **局域网（allow-lan）**：开启后同一网络中的其他设备可访问代理端口，请同时确认 `bind-address`、访问控制与网络环境可信，避免在公共网络上开启。
- **日志级别**：`debug` 会输出更详细的连接信息，可能包含目标域名/地址等敏感数据，排查完成后建议切回 `info` 或更高等级。
- **读回校验的边界**：校验只覆盖本次显式指定的字段，且只能确认内核当前状态；若在两次请求之间被其他管理端（如 GUI/另一个 CLI）修改，结果以读回值为准。

#### config reload

热重载 `~/.config/mihomo/config.yaml`（`PUT /configs?force=true`），不重启服务。与 `config set` 不同，它重新加载配置文件，**可能覆盖运行时修改**。

```
mihomo-cli config reload
```

---

### service

管理 systemd 用户服务 `mihomo.service`。

#### service restart

重启 mihomo 服务并轮询等待 API 恢复（最长 10 秒）。

```
mihomo-cli service restart
```

#### service status

查看 mihomo 服务状态（透传 `systemctl --user status mihomo` 输出）。

```
mihomo-cli service status
```

---

### sub

订阅管理：命名保存多份订阅、切换当前订阅、拉取更新。

数据布局（`~/.config/mihomo/` 下）：

```text
subscription.url            # 当前生效地址（更新脚本读取，兼容旧行为）
subscriptions/current       # 当前生效的命名订阅名
subscriptions/机场A.url     # 命名订阅地址（0600）
subscriptions/机场B.url
```

`sub use` 把命名订阅的地址同步到 `subscription.url` 并记录 `current`；`sub update` 与每小时的 `mihomo-update.timer` 始终读取 `subscription.url`，因此**切换订阅不需要改更新脚本**。

#### sub list

列出命名订阅，地址默认脱敏；`★` 标记当前生效的订阅。当前生效的是未命名地址（`sub set-url` 设置）时，底栏会给出提示。

```
mihomo-cli sub list
```

#### sub add

保存一份命名订阅（**不自动切换**）。同名订阅已存在时报错，需 `--force` 覆盖；若覆盖的正是当前生效订阅，会同步刷新当前地址。

```
mihomo-cli sub add <名称> <URL>
mihomo-cli sub add 机场A https://example.com/subscribe?token=xxx
```

> 订阅名 1–64 字符，不能含 `/ \ : * ? " < > |` 或控制字符，不能以 `.` 开头（订阅名会作为文件名）。地址仅接受 `http://` / `https://`。

#### sub use

切换当前订阅：把该订阅地址写入 `subscription.url`。加 `--update` 则切换后立即执行订阅更新脚本。

```
mihomo-cli sub use <名称> [--update]
```

```bash
mihomo-cli sub use 机场A --update
```

#### sub remove

删除命名订阅。正在生效的订阅必须先 `sub use` 到其他订阅，避免当前地址指向已删除的条目。

```
mihomo-cli sub remove <名称>
```

#### sub update

拉取订阅并热更新配置。执行本机脚本 `~/.local/bin/mihomo-update`（curl 拉取 → sed 修正 → `mihomo -t` 校验 → 热重载），与每小时执行的 `mihomo-update.timer` 定时任务走同一脚本。

```
mihomo-cli sub update
```

#### sub url

查看当前订阅地址：优先 `~/.config/mihomo/subscription.url`，并标注来源是哪个命名订阅；文件不存在时回退到更新脚本内的默认值。

输出默认脱敏（保留域名与路径前缀、隐藏 token）；需完整回显时用 `--reveal`（勿贴入公开渠道）。

```
mihomo-cli sub url [--reveal]
```

#### sub set-url

设置「未命名」的当前地址（不属于任何命名订阅），写入 `~/.config/mihomo/subscription.url` 并清除命名订阅标记；每小时定时更新同样读取此文件。命名订阅请用 `sub add` + `sub use`。

```
mihomo-cli sub set-url <URL>
```

```bash
mihomo-cli sub set-url https://example.com/subscribe?token=xxx
```

> 仅接受 `http://` / `https://` URL；订阅地址含个人 token，保存确认输出同样脱敏，注意不要泄露。订阅文件权限固定为 0600。

---

### version

查看 mihomo 当前版本并检查 GitHub 最新 release。直连 GitHub 失败时自动回退本机混合代理端口 7890。

```
mihomo-cli version
```

---

### upgrade

在线升级 mihomo 内核（调用 `/upgrade` 自升级端点，下载新内核并原地重启进程），完成后等待 API 恢复并报告前后版本。

```
mihomo-cli upgrade
```

> 已是最新版本时 mihomo 返回错误，CLI 会识别并提示「已是最新版本」；升级期间连接中断属正常现象。

---

### self-upgrade

升级 **mihomo-cli 客户端自身**（区别于 `upgrade` 升级 mihomo 内核）。从 GitHub Releases 下载对应平台资产，校验 SHA256 后原地替换当前可执行文件。

```
mihomo-cli self-upgrade [--check] [--version <vX.Y.Z>] [--force]
```

| 选项 | 必填 | 说明 |
|---|---|---|
| `--check` | 否 | 仅检查是否有新版本，不下载安装 |
| `--version <vX.Y.Z>` | 否 | 指定要安装的版本，默认最新 |
| `--force` | 否 | 已是最新也强制重新下载安装 |

```bash
mihomo-cli self-upgrade              # 升级到最新版
mihomo-cli self-upgrade --check      # 只看是否有新版本
mihomo-cli self-upgrade --version v0.5.0
```

> - 支持平台：Linux x86_64、macOS arm64、Windows x86_64（与发布资产一致）；其他平台会明确报错。
> - 下载后强制校验 `SHA256SUMS`，校验不通过即中止；直连 GitHub 失败时自动回退本机 7890 代理。
> - 无写权限（如安装在 `/usr/local/bin`）时会报错，请用 `sudo` 重试或按[安装](#安装)重新安装。
> - 替换的是当前正在运行的可执行文件本身；升级后重新运行 `mihomo-cli --version` 确认生效。

---

## 运行时环境

本工具强耦合于本机的 mihomo 部署环境（大多数命令离开此环境无法真正执行）：

- mihomo 内核二进制在 `~/.local/bin/mihomo`，由 systemd 用户服务 `mihomo.service` 管理；`~/.config/systemd/user/` 下另有 `mihomo-update.service` / `mihomo-update.timer`，每小时自动更新订阅。
- 配置目录 `~/.config/mihomo/`：`config.yaml`（运行配置）、`mihomo.env`（服务环境变量，含 `MIHOMO_SECRET`）、`subscription.url`（当前订阅地址）、`subscriptions/`（命名订阅与 `current` 标记）、geoip/geosite 数据文件。
- 订阅更新委托给 shell 脚本 `~/.local/bin/mihomo-update`（curl 拉取 → sed 修正 → `mihomo -t` 校验 → 热重载）；`sub update` 与 `proxy update` 都是执行该脚本。
- `version` 命令需要访问 GitHub API，失败时自动回退走 `http://127.0.0.1:7890` 混合代理端口。

## 配置与凭据安全

API 鉴权密钥按以下顺序解析：

1. `-s/--secret` 命令行参数
2. `MIHOMO_SECRET` 环境变量
3. `~/.config/mihomo/mihomo.env` 中的 `MIHOMO_SECRET`（与 systemd 用户服务共享的环境文件）

安全约定：

- `MIHOMO_SECRET` 绝不会出现在日志或表格输出中。
- `sub list` / `sub url` / `sub add` 输出订阅地址时默认脱敏（隐藏 token），需完整查看时用 `sub url --reveal`；`subscription.url`、`subscriptions/*.url` 与 `subscriptions/current` 权限固定为 0600，新建的 `subscriptions/` 目录为 0700。
- `~/.config/mihomo/` 下的文件多为机密或敏感数据（`mihomo.env` 含鉴权密钥、`subscription.url` 含订阅 token），请勿提交到仓库或分享给他人。
- 订阅更新脚本使用 `mihomo -t` 校验通过后才替换 `config.yaml`，CLI 的 `sub` 相关命令不绕过这一安全步骤。

## 退出码

| 退出码 | 含义 |
|---|---|
| 0 | 成功 |
| 1 | 任何错误（连接失败、API 报错、校验不通过等），错误信息打印到 stderr |

## 故障排查

- `无法连接 mihomo API`：服务未运行，用 `mihomo-cli service status` 查看、`mihomo-cli service restart` 或 `systemctl --user start mihomo` 启动。
- `策略组 xxx 不存在`：用 `mihomo-cli group list` 查看实际策略组名（区分大小写，含中文/emoji 的名称需加引号）。
- `等待 10 秒后 API 仍未恢复`：重启后未起来，用 `mihomo-cli logs` 或 `journalctl --user -u mihomo` 查看服务日志。
- `查询最新版本失败`：GitHub 直连与代理均失败，检查本机代理端口 7890 是否可用。
- `设置请求已提交，但以下字段未生效`：检查端口占用、TUN 权限/配置或 `mihomo-cli logs`；用 `mihomo-cli config show` 查看当前实际值。
- `设置请求已提交，但重新读取配置确认失败`：写入已发出但状态确认失败，稍后用 `mihomo-cli config show` 核对实际值。
- secret 未配置时如果 API 返回 401，确认 `~/.config/mihomo/mihomo.env` 中 `MIHOMO_SECRET` 与 `config.yaml` 的 `external-controller` 密钥一致。

## 开发

```bash
cargo build
cargo test                        # 单元测试（纯函数：字节格式化/环境文件解析/URL 拼接/版本比较/配置容错映射/运行时配置校验与读回对比）
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked
```

代码结构：

```text
src/main.rs      入口：解析 CLI、分发子命令
src/cli.rs       clap 派生宏定义的全部子命令/参数
src/api.rs       ApiClient：REST API 薄封装（鉴权/编码/错误中文化）
src/env.rs       secret 解析（命令行/环境变量/mihomo.env 文件回退）
src/github.rs    GitHub Release 查询与版本号比较（version / self-upgrade 复用）
src/models.rs    API 响应的 serde 模型（含 /configs 容错映射）
src/ui.rs        终端渲染工具箱（圆角框 / 表格 dashboard / 可见宽度对齐 / TTY 自适应颜色）
src/cmds/        每个子命令一个模块（status/proxy/group/rule/conn/logs/mode/config（show/set/reload）/service/sub/version/upgrade/self_upgrade）
```

新增子命令的惯例：在 `cli.rs` 的 `Command` 枚举加变体并写中文 doc 注释 → 在 `cmds/` 下建同名模块 → 在 `main.rs` 的 match 中分发。
