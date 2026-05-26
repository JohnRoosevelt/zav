use dioxus::prelude::*;

use crate::api;
use crate::app::{AuthContext, Route};
use crate::types::*;

#[component]
pub fn Dashboard() -> Element {
    let auth = try_use_context::<AuthContext>();
    let navigator = use_navigator();

    // Redirect to login if not authenticated
    if let Some(ref ctx) = auth {
        if !ctx.is_logged_in() {
            navigator.push(Route::Login {});
            return rsx! { p { "请先登录..." } };
        }
    }

    // Fetch subscription
    let auth_for_sub = auth.clone();
    let sub = use_resource(move || {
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

    // Fetch files
    let auth_for_files = auth.clone();
    let files = use_resource(move || {
        let auth = auth_for_files.clone();
        async move {
        if let Some(ref ctx) = auth {
            let token = ctx.access_token.read().clone();
            if let Some(t) = token {
                return api::fetch_files(&t).await.ok();
            }
        }
        None
    }
    });

    // Clone resources for use in onclick handlers
    let auth_for_delete = auth.clone();
    let files_handle = files.clone();
    let sub_handle = sub.clone();

    // Pre-compute subscription data for rsx!
    let sub_data = sub.read().clone().flatten();
    let sub_stats = sub_data.as_ref().map(StorageStats::from);

    // Pre-compute file data for rsx! (avoid lifetime issues with temporary guards)
    let file_data = files.read().clone().flatten();

    // Build file list Element outside rsx! (rsx! does not support let bindings)
    let file_list_element: Element = match file_data {
        Some(ref file_list) if file_list.is_empty() => {
            rsx! {
                div { style: "background:#fff;border-radius:12px;padding:40px;text-align:center;color:#999;",
                    p { "暂无文件" }
                    Link { to: Route::Upload {}, style: "color:#3b82f6;font-size:14px;",
                        "上传第一个文件"
                    }
                }
            }
        }
        Some(ref file_list) => {
            // Pre-clone auth per entry so each for-loop iteration has its own
            // owned copy (FnMut onclick closures cannot share a non-Copy capture)
            let entries_with_auth: Vec<_> = file_list.iter().map(|f| {
                let id = f.id.clone();
                let auth = auth_for_delete.clone();
                (id.clone(), f.original_name.clone(), f.size_bytes, f.compressed_bytes, f.created_at.clone(), id, auth)
            }).collect();
            rsx! {
                div { style: "display:flex;flex-direction:column;gap:8px;",
                    for (fid, fname, fsize, fcomp, fdate, fid_onclick, per_iter_auth) in entries_with_auth {
                        div { key: "{fid}",
                            style: "background:#fff;border-radius:8px;padding:16px;display:flex;justify-content:space-between;align-items:center;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                            div {
                                p { style: "font-weight:600;font-size:14px;", "{fname}" }
                                p { style: "font-size:12px;color:#888;margin-top:4px;",
                                    "{format_file_size(fsize)}"
                                    if let Some(compressed) = fcomp {
                                        span { " → {format_file_size(compressed)} (" }
                                        span { style: "color:#22c55e;", "{get_savings_percent(fsize, compressed)}" }
                                        span { " 节省)" }
                                    }
                                    span { " · {fdate}" }
                                }
                            }
                            button {
                                style: "padding:6px 12px;background:#fee2e2;color:#ef4444;border:none;border-radius:6px;font-size:13px;",
                                onclick: move |_| {
                                    // Clone before spawn to avoid consuming captured values
                                    // (FnMut closure cannot be FnOnce)
                                    let fid = fid_onclick.clone();
                                    let auth = per_iter_auth.clone();
                                    let mut files_r = files_handle;
                                    let mut sub_r = sub_handle;
                                    spawn(async move {
                                        if let Some(ref ctx) = auth {
                                            let token = ctx.access_token.read().clone();
                                            if let Some(t) = token {
                                                let _ = api::delete_file(&t, &fid).await;
                                            }
                                        }
                                        files_r.restart();
                                        sub_r.restart();
                                    });
                                },
                                "删除"
                            }
                        }
                    }
                }
            }
        }
        None => {
            rsx! {
                div { style: "background:#fff;border-radius:12px;padding:40px;text-align:center;color:#999;",
                    "加载中..."
                }
            }
        }
    };

    rsx! {
        div { style: "padding:20px;max-width:960px;margin:0 auto;",
            h1 { style: "font-size:24px;margin-bottom:20px;", "控制台" }

            // Storage card
            if let Some(ref sub_data) = sub_data {
                if let Some(ref stats) = sub_stats {
                div { style: "background:#fff;border-radius:12px;padding:20px;margin-bottom:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                        div { style: "display:flex;justify-content:space-between;align-items:center;margin-bottom:12px;",
                            span { style: "font-size:14px;color:#666;", "存储用量" }
                            span { style: "font-size:14px;font-weight:600;",
                                "{stats.used_gb} GB / {stats.limit_gb} GB"
                            }
                        }
                        div { style: "height:8px;background:#eee;border-radius:4px;overflow:hidden;",
                            div { style: format!("height:100%;border-radius:4px;transition:width .3s;{}width:{:.1}%",
                                if stats.percent > 90.0 { "background:#ef4444;" }
                                else { "background:#3b82f6;" },
                                stats.percent
                            ),
                            }
                        }
                        div { style: "display:flex;justify-content:space-between;margin-top:16px;font-size:13px;color:#888;",
                            span { "套餐: ", { get_plan_display_name(&sub_data.plan) } }
                            if let Some(ref expires) = sub_data.expires_at {
                                span { "到期: {expires}" }
                            }
                        }
                    }
                }
            } else {
                div { style: "background:#fff;border-radius:12px;padding:20px;margin-bottom:20px;text-align:center;color:#888;",
                    "加载中..."
                }
            }

            // Actions
            div { style: "display:flex;gap:12px;margin-bottom:20px;",
                Link { to: Route::Upload {}, class: "btn", style: "display:inline-block;padding:10px 20px;background:#3b82f6;color:#fff;border-radius:8px;font-size:14px;font-weight:600;text-decoration:none;",
                    "上传文件"
                }
                Link { to: Route::Redeem {}, class: "btn", style: "display:inline-block;padding:10px 20px;background:#fff;color:#333;border:1px solid #ddd;border-radius:8px;font-size:14px;font-weight:600;text-decoration:none;",
                    "兑换激活码"
                }
            }

            // File list
            h2 { style: "font-size:18px;margin-bottom:12px;", "文件列表" }
            {file_list_element}
        }
    }
}
