use crate::app::Route;
use dioxus::prelude::*;
use gloo_net::http::Request;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
struct ResetSystemPayload {
    current_password: String,
    confirm_password: String,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct ResetSystemResult {
    ok: bool,
    message: String,
}

#[derive(Debug, Clone, Deserialize)]
struct LoginResponse {
    token: String,
    user: AdminUserInfo,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct AdminUserInfo {
    username: String,
    full_name: String,
    role: String,
}

#[component]
pub fn AdminDashboard() -> Element {
    let mut auth_token = use_signal(|| None::<String>);
    let mut admin_user = use_signal(|| None::<AdminUserInfo>);

    // Login state (in-memory only)
    let mut login_identifier = use_signal(String::new);
    let mut login_password = use_signal(String::new);
    let mut login_error = use_signal(|| None::<String>);
    let mut logging_in = use_signal(|| false);

    // Scraper state
    let mut scrape_url = use_signal(String::new);
    let mut scrape_status = use_signal(|| None::<String>);
    let mut scraping = use_signal(|| false);

    // Double-Password Reset Modal state
    let mut reset_modal_open = use_signal(|| false);
    let mut reset_pass_one = use_signal(String::new);
    let mut reset_pass_two = use_signal(String::new);
    let mut reset_error = use_signal(|| None::<String>);
    let mut reset_success = use_signal(|| None::<String>);
    let mut resetting = use_signal(|| false);

    rsx! {
        div { class: "min-h-[100dvh] bg-stone-50 text-stone-900 font-sans flex flex-col",
            header { class: "bg-white border-b border-stone-200 px-6 py-4 flex items-center justify-between gap-4 sticky top-0 z-30 shadow-2xs",
                div { class: "flex items-center gap-3",
                    Link {
                        to: Route::Bookshelf {},
                        class: "px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-800",
                        "← Kembali ke Pustaka"
                    }
                    h1 { class: "text-base font-bold text-stone-900", "Dashboard Admin · Pustaka Literasi" }
                }

                if auth_token().is_some() {
                    div { class: "flex items-center gap-2.5",
                        button {
                            r#type: "button",
                            class: "px-3.5 py-2 text-xs font-bold rounded-lg bg-rose-600 hover:bg-rose-700 text-white shadow-xs cursor-pointer transition-colors",
                            onclick: move |_| {
                                reset_pass_one.set(String::new());
                                reset_pass_two.set(String::new());
                                reset_error.set(None);
                                reset_modal_open.set(true);
                            },
                            "Reset Seluruh Data"
                        }
                        button {
                            r#type: "button",
                            class: "px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-300 bg-white hover:bg-stone-100 text-stone-800 cursor-pointer",
                            onclick: move |_| {
                                auth_token.set(None);
                                admin_user.set(None);
                            },
                            "Keluar"
                        }
                    }
                }
            }

            main { class: "flex-1 max-w-5xl w-full mx-auto px-6 py-8 space-y-6",
                if auth_token().is_none() {
                    section { class: "max-w-md mx-auto bg-white border border-stone-200 rounded-2xl p-6 shadow-sm space-y-4",
                        h2 { class: "text-base font-bold text-stone-900", "Masuk Super Admin" }
                        p { class: "text-xs text-stone-600",
                            "Gunakan kredensial Super Admin dari environment variable server untuk membuka manajemen katalog dan reset sistem."
                        }
                        form {
                            class: "space-y-3.5",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                login_error.set(None);
                                let id_val = login_identifier();
                                let pass_val = login_password();
                                logging_in.set(true);
                                spawn(async move {
                                    let res = Request::post("/api/auth/login")
                                        .json(&serde_json::json!({
                                            "identifier": id_val,
                                            "password": pass_val
                                        }))
                                        .unwrap()
                                        .send()
                                        .await;
                                    match res {
                                        Ok(resp) if resp.ok() => {
                                            if let Ok(parsed) = resp.json::<LoginResponse>().await {
                                                auth_token.set(Some(parsed.token));
                                                admin_user.set(Some(parsed.user));
                                                login_password.set(String::new());
                                            }
                                        }
                                        Ok(resp) => {
                                            let msg = resp
                                                .json::<serde_json::Value>()
                                                .await
                                                .ok()
                                                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                                                .unwrap_or_else(|| "Login gagal. Periksa kredensial Anda.".to_string());
                                            login_error.set(Some(msg));
                                        }
                                        Err(_) => {
                                            login_error.set(Some("Tidak dapat terhubung ke server.".to_string()));
                                        }
                                    }
                                    logging_in.set(false);
                                });
                            },
                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Username atau Email" }
                                input {
                                    r#type: "text",
                                    required: true,
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    placeholder: "admin",
                                    value: "{login_identifier}",
                                    oninput: move |e| login_identifier.set(e.value()),
                                }
                            }
                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Password Admin" }
                                input {
                                    r#type: "password",
                                    required: true,
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    placeholder: "••••••••",
                                    value: "{login_password}",
                                    oninput: move |e| login_password.set(e.value()),
                                }
                            }
                            if let Some(err) = login_error() {
                                p { class: "text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5", "{err}" }
                            }
                            button {
                                r#type: "submit",
                                disabled: logging_in(),
                                class: "w-full py-2.5 text-xs font-bold rounded-lg bg-stone-900 hover:bg-stone-800 text-white disabled:opacity-50 cursor-pointer",
                                if logging_in() { "Memverifikasi..." } else { "Masuk Dashboard Admin" }
                            }
                        }
                    }
                } else {
                    if let Some(msg) = reset_success() {
                        div {
                            role: "status",
                            class: "rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-xs font-medium text-emerald-900 flex items-center justify-between",
                            span { "{msg}" }
                            button {
                                r#type: "button",
                                class: "text-emerald-800 font-bold cursor-pointer",
                                onclick: move |_| reset_success.set(None),
                                "✕"
                            }
                        }
                    }

                    // Scraper & Sub-folder Indexing Card
                    section { class: "bg-white border border-stone-200 rounded-2xl p-6 shadow-xs space-y-4",
                        div {
                            h2 { class: "text-sm font-bold text-stone-900", "Ekstraksi & Crawling Sub-folder Katalog PDF" }
                            p { class: "text-xs text-stone-600 mt-0.5",
                                "Scraper memeriksa robots.txt secara otomatis, menerapkan jeda sopan (1000-2500ms), dan menelusuri tautan PDF relatif pada sub-folder."
                            }
                        }
                        form {
                            class: "flex flex-col sm:flex-row gap-2.5",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                let url_val = scrape_url();
                                let Some(token) = auth_token() else { return; };
                                scraping.set(true);
                                scrape_status.set(None);
                                spawn(async move {
                                    let res = Request::post("/api/admin/scrape")
                                        .header("Authorization", &format!("Bearer {}", token))
                                        .json(&serde_json::json!({ "url": url_val }))
                                        .unwrap()
                                        .send()
                                        .await;
                                    match res {
                                        Ok(resp) => {
                                            let data = resp.json::<serde_json::Value>().await.ok();
                                            let msg = data
                                                .as_ref()
                                                .and_then(|v| v.get("message").or_else(|| v.get("error")).and_then(|s| s.as_str()))
                                                .unwrap_or("Proses scraping selesai.")
                                                .to_string();
                                            scrape_status.set(Some(msg));
                                        }
                                        Err(_) => {
                                            scrape_status.set(Some("Gagal menghubungi layanan scraping.".to_string()));
                                        }
                                    }
                                    scraping.set(false);
                                });
                            },
                            input {
                                r#type: "url",
                                required: true,
                                placeholder: "https://repositori-kampus.ac.id/buku/",
                                class: "flex-1 px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                value: "{scrape_url}",
                                oninput: move |e| scrape_url.set(e.value()),
                            }
                            button {
                                r#type: "submit",
                                disabled: scraping(),
                                class: "px-4 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer",
                                if scraping() { "Merayapi..." } else { "Scrape & Indeks" }
                            }
                        }
                        if let Some(status) = scrape_status() {
                            p { class: "text-xs text-stone-700 bg-stone-100 border border-stone-200 rounded-lg p-3", "{status}" }
                        }
                    }

                    // Danger Zone: Reset Seluruh Data
                    section { class: "bg-white border border-rose-200 rounded-2xl p-6 shadow-xs flex flex-col sm:flex-row sm:items-center justify-between gap-4",
                        div {
                            h2 { class: "text-sm font-bold text-rose-950", "Zona Berbahaya · Reset Basis Data" }
                            p { class: "text-xs text-rose-800 mt-0.5",
                                "Mengosongkan seluruh buku digital, buku fisik, peminjaman, reservasi, dan log dengan verifikasi password ganda. Akun Super Admin tetap aman."
                            }
                        }
                        button {
                            r#type: "button",
                            class: "px-4 py-2.5 text-xs font-bold rounded-lg bg-rose-600 hover:bg-rose-700 text-white shadow-xs shrink-0 cursor-pointer",
                            onclick: move |_| {
                                reset_pass_one.set(String::new());
                                reset_pass_two.set(String::new());
                                reset_error.set(None);
                                reset_modal_open.set(true);
                            },
                            "Reset Seluruh Data"
                        }
                    }
                }
            }

            // Modal Verifikasi Password Ganda (Sequential Double Password)
            if reset_modal_open() {
                div {
                    class: "fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/60 backdrop-blur-xs",
                    role: "dialog",
                    "aria-modal": "true",
                    div { class: "bg-white border border-rose-200 rounded-2xl shadow-2xl w-full max-w-md p-6 space-y-4",
                        div { class: "flex items-center justify-between border-b border-rose-100 pb-3",
                            h3 { class: "text-sm font-bold text-rose-950", "Konfirmasi Reset Seluruh Data" }
                            button {
                                r#type: "button",
                                class: "text-xs font-bold text-stone-500 hover:text-stone-900 cursor-pointer",
                                onclick: move |_| reset_modal_open.set(false),
                                "Tutup"
                            }
                        }

                        p { class: "text-xs text-stone-700 leading-relaxed",
                            "Masukkan password Admin dua kali secara berurutan untuk mengosongkan seluruh tabel transaksi dan menyisakan akun Super Admin."
                        }

                        form {
                            class: "space-y-3.5",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                reset_error.set(None);
                                let p1 = reset_pass_one();
                                let p2 = reset_pass_two();
                                if p1.trim().is_empty() || p2.trim().is_empty() {
                                    reset_error.set(Some("Kedua kolom password wajib diisi.".to_string()));
                                    return;
                                }
                                if p1 != p2 {
                                    reset_error.set(Some("Input 1 dan Konfirmasi Password tidak cocok.".to_string()));
                                    return;
                                }
                                let Some(token) = auth_token() else { return; };
                                resetting.set(true);
                                spawn(async move {
                                    let payload = ResetSystemPayload {
                                        current_password: p1,
                                        confirm_password: p2,
                                    };
                                    let res = Request::post("/api/admin/reset-system")
                                        .header("Authorization", &format!("Bearer {}", token))
                                        .json(&payload)
                                        .unwrap()
                                        .send()
                                        .await;
                                    match res {
                                        Ok(resp) if resp.ok() => {
                                            let msg = resp
                                                .json::<ResetSystemResult>()
                                                .await
                                                .map(|r| r.message)
                                                .unwrap_or_else(|_| "Seluruh data berhasil direset.".to_string());
                                            reset_modal_open.set(false);
                                            reset_pass_one.set(String::new());
                                            reset_pass_two.set(String::new());
                                            reset_success.set(Some(msg));
                                        }
                                        Ok(resp) => {
                                            let err_msg = resp
                                                .json::<serde_json::Value>()
                                                .await
                                                .ok()
                                                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                                                .unwrap_or_else(|| "Verifikasi password ditolak server.".to_string());
                                            reset_error.set(Some(err_msg));
                                        }
                                        Err(_) => {
                                            reset_error.set(Some("Gagal terhubung ke server.".to_string()));
                                        }
                                    }
                                    resetting.set(false);
                                });
                            },
                            div {
                                label { class: "block text-xs font-semibold text-stone-800 mb-1", "1. Password Admin Saat Ini" }
                                input {
                                    r#type: "password",
                                    required: true,
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    placeholder: "Masukkan password Admin",
                                    value: "{reset_pass_one}",
                                    oninput: move |e| reset_pass_one.set(e.value()),
                                }
                            }
                            div {
                                label { class: "block text-xs font-semibold text-stone-800 mb-1", "2. Konfirmasi Password yang Sama" }
                                input {
                                    r#type: "password",
                                    required: true,
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    placeholder: "Ketik ulang password Admin",
                                    value: "{reset_pass_two}",
                                    oninput: move |e| reset_pass_two.set(e.value()),
                                }
                            }

                            if let Some(err) = reset_error() {
                                p { role: "alert", class: "text-xs font-medium text-rose-800 bg-rose-50 border border-rose-200 rounded-lg p-2.5",
                                    "{err}"
                                }
                            }

                            div { class: "flex items-center justify-end gap-2 pt-2",
                                button {
                                    r#type: "button",
                                    class: "px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer",
                                    onclick: move |_| reset_modal_open.set(false),
                                    "Batal"
                                }
                                button {
                                    r#type: "submit",
                                    disabled: resetting(),
                                    class: "px-4 py-2 text-xs font-bold rounded-lg bg-rose-600 hover:bg-rose-700 text-white disabled:opacity-50 cursor-pointer",
                                    if resetting() { "Mereset..." } else { "Konfirmasi & Reset" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
