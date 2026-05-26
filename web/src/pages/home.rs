use dioxus::prelude::*;

use crate::app::{AuthContext, Route};

#[component]
pub fn Home() -> Element {
    let auth = try_use_context::<AuthContext>();
    let is_logged_in = auth.as_ref().map(|a| a.is_logged_in()).unwrap_or(false);

    rsx! {
        div {
            style: "display:flex;flex-direction:column;align-items:center;justify-content:center;min-height:80vh;gap:24px;padding:20px;",
            h1 { style: "font-size:36px;color:#111;", "ZAV 音视频压缩存储" }
            p { style: "font-size:16px;color:#666;max-width:500px;text-align:center;",
                "面向自媒体创作者的音视频压缩与云存储服务。浏览器端压缩，直传云端，安全高效。"
            }
            div { style: "display:flex;gap:12px;margin-top:12px;flex-wrap:wrap;justify-content:center;",
                if is_logged_in {
                    Link { to: Route::Dashboard {}, class: "btn", style: btn_style(), "进入控制台" }
                    Link { to: Route::Upload {}, class: "btn", style: btn_style(), "上传文件" }
                } else {
                    Link { to: Route::Login {}, class: "btn", style: btn_style(), "登录 / 注册" }
                }
                Link { to: Route::Pricing {}, style: "display:inline-block;padding:12px 24px;background:transparent;color:#3b82f6;border:2px solid #3b82f6;border-radius:8px;font-size:15px;font-weight:600;text-decoration:none;", "查看价格" }
            }
        }
    }
}

fn btn_style() -> &'static str {
    "display:inline-block;padding:12px 24px;background:#3b82f6;color:#fff;border-radius:8px;font-size:15px;font-weight:600;text-decoration:none;"
}
