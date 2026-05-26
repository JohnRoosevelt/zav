use dioxus::prelude::*;

use crate::api;
use crate::app::{AuthContext, Route};
use crate::types::*;

#[component]
pub fn Redeem() -> Element {
    let auth = try_use_context::<AuthContext>();
    let navigator = use_navigator();

    if let Some(ref ctx) = auth {
        if !ctx.is_logged_in() {
            navigator.push(Route::Login {});
            return rsx! { p { "请先登录..." } };
        }
    }

    let mut code = use_signal(|| String::new());
    let mut status = use_signal(|| String::new());
    let mut loading = use_signal(|| false);

    // Fetch current subscription
    let auth_for_sub = auth.clone();
    let mut sub = use_resource(move || {
        let auth = auth_for_sub.clone();
        async move {
        if let Some(ref ctx) = auth {
            let token = ctx.access_token.read().clone();
            if let Some(t) = token {
                return api::fetch_subscription(&t).await.ok();
            }
        }
        None
    }
    });

    let handle_redeem = move |_| {
        let c = code.read().clone();
        if c.trim().is_empty() {
            status.set("请输入激活码".to_string());
            return;
        }

        loading.set(true);
        status.set(String::new());
        let auth = auth.clone();

        spawn(async move {
            let token = {
                let ctx = auth.as_ref().unwrap();
                ctx.access_token.read().clone()
            };

            match token {
                Some(t) => match api::redeem_code(&t, c.trim()).await {
                    Ok(_) => {
                        status.set("激活成功！套餐已更新。".to_string());
                        code.set(String::new());
                        sub.restart();
                    }
                    Err(e) => {
                        status.set(e);
                    }
                },
                None => {
                    status.set("未登录".to_string());
                }
            }
            loading.set(false);
        });
    };

    // Pre-compute subscription data
    let sub_clone = sub.read().clone().flatten();
    let sub_stats = sub_clone.as_ref().map(StorageStats::from);

    rsx! {
        div { style: "padding:20px;max-width:640px;margin:0 auto;",
            h1 { style: "font-size:24px;margin-bottom:20px;", "兑换激活码" }

            // Current subscription
            if let Some(ref sub_data) = sub_clone {
                if let Some(ref stats) = sub_stats {
                div { style: "background:#fff;border-radius:12px;padding:20px;margin-bottom:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        h3 { style: "font-size:16px;margin-bottom:12px;", "当前套餐" }
                        div { style: "display:grid;grid-template-columns:1fr 1fr;gap:16px;",
                            div {
                                p { style: "font-size:12px;color:#888;", "套餐" }
                                p { style: "font-size:20px;font-weight:700;",
                                    if sub_data.plan == "free" { span { style: "color:#888;", "Free" } }
                                    else if sub_data.plan == "pro" { span { style: "color:#3b82f6;", "Pro" } }
                                    else { span { style: "color:#a855f7;", "Max" } }
                                }
                            }
                            div {
                                p { style: "font-size:12px;color:#888;", "存储" }
                                p { style: "font-size:20px;font-weight:700;color:#333;",
                                    "{stats.used_gb} GB / {stats.limit_gb} GB"
                                }
                            }
                            if let Some(ref expires) = sub_data.expires_at {
                                    div { style: "grid-column:1/-1;",
                                        p { style: "font-size:12px;color:#888;", "到期时间" }
                                        p { style: "font-size:14px;", "{expires}" }
                                    }
                            }
                        }
                    }
                }
            }

            // Redeem form
            div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                h3 { style: "font-size:16px;margin-bottom:16px;", "输入激活码" }
                input {
                    style: "width:100%;padding:10px 12px;border:1px solid #ddd;border-radius:8px;font-size:14px;margin-bottom:12px;",
                    placeholder: "ZAV-PRO-XXXXXXXX",
                    value: "{code}",
                    oninput: move |e| code.set(e.value().to_uppercase()),
                }
                button {
                    style: "width:100%;padding:12px;background:#3b82f6;color:#fff;border:none;border-radius:8px;font-size:15px;font-weight:600;",
                    disabled: *loading.read(),
                    onclick: handle_redeem,
                    if *loading.read() { "处理中..." } else { "兑换" }
                }
                if !status.read().is_empty() {
                        p { style: format!("margin-top:12px;font-size:14px;{}",
                            if status.read().contains("成功") { "color:#22c55e;" } else { "color:#ef4444;" }
                        ),
                            "{status}"
                        }
                }
            }
        }
    }
}
