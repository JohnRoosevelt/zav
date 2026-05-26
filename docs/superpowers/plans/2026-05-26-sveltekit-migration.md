# ZAV SvelteKit 迁移计划（Cloudflare 部署）

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task.

**Goal:** 将当前 Rust（Axum + Dioxus）实现的 ZAV 应用完整迁移到 SvelteKit（JavaScript），部署到 Cloudflare Workers，项目名为 `zav-2`。

**Architecture:** SvelteKit 全栈应用 + @sveltejs/adapter-cloudflare。API 路由由 Cloudflare Workers 处理，前端页面由 Workers 渲染（SSR）或静态托管。数据库使用 Cloudflare D1（SQLite 兼容），文件存储使用 Cloudflare R2（通过 binding），认证使用 JWT (jose 库)。

**Tech Stack:** SvelteKit 2 + JavaScript, Cloudflare D1 (SQLite), Cloudflare R2 (binding), jose (JWT), bcryptjs, Zod

**约束：** 浏览器端压缩（WebCodecs AudioEncoder + FFmpeg.wasm）保持前端实现不变，核心业务逻辑与现有 Rust 版本一致。

---

## Cloudflare 适配说明

| 原来方案 | Cloudflare 方案 | 原因 |
|---------|----------------|------|
| better-sqlite3 (同步) | D1 (异步, env.DB) | Workers 无 Node.js API |
| @aws-sdk/client-s3 | R2 binding (env.R2) | 零配置，性能更好 |
| jsonwebtoken | jose | jose 纯 JS 支持 Edge 运行时 |
| @sveltejs/adapter-node | @sveltejs/adapter-cloudflare | 部署到 CF Workers |
| .env 文件 | wrangler.toml + secrets | CF 标准配置方式 |
| npm run dev | wrangler dev | 本地模拟 CF 环境 |

---

## 项目结构

```
zav-2/
├── src/
│   ├── lib/
│   │   ├── server/
│   │   │   ├── db.js                 # D1 查询封装
│   │   │   ├── schema.sql            # DDL 建表语句
│   │   │   ├── auth/
│   │   │   │   ├── jwt.js            # JWT 签发 + 验证 (jose)
│   │   │   │   └── password.js       # bcrypt 哈希
│   │   │   ├── files/
│   │   │   │   └── service.js        # 文件管理 + R2
│   │   │   └── subscription/
│   │   │       └── service.js        # 激活码 + 订阅逻辑
│   │   ├── api/
│   │   │   └── client.js             # 前端 API 调用封装
│   │   └── components/
│   │       ├── Header.svelte
│   │       └── ...                    # 其他共享组件
│   ├── routes/
│   │   ├── +layout.svelte            # 全局布局
│   │   ├── +layout.server.js         # 全局 auth 加载
│   │   ├── +page.svelte              # Home 页
│   │   ├── login/
│   │   │   ├── +page.svelte
│   │   │   └── +page.server.js
│   │   ├── dashboard/
│   │   │   └── +page.svelte
│   │   ├── upload/
│   │   │   └── +page.svelte
│   │   ├── redeem/
│   │   │   └── +page.svelte
│   │   ├── pricing/
│   │   │   └── +page.svelte
│   │   ├── admin/
│   │   │   └── +page.svelte
│   │   └── api/
│   │       ├── auth/
│   │       │   ├── register/+server.js
│   │       │   ├── login/+server.js
│   │       │   ├── refresh/+server.js
│   │       │   └── me/+server.js
│   │       ├── files/
│   │       │   ├── +server.js         # GET 列表
│   │       │   ├── presign/+server.js  # POST 预签名
│   │       │   └── [id]/
│   │       │       ├── +server.js      # DELETE
│   │       │       └── compressed/+server.js  # PATCH
│   │       └── subscription/
│   │           ├── +server.js          # GET 订阅状态
│   │           └── redeem/+server.js   # POST 兑换
├── static/
│   └── favicon.png
├── scripts/
│   └── gen-codes.js                   # CLI 生成激活码（本地运行）
├── svelte.config.js
├── vite.config.js
├── wrangler.toml                      # CF Workers 配置
├── .env.example
└── package.json
```

---

## 数据库 Schema

```sql
-- src/lib/server/schema.sql

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS files (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    filename TEXT NOT NULL,
    original_name TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    compressed_bytes INTEGER,
    r2_key TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'uploaded',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS activation_codes (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    plan TEXT NOT NULL,
    duration_months INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'unused',
    used_by TEXT,
    used_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS subscriptions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL UNIQUE,
    plan TEXT NOT NULL DEFAULT 'free',
    storage_limit INTEGER NOT NULL DEFAULT 2147483648,
    expires_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_files_user_id ON files(user_id);
CREATE INDEX IF NOT EXISTS idx_activation_codes_code ON activation_codes(code);
CREATE INDEX IF NOT EXISTS idx_activation_codes_status ON activation_codes(status);
CREATE INDEX IF NOT EXISTS idx_subscriptions_user_id ON subscriptions(user_id);
```

> **注意：** 与当前 Rust 版本相比移除了 `refresh_tokens` 表。Cloudflare Workers 环境下 refresh token 用 httpOnly cookie + jose 实现更简单，无需查表。

---

## 分步实施

---

### Phase 1: 项目脚手架

#### Task 1.1: 初始化 SvelteKit 项目

```bash
cd /Users/josh.zhu/project/my
npx sv create zav-2 --template minimal --types js
cd zav-2

# 安装依赖
npm install
npm install @sveltejs/adapter-cloudflare jose bcryptjs zod
npm install -D wrangler

# 创建目录结构
mkdir -p src/lib/server/auth
mkdir -p src/lib/server/files
mkdir -p src/lib/server/subscription
mkdir -p src/lib/api
mkdir -p src/lib/components
mkdir -p scripts
mkdir -p static
```

#### Task 1.2: 配置文件

**svelte.config.js:**
```javascript
import adapter from '@sveltejs/adapter-cloudflare';

/** @type {import('@sveltejs/kit').Config} */
const config = {
  kit: { adapter: adapter() }
};
export default config;
```

**wrangler.toml:**
```toml
name = "zav-2"
compatibility_date = "2025-01-01"

[[d1_databases]]
binding = "DB"
database_name = "zav-db"
database_id = "your-database-id"

[[r2_buckets]]
binding = "R2"
bucket_name = "zav-files"

[env.dev]
vars = { JWT_SECRET = "dev-secret-change-me" }
```

#### Task 1.3: Platform 类型声明 + hooks 环境传递

**src/app.d.ts** (可选, JSDoc 中使用)：
```javascript
// SvelteKit Cloudflare adapter 提供 platform 对象
// event.platform.env.DB  → D1 数据库
// event.platform.env.R2  → R2 存储桶
// event.platform.env.JWT_SECRET → JWT 密钥
```

**src/hooks.server.js:**
```javascript
import { jwtVerify, SignJWT } from 'jose';

/** @type {import('@sveltejs/kit').Handle} */
export async function handle({ event, resolve }) {
  // 将 platform.env 存入 locals，方便 server routes 使用
  const env = event.platform?.env;
  event.locals.env = env;
  event.locals.userId = null;

  // JWT 验证
  const authHeader = event.request.headers.get('authorization');
  if (authHeader?.startsWith('Bearer ')) {
    try {
      const secret = new TextEncoder().encode(env.JWT_SECRET);
      const { payload } = await jwtVerify(authHeader.slice(7), secret);
      event.locals.userId = payload.userId;
    } catch {}
  }

  // 受保护路由检查
  const protectedPaths = ['/api/files', '/api/subscription', '/dashboard', '/upload', '/redeem', '/admin'];
  const isProtected = protectedPaths.some(p => event.url.pathname.startsWith(p));
  if (isProtected && !event.locals.userId) {
    return new Response(JSON.stringify({ title: 'Unauthorized', detail: '请先登录', status: 401 }), {
      status: 401,
      headers: { 'content-type': 'application/json' },
    });
  }

  // SSR 页面注入 env 数据
  event.locals.env = env;
  return resolve(event);
}
```

#### Task 1.4: 初始化 D1 数据库

```bash
# 登录 Cloudflare
npx wrangler login

# 创建 D1 数据库
npx wrangler d1 create zav-db
# → 输出 database_id，填入 wrangler.toml

# 执行 schema 迁移
npx wrangler d1 execute zav-db --file=src/lib/server/schema.sql

# 本地开发 D1
npx wrangler d1 execute zav-db --local --file=src/lib/server/schema.sql
```

> **验证:** `npm run dev` → `npx wrangler d1 execute zav-db --local --command="SELECT name FROM sqlite_master WHERE type='table'"` 显示所有表

---

### Phase 2: 认证系统

#### Task 2.1: JWT + 密码工具

**src/lib/server/auth/jwt.js:**
```javascript
import { SignJWT, jwtVerify } from 'jose';

export function getSecret(env) {
  return new TextEncoder().encode(env.JWT_SECRET);
}

export async function signAccessToken(env, userId) {
  return new SignJWT({ userId })
    .setProtectedHeader({ alg: 'HS256' })
    .setExpirationTime('15m')
    .sign(getSecret(env));
}

export async function signRefreshToken() {
  return crypto.randomUUID();
}

export async function verifyAccessToken(env, token) {
  const { payload } = await jwtVerify(token, getSecret(env));
  return payload;
}
```

**src/lib/server/auth/password.js:**
```javascript
import bcrypt from 'bcryptjs';

const SALT_ROUNDS = 10;

export async function hashPassword(password) {
  return bcrypt.hash(password, SALT_ROUNDS);
}

export async function verifyPassword(password, hash) {
  return bcrypt.compare(password, hash);
}
```

#### Task 2.2: Auth API routes

**src/routes/api/auth/register/+server.js:**
```javascript
import { json, error } from '@sveltejs/kit';
import { z } from 'zod';
import { hashPassword } from '$lib/server/auth/password.js';
import { signAccessToken } from '$lib/server/auth/jwt.js';

const schema = z.object({
  email: z.string().email('无效邮箱'),
  password: z.string().min(6, '密码至少6位'),
});

export async function POST({ request, locals }) {
  const body = await request.json();
  const parsed = schema.safeParse(body);
  if (!parsed.success) throw error(422, parsed.errors[0].message);

  const { email, password } = parsed.data;
  const DB = locals.env.DB;

  // 检查重复
  const existing = await DB.prepare('SELECT id FROM users WHERE email = ?').bind(email).first();
  if (existing) throw error(409, '邮箱已注册');

  // Crypto UUID 在 Workers 中不可用（需要 Web Crypto）
  const id = crypto.randomUUID();
  const passwordHash = await hashPassword(password);

  await DB.batch([
    DB.prepare('INSERT INTO users (id, email, password_hash) VALUES (?, ?, ?)').bind(id, email, passwordHash),
    DB.prepare('INSERT INTO subscriptions (id, user_id, plan, storage_limit) VALUES (?, ?, ?, ?)')
      .bind(crypto.randomUUID(), id, 'free', 2 * 1024 * 1024 * 1024),
  ]);

  const accessToken = await signAccessToken(locals.env, id);
  return json({ accessToken, user: { id, email } });
}
```

**src/routes/api/auth/login/+server.js:**
```javascript
import { json, error } from '@sveltejs/kit';
import { z } from 'zod';
import { verifyPassword } from '$lib/server/auth/password.js';
import { signAccessToken } from '$lib/server/auth/jwt.js';

const schema = z.object({ email: z.string().email(), password: z.string().min(1) });

export async function POST({ request, locals }) {
  const body = await request.json();
  const parsed = schema.safeParse(body);
  if (!parsed.success) throw error(422, '参数错误');

  const { email, password } = parsed.data;
  const user = await locals.env.DB.prepare('SELECT id, email, password_hash FROM users WHERE email = ?').bind(email).first();
  if (!user) throw error(401, '邮箱或密码错误');

  const valid = await verifyPassword(password, user.password_hash);
  if (!valid) throw error(401, '邮箱或密码错误');

  const accessToken = await signAccessToken(locals.env, user.id);
  return json({ accessToken, user: { id: user.id, email: user.email } });
}
```

**src/routes/api/auth/me/+server.js:**
```javascript
import { json } from '@sveltejs/kit';

export async function GET({ locals }) {
  if (!locals.userId) return json(null);
  const user = await locals.env.DB.prepare('SELECT id, email FROM users WHERE id = ?').bind(locals.userId).first();
  return json(user || null);
}
```

#### Task 2.3: 布局 auth 加载

**src/routes/+layout.server.js:**
```javascript
export async function load({ locals }) {
  if (!locals.userId) return { user: null };
  const user = await locals.env.DB.prepare('SELECT id, email FROM users WHERE id = ?').bind(locals.userId).first();
  return { user: user || null };
}
```

> **验证（使用 wrangler dev）：**
> ```bash
> npx wrangler dev
> ```
> ```bash
> curl -X POST http://localhost:5173/api/auth/register \
>   -H 'content-type:application/json' \
>   -d '{"email":"test@test.com","password":"123456"}'
> # → 200 { accessToken, user }
> ```

---

### Phase 3: 文件管理（R2）

#### Task 3.1: R2 工具函数

**src/lib/server/files/service.js:**
```javascript
export function isR2Configured(env) {
  return !!env.R2;
}

export function generateR2Key(userId, filename) {
  const ext = filename.split('.').pop() || 'bin';
  return `uploads/${userId}/${crypto.randomUUID()}.${ext}`;
}

export async function getPresignedUploadUrl(env, key, mimeType) {
  // R2 binding 不支持预签名 URL，直接用 PUT 上传到 R2
  // 前端通过 fetch 直接 PUT 到 R2 的 public URL
  // 或者通过 Workers 中转
  return null;
}

// 替代方案：通过 Workers 中转上传
export async function uploadToR2(env, key, data, mimeType) {
  await env.R2.put(key, data, { httpMetadata: { contentType: mimeType } });
}

export async function deleteFromR2(env, key) {
  await env.R2.delete(key);
}
```

> **R2 上传策略：** 不再使用预签名 URL，改为 Workers 中转（request body → R2.put）。这样更简单且不需要暴露 R2 public URL。对于大文件，将来可以改用 CF 的 `direct_upload` 特性。

#### Task 3.2: File API routes

**src/routes/api/files/+server.js** — GET 文件列表：
```javascript
import { json } from '@sveltejs/kit';

export async function GET({ locals }) {
  const files = await locals.env.DB.prepare(
    'SELECT id, filename, original_name, mime_type, size_bytes, compressed_bytes, status, created_at FROM files WHERE user_id = ? ORDER BY created_at DESC'
  ).bind(locals.userId).all();
  return json(files.results);
}
```

**src/routes/api/files/presign/+server.js** — POST 创建上传：
```javascript
import { json, error } from '@sveltejs/kit';
import { z } from 'zod';
import { generateR2Key } from '$lib/server/files/service.js';

const schema = z.object({
  filename: z.string(),
  mime_type: z.string(),
  file_size: z.number().positive(),
});

export async function POST({ request, locals }) {
  const body = await request.json();
  const parsed = schema.safeParse(body);
  if (!parsed.success) throw error(422, '参数错误');

  const { filename, mime_type, file_size } = parsed.data;
  const userId = locals.userId;
  const DB = locals.env.DB;
  const R2 = locals.env.R2;

  // 检查配额（参考现有 Rust 逻辑）
  const sub = await DB.prepare('SELECT plan, storage_limit FROM subscriptions WHERE user_id = ?').bind(userId).first();
  const used = await DB.prepare("SELECT COALESCE(SUM(COALESCE(compressed_bytes, size_bytes)), 0) AS total FROM files WHERE user_id = ? AND status = 'uploaded'").bind(userId).first();
  const limits = { free: { storage: 2e9, fileSize: 200e6 }, pro: { storage: 100e9, fileSize: 5e9 }, max: { storage: 500e9, fileSize: 10e9 } };
  const plan = limits[sub?.plan] || limits.free;

  if ((used?.total || 0) + file_size > plan.storage) throw error(403, '存储空间不足');
  if (file_size > plan.fileSize) throw error(403, '单文件超出大小限制');

  const id = crypto.randomUUID();
  const r2Key = generateR2Key(userId, filename);

  // 写入文件记录
  await DB.prepare(
    'INSERT INTO files (id, user_id, filename, original_name, mime_type, size_bytes, r2_key, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?)'
  ).bind(id, userId, filename, filename, mime_type, file_size, r2Key, 'pending').run();

  // 返回上传地址（直接通过 Workers 的 /api/files/upload 端点）
  return json({ uploadUrl: `/api/files/${id}/upload`, fileKey: r2Key, fileId: id });
}
```

> 实际上传通过 `PUT /api/files/[id]/upload` 端点实现，接收二进制数据后写入 R2。

**src/routes/api/files/[id]/+server.js** — DELETE
**src/routes/api/files/[id]/compressed/+server.js** — PATCH

> **验证:** `GET /api/files` → `[]` → 上传文件 → `GET /api/files` → 显示新文件 → DELETE → `GET /api/files` → `[]`

---

### Phase 4: 订阅 + 激活码

#### Task 4.1: 订阅业务逻辑

**src/lib/server/subscription/service.js:**
```javascript
export async function getSubscription(DB, userId) {
  const sub = await DB.prepare('SELECT * FROM subscriptions WHERE user_id = ?').bind(userId).first();
  if (!sub) return null;

  // 检查过期自动降级
  if (sub.expires_at && new Date(sub.expires_at) < new Date() && sub.plan !== 'free') {
    await DB.prepare('UPDATE subscriptions SET plan = ?, storage_limit = ? WHERE user_id = ?')
      .bind('free', 2 * 1024 * 1024 * 1024, userId).run();
    sub.plan = 'free';
    sub.storage_limit = 2 * 1024 * 1024 * 1024;
  }

  // 计算用量
  const used = await DB.prepare(
    "SELECT COALESCE(SUM(COALESCE(compressed_bytes, size_bytes)), 0) AS total FROM files WHERE user_id = ? AND status = 'uploaded'"
  ).bind(userId).first();

  return { ...sub, storage_used: used?.total || 0 };
}

export async function redeemCode(DB, userId, code) {
  const codeRow = await DB.prepare('SELECT * FROM activation_codes WHERE code = ?').bind(code).first();
  if (!codeRow) throw new Error('无效激活码');
  if (codeRow.status === 'used') throw new Error('激活码已被使用');

  const months = codeRow.duration_months;
  const plan = codeRow.plan;
  const storageLimits = { pro: 100e9, max: 500e9 };
  const storageLimit = storageLimits[plan] || 2e9;

  const existing = await DB.prepare('SELECT * FROM subscriptions WHERE user_id = ?').bind(userId).first();

  // 计算新过期时间
  let newExpiresAt;
  if (existing?.plan === plan && existing?.expires_at) {
    const baseDate = new Date(existing.expires_at);
    baseDate.setMonth(baseDate.getMonth() + months);
    newExpiresAt = baseDate.toISOString();
  } else {
    const baseDate = new Date();
    baseDate.setMonth(baseDate.getMonth() + months);
    newExpiresAt = baseDate.toISOString();
  }

  await DB.batch([
    DB.prepare("UPDATE activation_codes SET status = 'used', used_by = ?, used_at = datetime('now') WHERE id = ?").bind(userId, codeRow.id),
    DB.prepare('UPDATE subscriptions SET plan = ?, storage_limit = ?, expires_at = ? WHERE user_id = ?').bind(plan, storageLimit, newExpiresAt, userId),
  ]);

  return { plan, months };
}
```

#### Task 4.2: 订阅 API routes

**src/routes/api/subscription/+server.js** — GET
**src/routes/api/subscription/redeem/+server.js** — POST

> **验证:** 注册 → GET /api/subscription → free → redeem 码 → pro

---

### Phase 5: 前端页面

所有页面用 Svelte 语法重写。关键交互模式：

#### Task 5.1: 全局布局 Header

**src/lib/components/Header.svelte:**
```svelte
<script>
  import { page } from '$app/stores';
  import { goto } from '$app/navigation';
  export let user = null;

  function logout() {
    localStorage.removeItem('zav_token');
    goto('/login');
  }
</script>

<nav>
  <a href="/">ZAV</a>
  <a href="/pricing">价格</a>
  {#if user}
    <a href="/dashboard">控制台</a>
    <a href="/upload">上传</a>
    <a href="/redeem">兑换</a>
    <a href="/admin">管理</a>
    <span>{user.email}</span>
    <button on:click={logout}>退出</button>
  {:else}
    <a href="/login">登录</a>
  {/if}
</nav>
```

#### Task 5.2-5.8: 各页面

| 页面 | 文件 | 说明 |
|------|------|------|
| 首页 `/` | `src/routes/+page.svelte` | 品牌介绍 + CTA，参考 home.rs |
| 登录 `/login` | `src/routes/login/+page.svelte` | 邮箱密码 + 切换注册 |
| 仪表盘 `/dashboard` | `src/routes/dashboard/+page.svelte` | 用量 + 文件列表 |
| 上传 `/upload` | `src/routes/upload/+page.svelte` | 拖拽 + 压缩 + 上传 |
| 兑换 `/redeem` | `src/routes/redeem/+page.svelte` | 激活码输入 |
| 销售 `/pricing` | `src/routes/pricing/+page.svelte` | Hero + 套餐 + FAQ |
| 管理 `/admin` | `src/routes/admin/+page.svelte` | 数据 + 生成码 |

各页面实现参考现有 Rust 版本 `web/src/pages/` 对应文件，用 Svelte 模板语法重写。销售页参考现有 `pricing.rs` 中的结构。

> **验证:** `npx wrangler dev` → 浏览器访问所有路由

---

### Phase 6: 客户端 API 封装

**src/lib/api/client.js:**
```javascript
const BASE = '';

class ApiError extends Error {
  constructor(status, body) {
    super(body?.detail || `请求失败 (${status})`);
    this.status = status;
    this.body = body;
  }
}

function getToken() {
  if (typeof localStorage === 'undefined') return null;
  return localStorage.getItem('zav_token');
}

async function request(method, path, body) {
  const token = getToken();
  const res = await fetch(`${BASE}${path}`, {
    method,
    headers: {
      'content-type': 'application/json',
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    ...(body ? { body: JSON.stringify(body) } : {}),
  });

  if (!res.ok) {
    const json = await res.json().catch(() => null);
    throw new ApiError(res.status, json);
  }

  if (res.status === 204) return null;
  return res.json();
}

export const api = {
  get: (path) => request('GET', path),
  post: (path, body) => request('POST', path, body),
  patch: (path, body) => request('PATCH', path, body),
  delete: (path) => request('DELETE', path),

  auth: {
    register: (email, password) => api.post('/api/auth/register', { email, password }),
    login: (email, password) => api.post('/api/auth/login', { email, password }),
    me: () => api.get('/api/auth/me'),
  },
  files: {
    list: () => api.get('/api/files'),
    presign: (filename, mimeType, fileSize) => api.post('/api/files/presign', { filename, mime_type: mimeType, file_size: fileSize }),
    updateCompressed: (id, bytes) => api.patch(`/api/files/${id}/compressed`, { compressed_bytes: bytes }),
    delete: (id) => api.delete(`/api/files/${id}`),
    // 实际上传到 Workers 端点
    uploadData: (uploadUrl, data, mimeType) => fetch(uploadUrl, { method: 'PUT', body: data, headers: { 'content-type': mimeType } }),
  },
  subscription: {
    get: () => api.get('/api/subscription'),
    redeem: (code) => api.post('/api/subscription/redeem', { code }),
  },
  admin: {
    stats: () => api.get('/api/admin/stats'),
    codes: (status) => api.get(`/api/admin/codes${status ? `?status=${status}` : ''}`),
    generateCodes: (plan, months, count) => api.post('/api/admin/codes/generate', { plan, months, count }),
  },
};
```

---

### Phase 7: 压缩引擎（浏览器端）

与 Rust 版本逻辑相同，JavaScript 重写。

#### Task 7.1: 音频压缩 `src/lib/compress/audio.js`
- WebCodecs AudioEncoder（Opus/AAC）
- AudioContext.decodeAudioData() 解码
- WebM muxer / AAC muxer

#### Task 7.2: 视频压缩 `src/lib/compress/video.js`
- FFmpeg.wasm（@ffmpeg/ffmpeg + @ffmpeg/core）
- H.264 / AV1 切换
- 分辨率/帧率/CRF 参数

#### Task 7.3: 压缩路由 `src/lib/compress/index.js`
- MIME type 自动路由
- localStorage 偏好存储

---

### Phase 8: 管理脚本

**scripts/gen-codes.js:**
```javascript
// 本地运行，连接 D1 数据库
// 使用方式: node scripts/gen-codes.js pro 12 5

const DB_URL = process.env.DATABASE_URL || 'file:zav.db';

async function main() {
  const plan = process.argv[2] || 'pro';
  const months = parseInt(process.argv[3] || '12');
  const count = parseInt(process.argv[4] || '5');
  const prefix = plan.toUpperCase();

  // 如果是 D1，需要通过 wrangler d1 execute 执行
  // 本地开发时，通过 drizzle 或 better-sqlite3 直接操作 .wrangler 中的本地 D1 SQLite 文件
  console.log(`生成 ${count} 个 ${plan} 激活码 (${months} 个月):`);
  for (let i = 0; i < count; i++) {
    const id = crypto.randomUUID();
    const code = `ZAV-${prefix}-${id.slice(0, 8)}-${id.slice(9, 13)}`;
    console.log(code);
  }
}

main();
```

实际写入数据库推荐通过 Admin 页面操作（Phase 5.8），避免 CLI 直接操作 D1 的复杂性。

---

### Phase 9: 部署

#### Task 9.1: 创建 Cloudflare 资源

```bash
# 登录
npx wrangler login

# 创建 D1 数据库
npx wrangler d1 create zav-db
# → 复制 database_id 到 wrangler.toml

# 创建 R2 存储桶
npx wrangler r2 bucket create zav-files

# 设置 JWT_SECRET
npx wrangler secret put JWT_SECRET
```

#### Task 9.2: 构建 + 部署

```bash
# 构建
npm run build

# 部署到 Cloudflare Workers
npx wrangler deploy

# 初始化 D1 schema（首次部署后执行一次）
npx wrangler d1 execute zav-db --file=src/lib/server/schema.sql

# 部署成功后输出 URL: https://zav-2.<your-subdomain>.workers.dev
```

#### Task 9.3: 自定义域名

在 Cloudflare Dashboard → Workers → zav-2 → Triggers → Custom Domain 中绑定域名。

或使用 `wrangler.toml`:
```toml
[env.production]
routes = [
  { pattern = "zav.example.com", custom_domain = true }
]
```

#### Task 9.4: D1 迁移管理

每次 schema 变更后：
```bash
# 本地测试
npx wrangler d1 execute zav-db --local --file=src/lib/server/schema.sql

# 生产执行
npx wrangler d1 execute zav-db --file=src/lib/server/schema.sql

# 或者使用 D1 迁移系统
npx wrangler d1 migrations create zav-db add_files_index
npx wrangler d1 migrations apply zav-db --local
npx wrangler d1 migrations apply zav-db --remote
```

> **验证:** `https://zav-2.<your-subdomain>.workers.dev` 打开正常，注册/登录/上传流程完整

---

## D1 数据库操作备忘

| 操作 | D1 API |
|------|--------|
| 查询单行 | `DB.prepare(sql).bind(...).first()` |
| 查询多行 | `DB.prepare(sql).bind(...).all()` → `.results` |
| 写入 | `DB.prepare(sql).bind(...).run()` |
| 批量事务 | `DB.batch([stmt1, stmt2])` |
| 生成 ID | `crypto.randomUUID()` (Web Crypto, Workers 原生支持) |

---

## 实施顺序建议

| 顺序 | Phase | 依赖 | 工作量 | 说明 |
|------|-------|------|--------|------|
| 1 | Phase 1: 脚手架 | 无 | 小 | SvelteKit + wrangler + D1 |
| 2 | Phase 2: 认证 | Phase 1 | 中 | jose + bcryptjs + D1 |
| 3 | Phase 4: 订阅+激活码 | Phase 2 | 中 | 核心业务逻辑 |
| 4 | Phase 5: 前端页面 | Phase 2 | 大 | 8 个 Svelte 页面 |
| 5 | Phase 3: 文件管理 | Phase 2 | 中 | R2 binding + D1 |
| 6 | Phase 6: API 客户端 | Phase 2 | 小 | 前端 fetch 封装 |
| 7 | Phase 7: 压缩引擎 | Phase 5 | 中 | 浏览器端 |
| 8 | Phase 9: 部署 | Phase 1-7 | 小 | wrangler deploy |

---

## 关键差异（Rust → SvelteKit/Cloudflare）

| 方面 | Rust (Axum + Dioxus) | SvelteKit (CF Workers) |
|------|---------------------|----------------------|
| 运行时 | 独立服务器 | Cloudflare Workers (Edge) |
| 数据库 | SQLite via sqlx | D1 via binding (env.DB) |
| 文件存储 | R2 via S3 SDK | R2 via binding (env.R2) |
| JWT 库 | jsonwebtoken | jose |
| 前端 | WASM (Dioxus) | SSR + Hydration (Svelte) |
| 后端 | 独立 Axum | SvelteKit server routes |
| 部署 | nginx + systemd | wrangler deploy |
| 本地开发 | cargo run | npx wrangler dev |
| 配置 | .env 文件 | wrangler.toml + secrets |
