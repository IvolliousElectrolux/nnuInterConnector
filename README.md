# NNU InterConnector (Rust 版本)

校园网 P2P 直连互联工具的 Rust 重写版本, 使用 Tauri 构建桌面客户端.

## 技术栈

### Server
- **axum**: 高性能 Web 框架
- **tokio**: 异步运行时
- **dashmap**: 并发安全的 HashMap
- **tracing**: 日志系统

### Client
- **tauri v2**: 桌面应用框架
- **tokio-tungstenite**: WebSocket 客户端
- 前端: 原生 HTML/CSS/JavaScript

## 项目结构

```
nnu_connector_rs/
├── Cargo.toml          # Workspace 配置
├── shared/             # 共享消息类型
│   └── src/lib.rs
├── server/             # 服务端
│   ├── src/
│   │   ├── main.rs
│   │   ├── config.rs
│   │   ├── handlers/   # HTTP/WS handlers
│   │   ├── models/     # 数据模型
│   │   └── services/   # 业务逻辑
│   └── config.json
└── client/             # Tauri 客户端
    ├── src/
    │   ├── main.rs
    │   ├── lib.rs
    │   ├── commands.rs
    │   ├── state.rs
    │   ├── websocket.rs
    │   └── services/   # 网络/防火墙/路由
    ├── src-ui/         # 前端
    │   ├── index.html
    │   ├── styles.css
    │   └── main.js
    └── tauri.conf.json
```

## 构建

### 依赖
- Rust 1.70+
- Node.js (仅开发时需要)
- Windows 10/11 (客户端)

### 构建 Server

```bash
cd server
cargo build --release
```

### 构建 Client

```bash
cd client
cargo tauri build
```

## 运行

### Server

```bash
cd server
cargo run --release
```

默认监听 `0.0.0.0:8080`, 可在 `config.json` 中修改.

### Client

```bash
cd client
cargo tauri dev
```

## 通信协议

采用纯 WebSocket + JSON 消息格式:

### 客户端 -> 服务端

```json
{ "type": "Register", "payload": { "uuid": "...", "ip": "..." } }
{ "type": "Heartbeat", "payload": null }
{ "type": "RequestConnection", "payload": { "target_id": 123456 } }
{ "type": "AcceptConnection", "payload": { "requester_id": 123456 } }
{ "type": "RejectConnection", "payload": { "requester_id": 123456 } }
{ "type": "CancelConnection", "payload": { "target_id": 123456 } }
{ "type": "DisconnectPeer", "payload": { "peer_id": 123456 } }
```

### 服务端 -> 客户端

```json
{ "type": "RegistrationSuccess", "payload": { "client_id": 123456 } }
{ "type": "ConnectionRequest", "payload": { "requester_id": 123456, "requester_ip": "..." } }
{ "type": "ConnectionEstablished", "payload": { "peer_id": 123456, "peer_ip": "..." } }
{ "type": "ConnectionRejected", "payload": { "rejecter_id": 123456 } }
{ "type": "ConnectionFailed", "payload": { "error_code": 1 } }
{ "type": "ConnectionTimeout", "payload": { "requester_id": 123456 } }
{ "type": "ConnectionCancelled", "payload": { "other_id": 123456 } }
{ "type": "PeerDisconnected", "payload": { "peer_id": 123456, "peer_ip": "..." } }
```

## 错误码

| 码 | 含义 |
|----|------|
| 1  | 目标不存在 |
| 2  | 目标不在线 |
| 3  | 连接超时 |
| 4  | 重复请求 |
| 5  | 永久拒绝 |
| 6  | 冷却期内 |
| 7  | 无效 ID |

## License

MPL-2.0

