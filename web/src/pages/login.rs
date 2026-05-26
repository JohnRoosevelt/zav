use dioxus::prelude::*;

use crate::api;
use crate::app::{AuthContext, Route};

#[component]
pub fn Login() -> Element {
    let auth = try_use_context::<AuthContext>();
    let navigator = use_navigator();

    // If already logged in, redirect to dashboard
    if let Some(ref ctx) = auth {
        if ctx.is_logged_in() {
            navigator.push(Route::Dashboard {});
            return rsx! { p { "已登录，正在跳转..." } };
        }
    }

    let mut is_register = use_signal(|| false);
    let mut email = use_signal(|| String::new());
    let mut password = use_signal(|| String::new());
    let mut error = use_signal(|| String::new());
    let mut loading = use_signal(|| false);

    let handle_submit = move |_| {
        let auth = auth.clone();
        let is_reg = *is_register.read();
        let e = email.read().clone();
        let p = password.read().clone();

        if e.is_empty() || p.is_empty() {
            error.set("请填写邮箱和密码".to_string());
            return;
        }

        if p.len() < 6 {
            error.set("密码至少6位".to_string());
            return;
        }

        loading.set(true);
        error.set(String::new());

        spawn(async move {
            let result = if is_reg {
                api::register(&e, &p).await
            } else {
                api::login(&e, &p).await
            };

            match result {
                Ok(resp) => {
                    if let Some(ref ctx) = auth {
                        ctx.login(&resp.access_token, &resp.refresh_token, &resp.user);
                    }
                    navigator.push(Route::Dashboard {});
                }
                Err(msg) => {
                    error.set(msg);
                    loading.set(false);
                }
            }
        });
    };

    rsx! {
        div { style: "display:flex;flex-direction:column;align-items:center;justify-content:center;min-height:80vh;padding:20px;",
            div { style: "background:#fff;border-radius:12px;padding:32px;width:100%;max-width:400px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                h2 { style: "font-size:22px;margin-bottom:24px;text-align:center;",
                    if *is_register.read() { "注册" } else { "登录" }
                }

                // Email
                div { style: "margin-bottom:16px;",
                    label { style: "display:block;font-size:14px;color:#666;margin-bottom:4px;", "邮箱" }
                    input {
                        style: "width:100%;padding:10px 12px;border:1px solid #ddd;border-radius:8px;font-size:14px;",
                        r#type: "email",
                        placeholder: "your@email.com",
                        value: "{email}",
                        oninput: move |e| email.set(e.value()),
                    }
                }

                // Password
                div { style: "margin-bottom:20px;",
                    label { style: "display:block;font-size:14px;color:#666;margin-bottom:4px;", "密码" }
                    input {
                        style: "width:100%;padding:10px 12px;border:1px solid #ddd;border-radius:8px;font-size:14px;",
                        r#type: "password",
                        placeholder: "至少6位",
                        value: "{password}",
                        oninput: move |e| password.set(e.value()),
                    }
                }

                // Error
                if !error.read().is_empty() {
                    p { style: "color:#ef4444;font-size:13px;margin-bottom:12px;", "{error}" }
                }

                // Submit
                button {
                    style: "width:100%;padding:12px;background:#3b82f6;color:#fff;border:none;border-radius:8px;font-size:15px;font-weight:600;",
                    disabled: *loading.read(),
                    onclick: handle_submit,
                    if *loading.read() { "处理中..." } else if *is_register.read() { "注册" } else { "登录" }
                }

                // Toggle
                div { style: "margin-top:16px;text-align:center;font-size:14px;color:#888;",
                    if *is_register.read() {
                            span { "已有账号？" }
                            button {
                                style: "background:none;border:none;color:#3b82f6;cursor:pointer;margin-left:4px;font-size:14px;",
                                onclick: move |_| is_register.set(false),
                                "去登录"
                            }
                    } else {
                            span { "没有账号？" }
                            button {
                                style: "background:none;border:none;color:#3b82f6;cursor:pointer;margin-left:4px;font-size:14px;",
                                onclick: move |_| is_register.set(true),
                                "去注册"
                            }
                    }
                }
            }
        }
    }
}
