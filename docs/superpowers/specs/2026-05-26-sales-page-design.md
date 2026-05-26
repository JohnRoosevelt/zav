# Sales/Pricing Page Design

> **Goal:** A sales page that communicates ZAV's value proposition, drives free-to-paid conversion, and educates users on why this tool exists and why they should pay.

**Architecture:** Single Dioxus page component (`Pricing`), added as a new route. Covers all user types (content creators: short-video, podcast, long-form). No backend changes needed.

**Tech Stack:** Dioxus 0.7 + existing frontend patterns (no new dependencies)

---

## Design

### Block 1: Hero + Trust Metrics
- Headline: "压缩 80%，存储无忧"
- Sub-headline: "面向自媒体创作者的音视频压缩与云存储服务。浏览器端压缩，直传云端，安全高效。"
- Trust metric cards (3 numbers): compression ratio / privacy / processing volume
- CTA buttons: "免费开始使用" (→ login/register), "查看套餐" (→ pricing cards below)

### Block 2: Pain Point Comparison ("Why ZAV")
Two-column comparison: "没有 ZAV" vs "使用 ZAV"

| Without ZAV | With ZAV |
|-------------|----------|
| 原视频 500MB，上传到百度网盘要等半天 | 浏览器压缩至 50MB，秒级上传 |
| 存了几个项目，2GB 免费空间就满了 | 打开浏览器在线压缩，本地原片可删 |
| 剪辑软件导出多大，存到云端就多大 | 智能压缩，画质够用体积缩 90% |
| 云盘一年几百块，月月扣费 | 激活码一次性买断，永不过期 |

### Block 3: Pricing Tiers
Three plan cards side-by-side:

| Feature | Free | Pro | Max |
|---------|------|-----|-----|
| 存储空间 | 2 GB | 100 GB | 500 GB |
| 单文件上限 | 200 MB | 5 GB | 10 GB |
| 浏览器压缩 | ✅ | ✅ | ✅ |
| 有效期 | 永久 | 1月 / 1年可选 | 1月 / 1年可选 |
| 价格 | ¥0 | 联系管理员 | 联系管理员 |

- Free card: CTA = "免费开始" → 未登录跳转 /login，已登录跳转 /dashboard
- Pro/Max cards: CTA = "购买激活码" → 显示管理员联系方式（微信号 / 手机号），用户线下联系购买
- 已登录用户的 Free 卡片 CTA 改为 "当前套餐" → 跳转 /dashboard

#### 管理员联系方式展示
- Pro/Max 卡片点击 "购买激活码" → 在当前卡片下方展开一个联系卡片（不是弹窗，直接展开）
- 展示：微信号 + 手机号，带对应的图标
- 配置：在 `pricing.rs` 中以常量定义 `ADMIN_WECHAT` 和 `ADMIN_PHONE`，方便后续修改
- 设计：浅色背景卡片，清晰易读，可一键复制微信号

### Block 4: FAQ
- **压缩后会损失画质吗？** → 默认 CRF 26，肉眼几乎看不出差异，但体积大幅减少
- **文件上传到哪里？** → 压缩后的文件直传到 Cloudflare R2，国内访问速度快
- **激活码怎么用？** → 购买后收到一串激活码，在"兑换"页面输入即可
- **过期后会怎样？** → 存储超过免费额度后会限制上传，数据不会丢

---

## Implementation Plan

### Files to create/modify:
- **Create:** `web/src/pages/pricing.rs` — new sales page component
- **Modify:** `web/src/pages/mod.rs` — add `Pricing` module export
- **Modify:** `web/src/app.rs` — add `Pricing` route
- **Modify:** `web/src/components/header.rs` — add "价格" nav link
- **Modify:** `web/src/pages/home.rs` — add link to pricing page

### Page structure (Dioxus component):
- `Pricing` page component with sections: Hero → Pain points → Pricing cards → FAQ
- Responsive layout using CSS grid/flexbox
- Same design patterns as existing pages (inline styles, native elements)

### No backend changes needed:
- Pricing is purely informational / frontend
- Activation code redemption flow already exists in `/redeem`
