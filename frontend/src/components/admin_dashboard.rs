use crate::app::Route;
use crate::components::logo::PustakaLogo;
use dioxus::prelude::*;
use gloo_net::http::Request;
use serde::{Deserialize, Serialize};
use shared::{
    CreateDigitalBookRequest, CreatePhysicalBookRequest, CreateUserRequest, DigitalBook,
};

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

#[derive(Debug, Clone, Deserialize)]
struct AuthStatusInfo {
    needs_initial_setup: bool,
}

#[component]
pub fn AdminDashboard() -> Element {
    let mut auth_token = use_signal(|| None::<String>);
    let mut admin_user = use_signal(|| None::<AdminUserInfo>);

    let auth_status_res = use_resource(move || async move {
        Request::get("/api/auth/status")
            .send()
            .await
            .ok()?
            .json::<AuthStatusInfo>()
            .await
            .ok()
    });

    // Setup initial Super Admin state
    let mut setup_name = use_signal(|| "Super Admin".to_string());
    let mut setup_username = use_signal(|| "admin".to_string());
    let mut setup_email = use_signal(|| "admin@pustaka.local".to_string());
    let mut setup_password = use_signal(String::new);
    let mut setup_error = use_signal(|| None::<String>);
    let mut setting_up = use_signal(|| false);

    // Login state (in-memory only)
    let mut login_identifier = use_signal(String::new);
    let mut login_password = use_signal(String::new);
    let mut login_error = use_signal(|| None::<String>);
    let mut logging_in = use_signal(|| false);

    // Scraper state
    let mut scrape_url = use_signal(String::new);
    let mut scrape_status = use_signal(|| None::<String>);
    let mut scraping = use_signal(|| false);

    // Catalog refresh & Manual Book state
    let mut admin_refresh = use_signal(|| 0_u32);
    let mut book_title = use_signal(String::new);
    let mut book_author = use_signal(String::new);
    let mut book_genre = use_signal(|| "Teknologi".to_string());
    let mut book_pdf_url = use_signal(String::new);
    let mut book_cover_url = use_signal(String::new);
    let mut book_synopsis = use_signal(String::new);
    let mut book_feedback = use_signal(|| None::<String>);
    let mut saving_book = use_signal(|| false);

    // Physical book & member registration state
    let mut phys_title = use_signal(String::new);
    let mut phys_author = use_signal(String::new);
    let mut phys_isbn = use_signal(String::new);
    let mut phys_shelf = use_signal(|| "RAK-A1".to_string());
    let mut phys_copies = use_signal(|| 3_i32);
    let mut phys_feedback = use_signal(|| None::<String>);

    let mut member_name = use_signal(String::new);
    let mut member_email = use_signal(String::new);
    let mut member_feedback = use_signal(|| None::<String>);

    let catalog_res = use_resource(move || {
        let _ = admin_refresh();
        async move {
            Request::get("/api/books/digital?per_page=50")
                .send()
                .await
                .ok()?
                .json::<Vec<DigitalBook>>()
                .await
                .ok()
        }
    });

    // Double-Password Reset Modal state
    let mut reset_modal_open = use_signal(|| false);
    let mut reset_pass_one = use_signal(String::new);
    let mut reset_pass_two = use_signal(String::new);
    let mut reset_error = use_signal(|| None::<String>);
    let mut reset_success = use_signal(|| None::<String>);
    let mut resetting = use_signal(|| false);

    let needs_setup = auth_status_res
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(|s| s.needs_initial_setup)
        .unwrap_or(false);

    rsx! {
        div { class: "min-h-[100dvh] bg-stone-50 text-stone-900 font-sans flex flex-col",
            header { class: "bg-white border-b border-stone-200 px-6 py-4 flex items-center justify-between gap-4 sticky top-0 z-30 shadow-2xs",
                div { class: "flex items-center gap-3",
                    Link {
                        to: Route::Bookshelf {},
                        class: "px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-800",
                        "← Kembali ke Pustaka"
                    }
                    PustakaLogo { light_mode: true }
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
                    if needs_setup {
                        section { class: "max-w-md mx-auto bg-white border border-stone-200 rounded-2xl p-6 shadow-sm space-y-4",
                            h2 { class: "text-base font-bold text-stone-900", "Buat Akun Super Admin Awal" }
                            p { class: "text-xs text-stone-600",
                                "Database baru masih bersih. Buat akun Super Admin pertama untuk mulai mengelola katalog Pustaka Literasi."
                            }
                            form {
                                class: "space-y-3.5",
                                onsubmit: move |evt| {
                                    evt.prevent_default();
                                    setup_error.set(None);
                                    let full_name = setup_name();
                                    let username = setup_username();
                                    let email = setup_email();
                                    let password = setup_password();
                                    setting_up.set(true);
                                    spawn(async move {
                                        let res = Request::post("/api/auth/setup")
                                            .json(&serde_json::json!({
                                                "full_name": full_name,
                                                "username": username,
                                                "email": email,
                                                "password": password
                                            }))
                                            .unwrap()
                                            .send()
                                            .await;
                                        match res {
                                            Ok(resp) if resp.ok() => {
                                                if let Ok(parsed) = resp.json::<LoginResponse>().await {
                                                    auth_token.set(Some(parsed.token));
                                                    admin_user.set(Some(parsed.user));
                                                    setup_password.set(String::new());
                                                }
                                            }
                                            Ok(resp) => {
                                                let msg = resp
                                                    .json::<serde_json::Value>()
                                                    .await
                                                    .ok()
                                                    .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                                                    .unwrap_or_else(|| "Gagal membuat akun Super Admin.".to_string());
                                                setup_error.set(Some(msg));
                                            }
                                            Err(_) => {
                                                setup_error.set(Some("Tidak dapat terhubung ke server.".to_string()));
                                            }
                                        }
                                        setting_up.set(false);
                                    });
                                },
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Nama Lengkap" }
                                    input {
                                        r#type: "text",
                                        required: true,
                                        class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                        value: "{setup_name}",
                                        oninput: move |e| setup_name.set(e.value()),
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Username" }
                                    input {
                                        r#type: "text",
                                        required: true,
                                        class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                        value: "{setup_username}",
                                        oninput: move |e| setup_username.set(e.value()),
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Email" }
                                    input {
                                        r#type: "email",
                                        required: true,
                                        class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                        value: "{setup_email}",
                                        oninput: move |e| setup_email.set(e.value()),
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Password (min. 8 karakter)" }
                                    input {
                                        r#type: "password",
                                        required: true,
                                        class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                        placeholder: "Minimal 8 karakter",
                                        value: "{setup_password}",
                                        oninput: move |e| setup_password.set(e.value()),
                                    }
                                }
                                if let Some(err) = setup_error() {
                                    p { class: "text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5", "{err}" }
                                }
                                button {
                                    r#type: "submit",
                                    disabled: setting_up(),
                                    class: "w-full py-2.5 text-xs font-bold rounded-lg bg-teal-700 hover:bg-teal-800 text-white disabled:opacity-50 cursor-pointer",
                                    if setting_up() { "Menyimpan..." } else { "Aktifkan Super Admin" }
                                }
                            }
                        }
                    } else {
                        section { class: "max-w-md mx-auto bg-white border border-stone-200 rounded-2xl p-6 shadow-sm space-y-4",
                            h2 { class: "text-base font-bold text-stone-900", "Masuk Super Admin" }
                            p { class: "text-xs text-stone-600",
                                "Gunakan kredensial Super Admin untuk membuka manajemen katalog dan reset sistem."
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

                    // Tambah Buku Digital Manual
                    section { class: "bg-white border border-stone-200 rounded-2xl p-6 shadow-xs space-y-4",
                        div {
                            h2 { class: "text-sm font-bold text-stone-900", "Tambah Koleksi Buku Digital Manual" }
                            p { class: "text-xs text-stone-600 mt-0.5",
                                "Tambahkan e-book langsung ke rak digital (tautan PDF opsional; ringkasan bacaan & TTS/STT tetap aktif)."
                            }
                        }
                        form {
                            class: "grid grid-cols-1 sm:grid-cols-2 gap-3",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                let Some(token) = auth_token() else { return; };
                                book_feedback.set(None);
                                saving_book.set(true);
                                let payload = CreateDigitalBookRequest {
                                    title: book_title(),
                                    author: book_author(),
                                    genre: book_genre(),
                                    isbn: None,
                                    synopsis: Some(book_synopsis()),
                                    cover_url: Some(book_cover_url()),
                                    pdf_url: Some(book_pdf_url()),
                                    total_pages: Some(12),
                                    published_year: Some(2025),
                                };
                                spawn(async move {
                                    let res = Request::post("/api/admin/books")
                                        .header("Authorization", &format!("Bearer {}", token))
                                        .json(&payload)
                                        .unwrap()
                                        .send()
                                        .await;
                                    match res {
                                        Ok(r) if r.ok() => {
                                            book_title.set(String::new());
                                            book_author.set(String::new());
                                            book_pdf_url.set(String::new());
                                            book_cover_url.set(String::new());
                                            book_synopsis.set(String::new());
                                            book_feedback.set(Some("Buku digital berhasil ditambahkan.".to_string()));
                                            admin_refresh.set(admin_refresh() + 1);
                                        }
                                        Ok(_) => book_feedback.set(Some("Gagal menambahkan buku digital.".to_string())),
                                        Err(_) => book_feedback.set(Some("Gagal menghubungi server.".to_string())),
                                    }
                                    saving_book.set(false);
                                });
                            },
                            input {
                                r#type: "text",
                                required: true,
                                placeholder: "Judul buku",
                                class: "px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                value: "{book_title}",
                                oninput: move |e| book_title.set(e.value()),
                            }
                            input {
                                r#type: "text",
                                required: true,
                                placeholder: "Penulis",
                                class: "px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                value: "{book_author}",
                                oninput: move |e| book_author.set(e.value()),
                            }
                            select {
                                class: "px-3 py-2 text-xs border border-stone-300 rounded-lg bg-white",
                                value: "{book_genre}",
                                onchange: move |e| book_genre.set(e.value()),
                                option { value: "Teknologi", "Teknologi" }
                                option { value: "Sejarah", "Sejarah" }
                                option { value: "Sains", "Sains" }
                                option { value: "Arsitektur", "Arsitektur" }
                                option { value: "Sastra", "Sastra" }
                                option { value: "Referensi", "Referensi" }
                            }
                            input {
                                r#type: "url",
                                placeholder: "URL PDF (opsional, https://...)",
                                class: "px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                value: "{book_pdf_url}",
                                oninput: move |e| book_pdf_url.set(e.value()),
                            }
                            input {
                                r#type: "url",
                                placeholder: "URL Sampul Gambar (opsional)",
                                class: "sm:col-span-2 px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                value: "{book_cover_url}",
                                oninput: move |e| book_cover_url.set(e.value()),
                            }
                            textarea {
                                rows: "2",
                                placeholder: "Sinopsis / isi ringkas buku...",
                                class: "sm:col-span-2 px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                value: "{book_synopsis}",
                                oninput: move |e| book_synopsis.set(e.value()),
                            }
                            div { class: "sm:col-span-2 flex items-center justify-between gap-3",
                                if let Some(msg) = book_feedback() {
                                    span { class: "text-xs text-teal-800 font-medium", "{msg}" }
                                } else {
                                    span {}
                                }
                                button {
                                    r#type: "submit",
                                    disabled: saving_book(),
                                    class: "px-4 py-2 text-xs font-bold rounded-lg bg-stone-900 hover:bg-stone-800 text-white disabled:opacity-50 cursor-pointer",
                                    if saving_book() { "Menyimpan..." } else { "Simpan E-Book" }
                                }
                            }
                        }

                        // Daftar Buku Digital di Katalog
                        if let Some(Some(books)) = &*catalog_res.read() {
                            if !books.is_empty() {
                                div { class: "pt-3 border-t border-stone-200 space-y-2",
                                    h3 { class: "text-xs font-bold text-stone-700 uppercase tracking-wider", "Katalog Digital ({books.len()})" }
                                    ul { class: "divide-y divide-stone-100 text-xs",
                                        for book in books {
                                            {
                                                let bid = book.id;
                                                rsx! {
                                                    li { key: "{bid}", class: "py-2 flex items-center justify-between gap-3",
                                                        div { class: "min-w-0",
                                                            p { class: "font-semibold text-stone-900 truncate", "{book.title}" }
                                                            p { class: "text-stone-500 truncate", "{book.author} · {book.genre}" }
                                                        }
                                                        button {
                                                            r#type: "button",
                                                            class: "px-2.5 py-1 text-[11px] font-semibold rounded-md border border-rose-200 text-rose-700 hover:bg-rose-50 cursor-pointer shrink-0",
                                                            onclick: move |_| {
                                                                let Some(token) = auth_token() else { return; };
                                                                spawn(async move {
                                                                    let _ = Request::delete(&format!("/api/admin/books/{}", bid))
                                                                        .header("Authorization", &format!("Bearer {}", token))
                                                                        .send()
                                                                        .await;
                                                                    admin_refresh.set(admin_refresh() + 1);
                                                                });
                                                            },
                                                            "Hapus"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Buku Fisik & Registrasi Anggota
                    div { class: "grid grid-cols-1 md:grid-cols-2 gap-6",
                        section { class: "bg-white border border-stone-200 rounded-2xl p-6 shadow-xs space-y-3",
                            h2 { class: "text-sm font-bold text-stone-900", "Tambah Buku Fisik (Sirkulasi)" }
                            form {
                                class: "space-y-2.5",
                                onsubmit: move |evt| {
                                    evt.prevent_default();
                                    phys_feedback.set(None);
                                    let payload = CreatePhysicalBookRequest {
                                        title: phys_title(),
                                        author: phys_author(),
                                        genre: "Referensi".to_string(),
                                        isbn: phys_isbn(),
                                        shelf_code: phys_shelf(),
                                        total_copies: phys_copies(),
                                    };
                                    spawn(async move {
                                        match Request::post("/api/books/physical").json(&payload).unwrap().send().await {
                                            Ok(r) if r.ok() => {
                                                phys_title.set(String::new());
                                                phys_author.set(String::new());
                                                phys_isbn.set(String::new());
                                                phys_feedback.set(Some("Buku fisik ditambahkan.".to_string()));
                                            }
                                            _ => phys_feedback.set(Some("Gagal menambahkan buku fisik (cek ISBN unik).".to_string())),
                                        }
                                    });
                                },
                                input {
                                    r#type: "text", required: true, placeholder: "Judul buku fisik",
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    value: "{phys_title}", oninput: move |e| phys_title.set(e.value()),
                                }
                                input {
                                    r#type: "text", required: true, placeholder: "Penulis",
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    value: "{phys_author}", oninput: move |e| phys_author.set(e.value()),
                                }
                                div { class: "grid grid-cols-3 gap-2",
                                    input {
                                        r#type: "text", required: true, placeholder: "ISBN",
                                        class: "px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                        value: "{phys_isbn}", oninput: move |e| phys_isbn.set(e.value()),
                                    }
                                    input {
                                        r#type: "text", required: true, placeholder: "Kode Rak",
                                        class: "px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                        value: "{phys_shelf}", oninput: move |e| phys_shelf.set(e.value()),
                                    }
                                    input {
                                        r#type: "number", required: true, min: "1",
                                        class: "px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                        value: "{phys_copies}",
                                        oninput: move |e| if let Ok(v) = e.value().parse::<i32>() { phys_copies.set(v); },
                                    }
                                }
                                if let Some(msg) = phys_feedback() {
                                    p { class: "text-xs text-teal-800", "{msg}" }
                                }
                                button {
                                    r#type: "submit",
                                    class: "w-full py-2 text-xs font-bold rounded-lg bg-teal-700 hover:bg-teal-800 text-white cursor-pointer",
                                    "Simpan Buku Fisik"
                                }
                            }
                        }

                        section { class: "bg-white border border-stone-200 rounded-2xl p-6 shadow-xs space-y-3",
                            h2 { class: "text-sm font-bold text-stone-900", "Daftarkan Anggota Perpustakaan" }
                            form {
                                class: "space-y-2.5",
                                onsubmit: move |evt| {
                                    evt.prevent_default();
                                    member_feedback.set(None);
                                    let payload = CreateUserRequest {
                                        full_name: member_name(),
                                        email: member_email(),
                                        role: Some("member".to_string()),
                                    };
                                    spawn(async move {
                                        match Request::post("/api/users").json(&payload).unwrap().send().await {
                                            Ok(r) if r.ok() => {
                                                member_name.set(String::new());
                                                member_email.set(String::new());
                                                member_feedback.set(Some("Anggota berhasil didaftarkan.".to_string()));
                                            }
                                            _ => member_feedback.set(Some("Email sudah terdaftar atau tidak valid.".to_string())),
                                        }
                                    });
                                },
                                input {
                                    r#type: "text", required: true, placeholder: "Nama lengkap anggota",
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    value: "{member_name}", oninput: move |e| member_name.set(e.value()),
                                }
                                input {
                                    r#type: "email", required: true, placeholder: "Email anggota",
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                    value: "{member_email}", oninput: move |e| member_email.set(e.value()),
                                }
                                if let Some(msg) = member_feedback() {
                                    p { class: "text-xs text-teal-800", "{msg}" }
                                }
                                button {
                                    r#type: "submit",
                                    class: "w-full py-2 text-xs font-bold rounded-lg bg-stone-900 hover:bg-stone-800 text-white cursor-pointer",
                                    "Tambah Anggota"
                                }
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
                                            let status_code = resp.status();
                                            let data = resp.json::<serde_json::Value>().await.ok();
                                            let initial_msg = data
                                                .as_ref()
                                                .and_then(|v| v.get("message").or_else(|| v.get("error")).and_then(|s| s.as_str()))
                                                .unwrap_or("Proses scraping berjalan.")
                                                .to_string();
                                            scrape_status.set(Some(initial_msg));

                                            let status_url = data
                                                .as_ref()
                                                .and_then(|v| v.get("status_url").and_then(|s| s.as_str()))
                                                .map(String::from);

                                            if status_code == 202 {
                                                if let Some(poll_url) = status_url {
                                                    for _ in 0..90 {
                                                        gloo_timers::future::TimeoutFuture::new(1500).await;
                                                        let Ok(poll_resp) = Request::get(&poll_url)
                                                            .header("Authorization", &format!("Bearer {}", token))
                                                            .send()
                                                            .await
                                                        else {
                                                            continue;
                                                        };
                                                        if poll_resp.status() == 404 {
                                                            break;
                                                        }
                                                        if !poll_resp.ok() {
                                                            continue;
                                                        }
                                                        let Some(job) = poll_resp.json::<serde_json::Value>().await.ok() else {
                                                            continue;
                                                        };
                                                        let job_status = job
                                                            .get("status")
                                                            .and_then(|s| s.as_str())
                                                            .unwrap_or("running");
                                                        if let Some(msg) = job.get("message").and_then(|s| s.as_str()) {
                                                            scrape_status.set(Some(msg.to_string()));
                                                        }
                                                        if job_status == "completed" || job_status == "failed" {
                                                            break;
                                                        }
                                                    }
                                                }
                                            }
                                            admin_refresh.set(admin_refresh() + 1);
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
