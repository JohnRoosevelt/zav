# ZAV 开发与部署指南

---

## 项目结构

```
zav/
├── server/     # Axum 后端 API (Rust)
├── web/        # Dioxus 前端 (Rust → WASM)
├── cli/        # 管理 CLI 工具
├── docs/       # 文档
└── Cargo.toml  # workspace 根
```

---

## 环境要求

- Rust 1.75+（推荐通过 [rustup](https://rustup.rs) 安装）
- `dx` CLI（Dioxus 开发工具，仅前端开发需要）

```bash
cargo install dioxus-cli
```

---

## 本地开发

### 1. 后端

```bash
cd server

# 首次运行：从 .env.example 创建配置
cp .env.example .env

# 编辑 .env 填入必要配置（具体见下方说明）
# JWT_SECRET 必须修改

# 启动开发服务器（自动编译 + 热重载）
cargo run
```

启动后监听 `http://localhost:3000`。

### 2. 前端

新开一个终端：

```bash
cd web

# 开发模式启动（自带热重载）
dx serve
```

启动后监听 `http://localhost:8080`，自动代理 API 请求到后端。

> **注意：** `dx serve` 需要安装 `dioxus-cli`。如果遇到问题，也可以直接用 `cargo build` 编译为 WASM，但需要手动处理静态文件服务。

### 3. CLI 管理工具

```bash
cd cli

# 生成 5 个 Pro 激活码（有效期 12 个月）
DATABASE_URL=sqlite:../server/zav.db cargo run -- gen-codes --plan pro --months 12 --count 5

# 查看激活码统计
DATABASE_URL=sqlite:../server/zav.db cargo run -- stats
```

> 确保 `DATABASE_URL` 指向后端使用的同一数据库文件。

### 4. 运行测试

```bash
# 后端单元测试 + 集成测试
cd server && cargo test

# 前端编译检查（仅验证编译，不运行 WASM 测试）
cd web && cargo build

# 整个 workspace
cargo test --workspace
```

---

## 环境变量说明

| 变量 | 必填 | 说明 | 默认值 |
|------|------|------|--------|
| `PORT` | 否 | 后端监听端口 | `3000` |
| `DATABASE_URL` | 是 | SQLite 数据库连接 | `sqlite:zav.db?mode=rwc` |
| `JWT_SECRET` | **是** | JWT 签名密钥（必须修改） | — |
| `JWT_EXPIRES_IN` | 否 | 访问令牌有效期 | `15m` |
| `JWT_REFRESH_EXPIRES_IN` | 否 | 刷新令牌有效期 | `30d` |
| `R2_ENDPOINT` | 否 | R2 终端地址（留空跳过 R2） | — |
| `R2_ACCESS_KEY_ID` | 否 | R2 访问密钥 | — |
| `R2_SECRET_ACCESS_KEY` | 否 | R2 密钥 | — |
| `R2_BUCKET` | 否 | R2 存储桶名称 | — |

> 文件上传功能需要配置 R2。不配置 R2 时，后端可以正常启动和运行（认证、激活码、订阅等功能均可使用），但文件上传会失败。

---

## 部署

### 方案 A：单服务器部署（推荐）

将后端和前端静态文件放在同一台服务器，通过同一域名提供服务。

#### 1. 编译后端

```bash
cd server
cargo build --release
# 产物：target/release/zav-server
```

#### 2. 构建前端

```bash
cd web

# 安装 Dioxus CLI（如果未安装）
cargo install dioxus-cli

# 构建发布版 WASM + 静态文件
dx build --release
# 产物：web/dist/（包含 index.html + WASM + JS）
```

> 如果 `dx build` 不可用，备选方案：
> ```bash
> cargo install dioxus-cli
> dx build --release
> ```

#### 3. 部署结构

```
/opt/zav/
├── server/
│   ├── zav-server          # 后端二进制
│   └── .env                # 生产环境变量
├── web/
│   └── dist/               # 前端静态文件
└── data/
    └── zav.db              # SQLite 数据库（自动创建）
```

`.env` 示例（生产）：

```env
PORT=3000
DATABASE_URL=sqlite:/opt/zav/data/zav.db?mode=rwc
JWT_SECRET=<生成一个足够长的随机字符串>
JWT_EXPIRES_IN=15m
JWT_REFRESH_EXPIRES_IN=30d

# R2 配置（生产环境必填）
R2_ENDPOINT=https://<account>.r2.cloudflarestorage.com
R2_ACCESS_KEY_ID=<your-access-key>
R2_SECRET_ACCESS_KEY=<your-secret-key>
R2_BUCKET=zav-files
```

#### 4. 使用 nginx 反向代理（推荐）

```nginx
server {
    listen 80;
    server_name zav.example.com;

    # 前端静态文件
    root /opt/zav/web/dist;
    index index.html;

    # API 请求转发到后端
    location /api/ {
        proxy_pass http://127.0.0.1:3000;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    }

    # 管理后台 API（已经是 /api/ 子路径，已被上面的规则捕获）
    # 无需额外配置

    # SPA 路由回退（让前端处理 /pricing, /dashboard 等路由）
    location / {
        try_files $uri $uri/ /index.html;
    }
}
```

#### 5. 使用 systemd 管理后端进程

```ini
[Unit]
Description=ZAV Server
After=network.target

[Service]
Type=simple
User=zav
WorkingDirectory=/opt/zav/server
ExecStart=/opt/zav/server/zav-server
Restart=always
RestartSec=5
EnvironmentFile=/opt/zav/server/.env

[Install]
WantedBy=multi-user.target
```

```bash
# 启动
sudo systemctl start zav-server
sudo systemctl enable zav-server

# 查看日志
sudo journalctl -u zav-server -f
```

#### 6. 启用 HTTPS（Let's Encrypt）

```bash
sudo apt install certbot python3-certbot-nginx
sudo certbot --nginx -d zav.example.com
```

---

### 方案 B：Cloudflare Pages + Workers（Serverless）

前端部署到 Cloudflare Pages，后端考虑迁移到 Workers/Squares 等无服务器平台。

> **注意：** 当前后端基于 Axum + SQLite（文件系统），**不能直接**部署到 Cloudflare Workers。需要后续将 SQLite 迁移到 D1 或 Turso，并将 Axum 适配到 `workers-rs`。当前推荐使用方案 A（单服务器部署）。

---

### 方案 C：Docker 部署

```dockerfile
# Dockerfile
FROM rust:1.75-slim AS builder

WORKDIR /app
COPY . .

# 编译后端
RUN cargo build --release -p zav-server

# 安装 Dioxus CLI 并构建前端
RUN cargo install dioxus-cli && cd web && dx build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/zav-server /app/zav-server
COPY --from=builder /app/web/dist /app/web/dist

EXPOSE 3000
CMD ["/app/zav-server"]
```

```bash
docker build -t zav .
docker run -d \
  -p 3000:3000 \
  -v /host/path/data:/data \
  -e DATABASE_URL=sqlite:/data/zav.db?mode=rwc \
  -e JWT_SECRET=your-secret \
  zav
```

> 前端通过 nginx（单独容器或宿主机）或 Caddy 提供静态文件服务，配置同方案 A。

---

## 验证清单

部署完成后，检查以下功能是否正常：

1. **首页** `https://zav.example.com/` → 显示首页
2. **销售页** `https://zav.example.com/pricing` → 套餐展示
3. **注册/登录** → 创建账号、登录成功
4. **CLI 生成激活码** → 兑换后套餐升级
5. **文件上传** → 选择文件 → 压缩 → 上传成功（需要 R2 配置）
6. **管理后台** `/admin` → 统计数据、激活码管理

---

## 常见问题

**Q: `dx serve` 报错 "command not found"**
A: 需要安装 Dioxus CLI：`cargo install dioxus-cli`

**Q: 前端请求后端时跨域报错**
A: 开发环境下 `dx serve` 会自动代理。生产环境用 nginx 同域名部署即可避免。

**Q: 文件上传一直失败**
A: 确认 R2 环境变量已正确配置。没有 R2 时上传会报错，其他功能正常。

**Q: 数据库被锁定（"database is locked"）**
A: SQLite 不适合高并发写入。如果预计并发较高，考虑迁移到 PostgreSQL。开发环境正常使用不受影响。
