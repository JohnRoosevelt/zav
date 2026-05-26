use dioxus::prelude::*;
use wasm_bindgen::JsCast;

use crate::api;
use crate::app::{AuthContext, Route};
use crate::types::*;

#[component]
pub fn Upload() -> Element {
    let auth = try_use_context::<AuthContext>();
    let navigator = use_navigator();

    // Auth check
    if let Some(ref ctx) = auth {
        if !ctx.is_logged_in() {
            navigator.push(Route::Login {});
            return rsx! { p { "请先登录..." } };
        }
    }

    let file_name = use_signal(|| String::new());
    let file_size = use_signal(|| 0i64);
    let file_data = use_signal(|| Vec::<u8>::new());
    let mime_type = use_signal(|| String::new());
    let mut status = use_signal(|| "idle".to_string()); // idle, compressing, uploading, done, error
    let mut status_msg = use_signal(|| String::new());
    let compressed_bytes = use_signal(|| 0i64);

    // Compression settings
    let mut use_opus = use_signal(|| {
        // Load from localStorage
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
            if let Ok(val) = storage.get_item("zav_audio_format") {
                return val.as_deref() != Some("aac");
            }
        }
        true // default Opus
    });

    let mut use_h264 = use_signal(|| {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
            if let Ok(val) = storage.get_item("zav_video_codec") {
                return val.as_deref() != Some("av1");
            }
        }
        true // default H.264
    });

    // Drag & drop handlers
    let on_drop = move |evt: dioxus::events::DragEvent| {
        evt.prevent_default();
        // We can't easily get File objects from DragEvent in Dioxus Wasm
        // For now, use a file input instead
    };

    let on_file_selected = move |evt: dioxus::events::FormEvent| {
        // In Dioxus, we can't directly read file contents from a file input
        // This will need web-sys integration for proper file reading
        // For now, log the event
        log::info!("File selected: {:?}", evt.value());
    };

    // Start upload flow
    let start_upload = move |_| {
        if file_name.read().is_empty() {
            status_msg.set("请选择文件".to_string());
            return;
        }
        status.set("uploading".to_string());
        status_msg.set("正在上传...".to_string());

        let auth = auth.clone();
        let name = file_name.read().clone();
        let mime = mime_type.read().clone();
        let size = *file_size.read();
        let data = file_data.read().clone();

        spawn(async move {
            let token = {
                let ctx = auth.as_ref().unwrap();
                ctx.access_token.read().clone()
            };

            let Some(ref token) = token else {
                status_msg.set("未登录".to_string());
                status.set("error".to_string());
                return;
            };

            // 1. Get presigned URL
            match api::presign_upload(token, &name, &mime, size).await {
                Ok(presign) => {
                    // 2. Upload to R2
                    match api::upload_to_r2(&presign.upload_url, &data, &mime).await {
                        Ok(_) => {
                            // 3. Update compressed size (if compression was applied)
                            let comp = *compressed_bytes.read();
                            if comp > 0 {
                                let file_key = &presign.file_key;
                                // Extract file ID from the key: "user-uuid/uuid/filename" pattern
                                if let Some(fid) = file_key.split('/').nth(1) {
                                    api::update_compressed(token, fid, comp).await.ok();
                                } else {
                                    // Try extracting from the stored filename format
                                    let parts: Vec<&str> = file_key.split('_').collect();
                                    if parts.len() >= 2 {
                                        api::update_compressed(token, parts[1], comp).await.ok();
                                    }
                                }
                            }
                            status_msg.set("上传完成！".to_string());
                            status.set("done".to_string());
                        }
                        Err(e) => {
                            status_msg.set(e);
                            status.set("error".to_string());
                        }
                    }
                }
                Err(e) => {
                    status_msg.set(e);
                    status.set("error".to_string());
                }
            }
        });
    };

    // Determine if file is audio or video for compression settings
    let mime = mime_type.read().clone();
    let is_audio = mime.starts_with("audio/");
    let is_video = mime.starts_with("video/");

    rsx! {
        div { style: "padding:20px;max-width:640px;margin:0 auto;",
            h1 { style: "font-size:24px;margin-bottom:20px;", "上传文件" }

            // Drop zone / file select
            div {
                style: "border:2px dashed #ddd;border-radius:12px;padding:40px;text-align:center;cursor:pointer;background:#fafafa;margin-bottom:20px;",
                ondragenter: move |e| e.prevent_default(),
                ondragover: move |e| e.prevent_default(),
                ondrop: on_drop,
                p { style: "font-size:16px;color:#666;margin-bottom:8px;", "拖拽文件到此处" }
                p { style: "font-size:13px;color:#999;", "或" }
                input {
                    style: "display:none",
                    r#type: "file",
                    id: "file-input",
                    onchange: on_file_selected,
                }
                button {
                    style: "margin-top:12px;padding:10px 20px;background:#3b82f6;color:#fff;border:none;border-radius:8px;font-size:14px;",
                    onclick: move |_| {
                        if let Some(window) = web_sys::window() {
                            if let Some(doc) = window.document() {
                                if let Some(input) = doc.get_element_by_id("file-input") {
                                    input.dyn_ref::<web_sys::HtmlInputElement>().map(|el| el.click());
                                }
                            }
                        }
                    },
                    "选择文件"
                }
            }

            // File info
            if !file_name.read().is_empty() {
                div { style: "background:#fff;border-radius:12px;padding:20px;margin-bottom:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                    p { style: "font-size:14px;", "文件名: {file_name}" }
                    p { style: "font-size:14px;color:#666;", "大小: {format_file_size(*file_size.read())}" }
                    p { style: "font-size:14px;color:#666;", "类型: {mime_type}" }
                }
            }

            // Compression settings (shown after file selection)
            if is_audio {
                div { style: "background:#fff;border-radius:12px;padding:20px;margin-bottom:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                    h3 { style: "font-size:16px;margin-bottom:12px;", "音频压缩设置" }
                        div { style: "display:flex;gap:12px;",
                            button {
                                style: if *use_opus.read() { "padding:8px 16px;background:#3b82f6;color:#fff;border:none;border-radius:6px;font-size:13px;" }
                                       else { "padding:8px 16px;background:#eee;color:#666;border:none;border-radius:6px;font-size:13px;" },
                                onclick: move |_| {
                                    use_opus.set(true);
                                    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
                                        storage.set_item("zav_audio_format", "opus").ok();
                                    }
                                },
                                "Opus (最小体积)"
                            }
                            button {
                                style: if !*use_opus.read() { "padding:8px 16px;background:#3b82f6;color:#fff;border:none;border-radius:6px;font-size:13px;" }
                                       else { "padding:8px 16px;background:#eee;color:#666;border:none;border-radius:6px;font-size:13px;" },
                                onclick: move |_| {
                                    use_opus.set(false);
                                    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
                                        storage.set_item("zav_audio_format", "aac").ok();
                                    }
                                },
                                "AAC (兼容性)"
                            }
                        }
                        p { style: "font-size:12px;color:#999;margin-top:8px;",
                            if *use_opus.read() { "Opus 64kbps，体积最小" } else { "AAC 128kbps，广泛兼容" }
                        }
                }
            }

            if is_video {
                div { style: "background:#fff;border-radius:12px;padding:20px;margin-bottom:20px;box-shadow:0 1px 3px rgba(0,0,0,.08);",
                    h3 { style: "font-size:16px;margin-bottom:12px;", "视频压缩设置" }
                    div { style: "display:flex;gap:12px;",
                        button {
                            style: if *use_h264.read() { "padding:8px 16px;background:#3b82f6;color:#fff;border:none;border-radius:6px;font-size:13px;" }
                                   else { "padding:8px 16px;background:#eee;color:#666;border:none;border-radius:6px;font-size:13px;" },
                            onclick: move |_| {
                                use_h264.set(true);
                                if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
                                    storage.set_item("zav_video_codec", "h264").ok();
                                }
                            },
                            "H.264 (默认)"
                        }
                        button {
                            style: if !*use_h264.read() { "padding:8px 16px;background:#3b82f6;color:#fff;border:none;border-radius:6px;font-size:13px;" }
                                   else { "padding:8px 16px;background:#eee;color:#666;border:none;border-radius:6px;font-size:13px;" },
                            onclick: move |_| {
                                use_h264.set(false);
                                if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
                                    storage.set_item("zav_video_codec", "av1").ok();
                                }
                                // Show AV1 warning using alert
                                web_sys::window()
                                    .map(|w| w.alert_with_message("AV1 可将体积减少约一半，但压缩耗时约为 H.264 的 5 倍。建议耐心等待。").ok());
                            },
                            "AV1 (极致压缩)"
                        }
                    }
                }
            }

            // Status
            if !status_msg.read().is_empty() {
                div { style: "margin-bottom:20px;",
                    p { style: if *status.read() == "error" { "color:#ef4444;font-size:14px;" }
                            else if *status.read() == "done" { "color:#22c55e;font-size:14px;" }
                            else { "color:#3b82f6;font-size:14px;" },
                        "{status_msg}"
                    }
                }
            }

            // Upload button
            if *status.read() != "uploading" && *status.read() != "done" {
                button {
                    style: "width:100%;padding:12px;background:#3b82f6;color:#fff;border:none;border-radius:8px;font-size:15px;font-weight:600;",
                    onclick: start_upload,
                    "开始上传"
                }
            }

            // Done: link to dashboard
            if *status.read() == "done" {
                div { style: "text-align:center;margin-top:16px;",
                    Link { to: Route::Dashboard {}, style: "color:#3b82f6;font-size:14px;",
                        "返回控制台"
                    }
                }
            }
        }
    }
}
