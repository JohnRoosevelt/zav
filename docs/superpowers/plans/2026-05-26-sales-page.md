# Sales/Pricing Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a sales/pricing page that communicates ZAV's value proposition and drives conversion.

**Architecture:** New Dioxus page component (`pricing.rs`) with 4 content blocks: Hero → Pain Comparison → Pricing Tiers → FAQ. No backend changes needed. Pro/Max cards show admin contact info (WeChat/phone) on click.

**Tech Stack:** Dioxus 0.7, existing CSS-in-Rust pattern

---

### Task 1: Create the pricing page component

**Files:**
- Create: `web/src/pages/pricing.rs`

- [ ] **Create pricing.rs with full sales page content**

The page has 4 sections:

1. **Hero**: Headline "压缩 80%，存储无忧", sub-headline, 3 trust metric cards, two CTA buttons ("免费开始使用" scrolls to pricing, "查看套餐" scrolls down)

2. **Pain Point Comparison**: Two-column "没有 ZAV" vs "使用 ZAV" grid with 4 rows contrasting the pain vs solution

3. **Pricing Tiers**: Three cards (Free/Pro/Max) in a responsive grid. Free CTA = "免费开始" navigating to /login or /dashboard based on auth state. Pro/Max CTA = "购买激活码" which expands contact info inline. Admin contact defined as constants (`ADMIN_WECHAT`, `ADMIN_PHONE`).

4. **FAQ**: Accordion-style Q&A (4 items) about compression quality, upload destination, activation code usage, and expiry.

```rust
use dioxus::prelude::*;

use crate::app::{AuthContext, Route};

const ADMIN_WECHAT: &str = "zav_admin";
const ADMIN_PHONE: &str = "138-0000-0000";

#[component]
pub fn Pricing() -> Element {
    let auth = try_use_context::<AuthContext>();
    let is_logged_in = auth.as_ref().map(|a| a.is_logged_in()).unwrap_or(false);
    let navigator = use_navigator();

    // Track which plan's contact info is expanded (None = collapsed)
    let mut expanded_plan = use_signal(|| None::<&'static str>);

    let hero_style = "text-align:center;padding:60px 20px 40px;background:linear-gradient(135deg,#eff6ff,#f0fdf4);";
    let section_style = "max-width:960px;margin:0 auto;padding:40px 20px;";
    let card_style = "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);";
    let link_style = "display:inline-block;padding:12px 24px;background:#3b82f6;color:#fff;border-radius:8px;font-size:15px;font-weight:600;text-decoration:none;";
    let outline_btn = "display:inline-block;padding:12px 24px;background:transparent;color:#3b82f6;border:2px solid #3b82f6;border-radius:8px;font-size:15px;font-weight:600;text-decoration:none;";

    // Pre-compute CTA for Free card based on auth
    let free_cta_label = if is_logged_in { "当前套餐" } else { "免费开始" };
    let free_cta_onclick = if is_logged_in {
        move |_| navigator.push(Route::Dashboard {})
    } else {
        move |_| navigator.push(Route::Login {})
    };

    rsx! {
        // Block 1: Hero
        div { style: hero_style,
            h1 { style: "font-size:36px;color:#111;margin-bottom:12px;", "压缩 80%，存储无忧" }
            p { style: "font-size:16px;color:#555;max-width:600px;margin:0 auto 32px;",
                "面向自媒体创作者的音视频压缩与云存储服务。浏览器端压缩，直传云端，安全高效。"
            }
            // Trust metrics
            div { style: "display:flex;justify-content:center;gap:24px;flex-wrap:wrap;margin-bottom:32px;",
                div { style: card_style,
                    p { style: "font-size:28px;font-weight:700;color:#3b82f6;margin:0;", "90%" }
                    p { style: "font-size:13px;color:#888;margin:4px 0 0;", "平均压缩率" }
                }
                div { style: card_style,
                    p { style: "font-size:28px;font-weight:700;color:#22c55e;margin:0;", "0 字节" }
                    p { style: "font-size:13px;color:#888;margin:4px 0 0;", "上传前数据上云" }
                }
                div { style: card_style,
                    p { style: "font-size:28px;font-weight:700;color:#f97316;margin:0;", "浏览器" }
                    p { style: "font-size:13px;color:#888;margin:4px 0 0;", "打开即用免安装" }
                }
            }
            // CTA buttons
            div { style: "display:flex;gap:12px;justify-content:center;flex-wrap:wrap;",
                a { href: "#pricing", style: link_style, "查看套餐" }
                a { href: "#pain", style: outline_btn, "了解更多" }
            }
        }

        // Block 2: Pain Point Comparison
        div { id: "pain", style: section_style,
            h2 { style: "font-size:24px;text-align:center;margin-bottom:24px;", "为什么选择 ZAV？" }
            div { style: "display:grid;grid-template-columns:1fr 1fr;gap:16px;",
                div { style: "background:#fef2f2;border-radius:12px;padding:20px;",
                    p { style: "font-size:14px;font-weight:700;color:#ef4444;margin-bottom:12px;", "❌ 没有 ZAV" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "原视频 500MB，上传到百度网盘要等半天" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "存了几个项目，2GB 免费空间就满了" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "剪辑软件导出多大，存到云端就多大" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "云盘一年几百块，月月扣费" }
                }
                div { style: "background:#f0fdf4;border-radius:12px;padding:20px;",
                    p { style: "font-size:14px;font-weight:700;color:#22c55e;margin-bottom:12px;", "✅ 使用 ZAV" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "浏览器压缩至 50MB，秒级上传" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "打开浏览器在线压缩，本地原片可删" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "智能压缩，画质够用体积缩 90%" }
                    p { style: "font-size:13px;color:#666;margin:8px 0;", "激活码一次性买断，永不过期" }
                }
            }
        }

        // Block 3: Pricing Tiers
        div { id: "pricing", style: section_style,
            h2 { style: "font-size:24px;text-align:center;margin-bottom:24px;", "选择套餐" }
            div { style: "display:grid;grid-template-columns:repeat(3,1fr);gap:20px;",
                // Free card
                div { style: "{card_style};border:2px solid #e5e7eb;",
                    h3 { style: "font-size:18px;margin-bottom:8px;", "Free" }
                    p { style: "font-size:32px;font-weight:700;color:#111;margin:0 0 16px;", "¥0" }
                    ul { style: "list-style:none;padding:0;font-size:13px;color:#555;margin-bottom:20px;",
                        li { "✅ 2 GB 存储空间" }
                        li { "✅ 单文件上限 200 MB" }
                        li { "✅ 浏览器端压缩" }
                    }
                    button {
                        style: if is_logged_in { "{link_style};width:100%;text-align:center;background:#9ca3af;" } else { "{link_style};width:100%;text-align:center;" },
                        onclick: free_cta_onclick,
                        "{free_cta_label}"
                    }
                }
                // Pro card
                div { style: "{card_style};border:2px solid #3b82f6;position:relative;",
                    span { style: "position:absolute;top:-10px;right:12px;background:#3b82f6;color:#fff;font-size:11px;padding:2px 8px;border-radius:4px;", "推荐" }
                    h3 { style: "font-size:18px;margin-bottom:8px;color:#3b82f6;", "Pro" }
                    p { style: "font-size:32px;font-weight:700;color:#111;margin:0 0 4px;", "¥?" }
                    p { style: "font-size:13px;color:#888;margin:0 0 16px;", "联系管理员购买激活码" }
                    ul { style: "list-style:none;padding:0;font-size:13px;color:#555;margin-bottom:20px;",
                        li { "✅ 100 GB 存储空间" }
                        li { "✅ 单文件上限 5 GB" }
                        li { "✅ 浏览器端压缩" }
                        li { "✅ 1月 / 1年可选" }
                    }
                    button {
                        style: "{link_style};width:100%;text-align:center;",
                        onclick: move |_| {
                            if expanded_plan() == Some("pro") {
                                expanded_plan.set(None);
                            } else {
                                expanded_plan.set(Some("pro"));
                            }
                        },
                        "购买激活码"
                    }
                    // Expanded contact info
                    if expanded_plan() == Some("pro") {
                        div { style: "margin-top:12px;padding:12px;background:#f0f9ff;border-radius:8px;font-size:13px;",
                            p { style: "margin:4px 0;color:#333;", "📱 微信号：{ADMIN_WECHAT}" }
                            p { style: "margin:4px 0;color:#333;", "📞 手机号：{ADMIN_PHONE}" }
                            p { style: "margin:8px 0 0;font-size:12px;color:#888;", "添加微信时请备注 "ZAV 购买"" }
                        }
                    }
                }
                // Max card
                div { style: "{card_style};border:2px solid #e5e7eb;",
                    h3 { style: "font-size:18px;margin-bottom:8px;color:#a855f7;", "Max" }
                    p { style: "font-size:32px;font-weight:700;color:#111;margin:0 0 4px;", "¥?" }
                    p { style: "font-size:13px;color:#888;margin:0 0 16px;", "联系管理员购买激活码" }
                    ul { style: "list-style:none;padding:0;font-size:13px;color:#555;margin-bottom:20px;",
                        li { "✅ 500 GB 存储空间" }
                        li { "✅ 单文件上限 10 GB" }
                        li { "✅ 浏览器端压缩" }
                        li { "✅ 1月 / 1年可选" }
                    }
                    button {
                        style: "{link_style};width:100%;text-align:center;",
                        onclick: move |_| {
                            if expanded_plan() == Some("max") {
                                expanded_plan.set(None);
                            } else {
                                expanded_plan.set(Some("max"));
                            }
                        },
                        "购买激活码"
                    }
                    // Expanded contact info
                    if expanded_plan() == Some("max") {
                        div { style: "margin-top:12px;padding:12px;background:#f0f9ff;border-radius:8px;font-size:13px;",
                            p { style: "margin:4px 0;color:#333;", "📱 微信号：{ADMIN_WECHAT}" }
                            p { style: "margin:4px 0;color:#333;", "📞 手机号：{ADMIN_PHONE}" }
                            p { style: "margin:8px 0 0;font-size:12px;color:#888;", "添加微信时请备注 "ZAV 购买"" }
                        }
                    }
                }
            }
        }

        // Block 4: FAQ
        div { style: section_style,
            h2 { style: "font-size:24px;text-align:center;margin-bottom:24px;", "常见问题" }
            div { style: "max-width:700px;margin:0 auto;",
                // FAQ items
                faq_item("压缩后会损失画质吗？", "默认 CRF 26，肉眼几乎看不出差异，但体积大幅减少。你可以根据需要在设置中调整压缩参数。")
                faq_item("文件上传到哪里？", "压缩后的文件直传到 Cloudflare R2，国内访问速度快，且无出口流量费用。")
                faq_item("激活码怎么用？", "购买后收到一串激活码，在应用内「兑换」页面输入即可激活对应套餐。有效期从激活当日开始计算。")
                faq_item("过期后会怎样？", "存储超过免费额度后会限制上传，已有数据不会丢失。续费后可继续使用。")
            }
        }

        // Footer
        div { style: "text-align:center;padding:24px;color:#888;font-size:13px;border-top:1px solid #eee;",
            "ZAV 音视频压缩存储 · 面向自媒体创作者"
        }
    }
}

#[component]
fn faq_item(question: String, answer: String) -> Element {
    let mut open = use_signal(|| false);

    rsx! {
        div { style: "border-bottom:1px solid #eee;padding:16px 0;",
            button {
                style: "width:100%;text-align:left;background:none;border:none;font-size:15px;font-weight:600;color:#333;cursor:pointer;display:flex;justify-content:space-between;align-items:center;padding:4px 0;",
                onclick: move |_| {
                    let current = open();
                    open.set(!current);
                },
                span { "{question}" }
                span { style: "font-size:12px;color:#999;transition:transform .2s;transform:rotate({if open() { \"180deg\" } else { \"0deg\" }});", "▼" }
            }
            if open() {
                p { style: "font-size:14px;color:#666;margin:12px 0 0;padding-right:20px;line-height:1.6;", "{answer}" }
            }
        }
    }
}
```

### Task 2: Register pricing page in mod.rs

**Files:**
- Modify: `web/src/pages/mod.rs`

- [ ] **Add pricing module export**

Add after the existing module declarations:

```rust
mod pricing;
mod home;
```

And after the existing re-exports:

```rust
pub use pricing::Pricing;
```

### Task 3: Add pricing route to app.rs

**Files:**
- Modify: `web/src/app.rs`

- [ ] **Add Pricing variant to Route enum**

Add after the Home variant:

```rust
#[route("/pricing")]
Pricing {},
```

### Task 4: Add "价格" nav link to header

**Files:**
- Modify: `web/src/components/header.rs`

- [ ] **Add pricing nav link**

Add before the Dashboard link in the nav section:

```rust
Link { to: Route::Pricing {}, style: "font-size:14px;color:#555;text-decoration:none;",
    "价格"
}
```

### Task 5: Add pricing link to home page

**Files:**
- Modify: `web/src/pages/home.rs`

- [ ] **Add pricing call-to-action on home page**

Replace the current simple home page with one that includes a link to the pricing page:

Add a pricing CTA link below the existing buttons:

```rust
Link { to: Route::Pricing {}, style: "display:inline-block;padding:12px 24px;background:transparent;color:#3b82f6;border:2px solid #3b82f6;border-radius:8px;font-size:15px;font-weight:600;text-decoration:none;", "查看价格" }
```

### Task 6: Verify compilation

- [ ] **Build the frontend**

Run: `cd web && cargo build`
Expected: Compiles without errors
