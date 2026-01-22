# aw-peek

从本机 ActivityWatch 读取当前窗口活动（应用名/窗口标题），做简单隐私过滤后，将状态以 JSON 形式定时推送到远端（例如 Nginx 提供的静态文件路径）。仓库内自带一个简单的前端页面（`public/index.html`），用于轮询读取该 JSON 并展示在线/离线状态。

## 功能

- 从 ActivityWatch 读取最近一次窗口事件（`aw-watcher-window` bucket）
- 按规则进行隐私过滤（例如包含敏感关键词时隐藏内容、浏览器统一显示为“Browsing the Web”）
- 定时向远端 URL `PUT` JSON（Basic Auth）
- 提供一个静态网页，用于轮询 `status.json` 并展示状态卡片

## 依赖

- ActivityWatch（本机需要运行 ActivityWatch 服务，默认地址 `http://127.0.0.1:5600`）
- 一个可写入的远端 HTTP 端点（示例为 Nginx 的 Webdav 模块，支持 Basic Auth）

## 数据格式

程序推送的 JSON 结构如下：

```json
{
  "app": "Visual Studio Code",
  "title": "main.rs — aw-peek",
  "timestamp": 1700000000
}
```

- `timestamp` 为 Unix 秒级时间戳（UTC）

## 配置

程序从仓库根目录的 `config.toml` 读取配置。

若运行时找不到 `config.toml`，程序会自动创建一个示例文件，并提示你修改后重新运行。

`config.toml` 字段说明：

- `aw_host`：ActivityWatch 服务地址（默认 `http://127.0.0.1:5600`）
- `remote_file_url`：远端接收 JSON 的 URL（程序使用 `PUT`）
- `auth_user` / `auth_pass`：Basic Auth 用户名/密码
- `push_interval_seconds`：推送间隔（秒）

另外，前端页面在 `public/index.html` 中有：

- `DATA_URL`：前端轮询的 JSON 路径（默认 `/live-status/status.json`）
- `OFFLINE_THRESHOLD_SECONDS`：超过多少秒未更新视为离线

## 运行

### 1) 确保 ActivityWatch 正常运行

- 访问 `http://127.0.0.1:5600` 确认可打开

程序读取的 bucket id 形如：

- `aw-watcher-window_<hostname>`

其中 `<hostname>` 来自本机主机名。

### 2) 编译并运行推送端

在仓库根目录执行：

```bash
cargo run --release
```

程序启动后会打印：

- 监听的 `Bucket ID`
- 推送目标 `remote_file_url`

并进入循环：读取最近事件 -> 隐私过滤 -> 推送 JSON。

## 远端（Nginx）建议部署方式

目标是提供一个可被 `PUT` 更新、并可被前端 `GET` 读取的 `status.json`。

常见做法：

- 将 `status.json` 放在 Nginx 的某个静态目录下（例如 `/live-status/status.json`）
- 给该路径配置 Basic Auth（与 `AUTH_USER` / `AUTH_PASS` 对应）
- 确保该路径对 `PUT` 写入有权限（这取决于你的 Nginx/反向代理/上游服务实现方式；纯静态 Nginx 默认并不直接支持写文件，需要额外模块/上游服务）

本项目代码中 `REMOTE_FILE_URL` 的形式更像是“把 JSON 上传到一个由服务端处理并落盘的 URL”。请根据你自己的服务端实现调整。

## 前端页面（展示端）

`public/index.html` 是纯静态页面：

- 每 3 秒请求一次 `DATA_URL`
- 根据 `timestamp` 与当前时间差判断 ONLINE/OFFLINE
- 根据 `app` 简单映射 emoji 图标

你可以把 `public/index.html` 部署到同域名下，然后把 `DATA_URL` 指向你的 `status.json`。

## 目录结构

```text
.
├─ src/
│  └─ main.rs          # 推送端：从 ActivityWatch 拉取并 PUT 到远端
├─ public/
│  └─ index.html       # 展示端：轮询 status.json 并渲染状态卡片
├─ Cargo.toml
└─ Cargo.lock
```

## 隐私过滤规则（当前实现）

在 `privacy_filter` 中：

- 若标题包含 `password` / `bank` / `alipay` / `admin` / `私密`：
  - `app` -> `Restricted Mode`
  - `title` -> `Content Hidden`
- 若应用名包含 `chrome` / `edge` / `firefox` / `safari`：
  - 标题统一 -> `Browsing the Web`
- 其他应用：不做处理

## 常见问题

### 无法读取 ActivityWatch 事件

- 确认 ActivityWatch 在本机运行，且 `config.toml` 中的 `aw_host` 可访问
- 确认存在 bucket：`aw-watcher-window_<hostname>`

### 推送被拒绝 / 401

- 检查 `config.toml` 中的 `auth_user` / `auth_pass`
- 确认远端端点支持 `PUT` 并允许写入

---
