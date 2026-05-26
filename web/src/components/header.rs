use dioxus::prelude::*;

use crate::app::{AuthContext, Route};

#[component]
pub fn Header() -> Element {
    let auth = try_use_context::<AuthContext>();
    let is_logged_in = auth.as_ref().map(|a| a.is_logged_in()).unwrap_or(false);
    let email = auth
        .as_ref()
        .and_then(|a| a.user.read().clone())
        .map(|u| u.email);

    rsx! {
        nav { style: "display:flex;align-items:center;justify-content:space-between;padding:12px 20px;background:#fff;border-bottom:1px solid #eee;",
            div { style: "display:flex;align-items:center;gap:24px;",
                Link { to: Route::Home {}, style: "font-size:18px;font-weight:700;color:#111;text-decoration:none;",
                    "ZAV"
                }
                Link { to: Route::Pricing {}, style: "font-size:14px;color:#555;text-decoration:none;",
                    "价格"
                }
                Link { to: Route::Dashboard {}, style: "font-size:14px;color:#555;text-decoration:none;",
                    "控制台"
                }
                Link { to: Route::Upload {}, style: "font-size:14px;color:#555;text-decoration:none;",
                    "上传"
                }
                Link { to: Route::Redeem {}, style: "font-size:14px;color:#555;text-decoration:none;",
                    "兑换"
                }
            }
            div { style: "display:flex;align-items:center;gap:12px;",
                if is_logged_in {
                    rsx! {
                        Link { to: Route::Admin {}, style: "font-size:13px;color:#888;text-decoration:none;",
                            "管理"
                        }
                        span { style: "font-size:13px;color:#888;",
                            if let Some(ref email) = email {
                                rsx! { "{email}" }
                            }
                        }
                        button {
                            style: "font-size:13px;color:#ef4444;background:none;border:none;cursor:pointer;",
                            onclick: move |_| {
                                if let Some(ref ctx) = auth {
                                    ctx.logout();
                                }
                                use_navigator().push(Route::Login {});
                            },
                            "退出"
                        }
                    }
                } else {
                    rsx! {
                        Link { to: Route::Login {}, style: "font-size:14px;color:#3b82f6;text-decoration:none;font-weight:600;",
                            "登录"
                        }
                    }
                }
            }
        }
    }
}
