use dioxus::prelude::*;

use crate::api;
use crate::app::{AuthContext, Route};
use crate::types::*;

#[component]
pub fn Admin() -> Element {
    let auth = try_use_context::<AuthContext>();
    let navigator = use_navigator();

    if let Some(ref ctx) = auth {
        if !ctx.is_logged_in() {
            navigator.push(Route::Login {});
            return rsx! { p { "请先登录..." } };
        }
    }

    // Fetch stats
    let auth_for_stats = auth.clone();
    let stats = use_resource(move || {
        let auth = auth_for_stats.clone();
        async move {
            if let Some(ref ctx) = auth {
                let token = ctx.access_token.read().clone();
                if let Some(t) = token {
                    return api::fetch_admin_stats(&t).await.ok();
                }
            }
            None
        }
    });

    // Fetch all activation codes
    let auth_for_codes = auth.clone();
    let codes = use_resource(move || {
        let auth = auth_for_codes.clone();
        async move {
            if let Some(ref ctx) = auth {
                let token = ctx.access_token.read().clone();
                if let Some(t) = token {
                    return api::fetch_admin_codes(&t, None).await.ok();
                }
            }
            None
        }
    });

    // Generate form state
    let mut gen_plan = use_signal(|| "pro".to_string());
    let mut gen_months = use_signal(|| 12i64);
    let mut gen_count = use_signal(|| 5i64);
    let mut gen_status_msg = use_signal(|| String::new());
    let mut gen_loading = use_signal(|| false);
    let mut gen_success_codes = use_signal(|| Vec::<String>::new());

    // Status filter for codes table
    let mut status_filter = use_signal(|| String::new());

    // Generate handler
    let auth_for_gen = auth.clone();
    let mut codes_handle = codes.clone();

    let handle_generate = move |_| {
        let plan = gen_plan.read().clone();
        let months = *gen_months.read();
        let count = *gen_count.read();
        gen_loading.set(true);
        gen_status_msg.set(String::new());
        gen_success_codes.set(Vec::new());
        let auth = auth_for_gen.clone();
        let mut codes_handle = codes_handle;

        spawn(async move {
            let token = {
                let ctx = auth.as_ref().unwrap();
                ctx.access_token.read().clone()
            };
            match token {
                Some(t) => match api::admin_generate_codes(&t, &plan, months, count).await {
                    Ok(resp) => {
                        gen_status_msg.set(format!("成功生成 {} 个激活码", resp.count));
                        gen_success_codes.set(resp.codes);
                        codes_handle.restart();
                    }
                    Err(e) => gen_status_msg.set(e),
                },
                None => gen_status_msg.set("未登录".to_string()),
            }
            gen_loading.set(false);
        });
    };

    // Pre-compute data for rsx!
    let codes_data = codes.read().clone().flatten();
    let filter = status_filter.read().clone();
    let filtered_codes: Option<Vec<ActivationCode>> = codes_data.as_ref().map(|list| {
        if filter.is_empty() {
            list.clone()
        } else {
            list.iter().filter(|c| c.status == filter).cloned().collect()
        }
    });
    let gen_results = gen_success_codes.read().clone();
    let gen_plan_val = gen_plan.read().clone();
    let gen_months_val = *gen_months.read();
    let gen_count_val = *gen_count.read();
    let gen_loading_val = *gen_loading.read();
    let is_loading = gen_loading_val;

    rsx! {
        div { style: "padding:20px;max-width:960px;margin:0 auto;",
            h1 { style: "font-size:24px;margin-bottom:20px;", "管理面板" }

            // --- Overview ---
            if let Some(Some(s)) = stats.read().as_ref() {
                div { style: "display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:16px;margin-bottom:16px;",
                    div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        p { style: "font-size:13px;color:#888;margin-bottom:4px;", "总用户数" }
                        p { style: "font-size:28px;font-weight:700;color:#3b82f6;", "{s.total_users}" }
                    }
                    div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        p { style: "font-size:13px;color:#888;margin-bottom:4px;", "总文件数" }
                        p { style: "font-size:28px;font-weight:700;color:#22c55e;", "{s.total_files}" }
                    }
                    div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        p { style: "font-size:13px;color:#888;margin-bottom:4px;", "总存储" }
                        p { style: "font-size:28px;font-weight:700;color:#f97316;", "{s.total_storage_gb}" }
                    }
                    div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        p { style: "font-size:13px;color:#888;margin-bottom:4px;", "今日上传" }
                        p { style: "font-size:28px;font-weight:700;color:#a855f7;", "{s.uploads_today}" }
                    }
                }
                div { style: "display:grid;grid-template-columns:repeat(3,1fr);gap:16px;margin-bottom:24px;",
                    div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        p { style: "font-size:13px;color:#888;margin-bottom:4px;", "Free 用户" }
                        p { style: "font-size:24px;font-weight:700;", "{s.active_subscriptions.free}" }
                    }
                    div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        p { style: "font-size:13px;color:#888;margin-bottom:4px;", "Pro 用户" }
                        p { style: "font-size:24px;font-weight:700;color:#3b82f6;", "{s.active_subscriptions.pro}" }
                    }
                    div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        p { style: "font-size:13px;color:#888;margin-bottom:4px;", "Max 用户" }
                        p { style: "font-size:24px;font-weight:700;color:#a855f7;", "{s.active_subscriptions.max}" }
                    }
                }
            } else {
                div { style: "background:#fff;border-radius:12px;padding:40px;text-align:center;color:#999;margin-bottom:24px;",
                    "加载中..."
                }
            }

            hr { style: "border:none;border-top:1px solid #eee;margin-bottom:24px;" }

            // --- Activation Codes ---
            h2 { style: "font-size:20px;margin-bottom:16px;", "激活码管理" }

            // Generate form
            div { style: "background:#fff;border-radius:12px;padding:20px;margin-bottom:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                h3 { style: "font-size:16px;margin-bottom:16px;", "生成激活码" }
                div { style: "display:flex;gap:16px;flex-wrap:wrap;align-items:end;",
                    // Plan selector
                    div {
                        p { style: "font-size:12px;color:#888;margin-bottom:6px;", "套餐" }
                        div { style: "display:flex;gap:8px;",
                            button {
                                style: if gen_plan_val == "pro" { active_btn_style() } else { inactive_btn_style() },
                                onclick: move |_| gen_plan.set("pro".to_string()),
                                "Pro"
                            }
                            button {
                                style: if gen_plan_val == "max" { active_btn_style() } else { inactive_btn_style() },
                                onclick: move |_| gen_plan.set("max".to_string()),
                                "Max"
                            }
                        }
                    }
                    // Months selector
                    div {
                        p { style: "font-size:12px;color:#888;margin-bottom:6px;", "有效期" }
                        div { style: "display:flex;gap:8px;",
                            button {
                                style: if gen_months_val == 1 { active_btn_style() } else { inactive_btn_style() },
                                onclick: move |_| gen_months.set(1),
                                "1 个月"
                            }
                            button {
                                style: if gen_months_val == 12 { active_btn_style() } else { inactive_btn_style() },
                                onclick: move |_| gen_months.set(12),
                                "12 个月"
                            }
                        }
                    }
                    // Count
                    div {
                        p { style: "font-size:12px;color:#888;margin-bottom:6px;", "数量" }
                        div { style: "display:flex;gap:8px;align-items:center;",
                            button {
                                style: inactive_btn_style(),
                                onclick: move |_| { let v = *gen_count.read(); if v > 1 { gen_count.set(v - 1); } },
                                "-"
                            }
                            span { style: "font-size:16px;font-weight:600;min-width:20px;text-align:center;", "{gen_count_val}" }
                            button {
                                style: inactive_btn_style(),
                                onclick: move |_| { let v = *gen_count.read(); if v < 100 { gen_count.set(v + 1); } },
                                "+"
                            }
                        }
                    }
                    // Submit
                    button {
                        style: "padding:8px 20px;background:#3b82f6;color:#fff;border:none;border-radius:8px;font-size:14px;font-weight:600;cursor:pointer;",
                        disabled: is_loading,
                        onclick: handle_generate,
                        if is_loading { "生成中..." } else { "生成" }
                    }
                }
                // Status message
                if !gen_status_msg.read().is_empty() {
                    p { style: format!("margin-top:12px;font-size:14px;{}",
                        if gen_status_msg.read().contains("成功") { "color:#22c55e;" } else { "color:#ef4444;" }
                    ),
                        "{gen_status_msg}"
                    }
                }
                // Generated codes list
                if !gen_results.is_empty() {
                    div { style: "margin-top:12px;padding:12px;background:#f0fdf4;border-radius:8px;",
                        p { style: "font-size:13px;color:#333;font-weight:600;margin-bottom:8px;", "生成的激活码:" }
                        for code in &gen_results {
                            p { style: "font-size:14px;font-family:monospace;margin:2px 0;", "{code}" }
                        }
                    }
                }
            }

            // Codes list
            div { style: "background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                div { style: "display:flex;justify-content:space-between;align-items:center;margin-bottom:16px;",
                    h3 { style: "font-size:16px;margin:0;", "激活码列表" }
                    div { style: "display:flex;gap:8px;",
                        button {
                            style: if filter.is_empty() { active_filter_style() } else { inactive_filter_style() },
                            onclick: move |_| status_filter.set(String::new()),
                            "全部"
                        }
                        button {
                            style: if filter == "unused" { active_filter_style() } else { inactive_filter_style() },
                            onclick: move |_| status_filter.set("unused".to_string()),
                            "未使用"
                        }
                        button {
                            style: if filter == "used" { active_filter_style() } else { inactive_filter_style() },
                            onclick: move |_| status_filter.set("used".to_string()),
                            "已使用"
                        }
                    }
                }

                // Table
                if let Some(ref list) = filtered_codes {
                    // Header
                    div { style: "display:grid;grid-template-columns:2fr 1fr 1fr 1fr 1fr 1fr;padding:8px 12px;background:#f9fafb;border-radius:6px;font-size:12px;color:#888;font-weight:600;margin-bottom:8px;",
                        span { "激活码" }
                        span { "套餐" }
                        span { "时长" }
                        span { "状态" }
                        span { "使用人" }
                        span { "创建时间" }
                    }
                    if list.is_empty() {
                        p { style: "text-align:center;padding:20px;color:#999;font-size:14px;", "暂无激活码" }
                    } else {
                        for code_entry in list.iter() {
                            div { key: "{code_entry.id}",
                                style: "display:grid;grid-template-columns:2fr 1fr 1fr 1fr 1fr 1fr;padding:10px 12px;border-bottom:1px solid #f3f4f6;font-size:13px;align-items:center;",
                                span { style: "font-family:monospace;font-size:12px;", "{code_entry.code}" }
                                span { "{get_plan_display_name(&code_entry.plan)}" }
                                span { if code_entry.duration_months == 12 { "1 年" } else { "1 个月" } }
                                span { style: format!("color:{};font-weight:600;", if code_entry.status == "used" { "#ef4444" } else { "#22c55e" }),
                                    {if code_entry.status == "used" { "已使用" } else { "未使用" }}
                                }
                                span { style: "font-size:12px;color:#666;",
                                    if let Some(ref uid) = code_entry.used_by {
                                        "{&uid[..8.min(uid.len())]}"
                                    } else {
                                        "-"
                                    }
                                }
                                span { style: "font-size:12px;color:#666;", "{code_entry.created_at}" }
                            }
                        }
                    }
                } else {
                    p { style: "text-align:center;padding:20px;color:#999;font-size:14px;", "加载中..." }
                }
            }
        }
    }
}

fn active_btn_style() -> &'static str {
    "padding:6px 14px;background:#3b82f6;color:#fff;border:none;border-radius:6px;font-size:13px;cursor:pointer;"
}

fn inactive_btn_style() -> &'static str {
    "padding:6px 14px;background:#f3f4f6;color:#666;border:1px solid #e5e7eb;border-radius:6px;font-size:13px;cursor:pointer;"
}

fn active_filter_style() -> &'static str {
    "padding:5px 12px;background:#3b82f6;color:#fff;border:none;border-radius:6px;font-size:12px;cursor:pointer;"
}

fn inactive_filter_style() -> &'static str {
    "padding:5px 12px;background:#f3f4f6;color:#666;border:1px solid #e5e7eb;border-radius:6px;font-size:12px;cursor:pointer;"
}
