use crate::app::Route;
use crate::components::logo::PustakaLogo;
use dioxus::prelude::*;
use gloo_net::http::Request;
use serde::{Deserialize, Serialize};
use shared::{
    CreateDigitalBookRequest, CreateLoanRequest, CreatePhysicalBookRequest,
    CreateReservationRequest, CreateUserRequest, DigitalBook, LibraryUser, LmsSyncUsersRequest,
    LmsSyncUsersResponse, LmsUserPayload, LoanRecord, PhysicalBook, ReservationRecord,
};
use std::collections::HashMap;
use uuid::Uuid;
use wasm_bindgen::JsValue;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AdminTab {
    Overview,
    Digital,
    Circulation,
    Inventory,
    Members,
    Lms,
}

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

fn is_safe_display_href(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with('/')
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn current_origin() -> String {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &JsValue::from_str("location")).ok())
        .and_then(|loc| js_sys::Reflect::get(&loc, &JsValue::from_str("origin")).ok())
        .and_then(|orig| orig.as_string())
        .unwrap_or_else(|| "https://pustaka.lokal".to_string())
}

async fn check_pdf_url_health(url: &str) -> bool {
    let Some(safe_url) = is_safe_display_href(url) else {
        return false;
    };
    match Request::get(&safe_url).send().await {
        Ok(resp) => resp.ok(),
        Err(_) => false,
    }
}

#[component]
pub fn AdminDashboard() -> Element {
    let mut auth_token = use_signal(|| None::<String>);
    let mut admin_user = use_signal(|| None::<AdminUserInfo>);
    let mut active_tab = use_signal(|| AdminTab::Overview);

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

    // Global refresh trigger
    let mut admin_refresh = use_signal(|| 0_u32);

    // Data resources
    let catalog_res = use_resource(move || {
        let _ = admin_refresh();
        async move {
            let mut all_books: Vec<DigitalBook> = Vec::new();
            for page in 1..=20 {
                let url = format!("/api/books/digital?page={}&per_page=50", page);
                let resp = Request::get(&url).send().await.ok()?;
                if !resp.ok() {
                    if page == 1 {
                        return None;
                    }
                    break;
                }
                let batch = resp.json::<Vec<DigitalBook>>().await.ok()?;
                let count = batch.len();
                all_books.extend(batch);
                if count < 50 {
                    break;
                }
            }
            Some(all_books)
        }
    });

    let physical_res = use_resource(move || {
        let _ = admin_refresh();
        async move {
            Request::get("/api/books/physical")
                .send()
                .await
                .ok()?
                .json::<Vec<PhysicalBook>>()
                .await
                .ok()
        }
    });

    let loans_res = use_resource(move || {
        let _ = admin_refresh();
        async move {
            Request::get("/api/loans")
                .send()
                .await
                .ok()?
                .json::<Vec<LoanRecord>>()
                .await
                .ok()
        }
    });

    let reservations_res = use_resource(move || {
        let _ = admin_refresh();
        async move {
            Request::get("/api/reservations")
                .send()
                .await
                .ok()?
                .json::<Vec<ReservationRecord>>()
                .await
                .ok()
        }
    });

    let users_res = use_resource(move || {
        let _ = admin_refresh();
        let token_opt = auth_token();
        async move {
            let token = token_opt?;
            Request::get("/api/users")
                .header("Authorization", &format!("Bearer {}", token))
                .send()
                .await
                .ok()?
                .json::<Vec<LibraryUser>>()
                .await
                .ok()
        }
    });

    // Tab 2: Digital E-Book filters, scraper, health check, modal
    let mut digital_search = use_signal(String::new);
    let mut digital_genre = use_signal(|| "Semua".to_string());
    let mut digital_status_filter = use_signal(|| "all".to_string());
    let mut pdf_health_map = use_signal(HashMap::<Uuid, bool>::new);
    let mut health_checking_all = use_signal(|| false);
    let mut checking_single_id = use_signal(|| None::<Uuid>);
    let mut health_feedback = use_signal(|| None::<String>);

    let mut scrape_url = use_signal(|| {
        "https://buku.kemendikdasmen.go.id/katalog/".to_string()
    });
    let mut scrape_status = use_signal(|| None::<String>);
    let mut scrape_ok = use_signal(|| true);
    let mut scraping = use_signal(|| false);

    let mut digital_modal_open = use_signal(|| false);
    let mut book_title = use_signal(String::new);
    let mut book_author = use_signal(String::new);
    let mut book_genre = use_signal(|| "Teknologi".to_string());
    let mut book_isbn = use_signal(String::new);
    let mut book_year = use_signal(|| 2025_i32);
    let mut book_pages = use_signal(|| 12_i32);
    let mut book_pdf_url = use_signal(String::new);
    let mut book_cover_url = use_signal(String::new);
    let mut book_synopsis = use_signal(String::new);
    let mut book_error = use_signal(|| None::<String>);
    let mut saving_book = use_signal(|| false);
    let mut catalog_notice = use_signal(|| None::<String>);

    // Tab 3: Circulation & Reservations
    let mut loan_user_id = use_signal(String::new);
    let mut loan_book_id = use_signal(String::new);
    let mut loan_duration_days = use_signal(|| 7_i64);
    let mut loan_feedback = use_signal(|| None::<(bool, String)>);
    let mut loan_submitting = use_signal(|| false);
    let mut loan_search = use_signal(String::new);
    let mut loan_status_filter = use_signal(|| "all".to_string());

    let mut res_user_id = use_signal(String::new);
    let mut res_book_id = use_signal(String::new);
    let mut res_feedback = use_signal(|| None::<(bool, String)>);
    let mut res_submitting = use_signal(|| false);

    // Tab 4: Physical inventory & modal
    let mut inventory_search = use_signal(String::new);
    let mut physical_modal_open = use_signal(|| false);
    let mut phys_title = use_signal(String::new);
    let mut phys_author = use_signal(String::new);
    let mut phys_genre = use_signal(|| "Referensi".to_string());
    let mut phys_isbn = use_signal(String::new);
    let mut phys_shelf = use_signal(|| "RAK-A1".to_string());
    let mut phys_copies = use_signal(|| 3_i32);
    let mut phys_error = use_signal(|| None::<String>);
    let mut phys_submitting = use_signal(|| false);

    // Tab 5: Members & modal
    let mut member_search = use_signal(String::new);
    let mut user_modal_open = use_signal(|| false);
    let mut member_name = use_signal(String::new);
    let mut member_email = use_signal(String::new);
    let mut member_role = use_signal(|| "member".to_string());
    let mut member_error = use_signal(|| None::<String>);
    let mut member_submitting = use_signal(|| false);

    // Tab 6: LMS Integration
    let mut lms_api_key = use_signal(String::new);
    let mut lms_inst_code = use_signal(|| "UNIV-ID-01".to_string());
    let mut lms_ext_id = use_signal(|| "SISWA-2026-001".to_string());
    let mut lms_full_name = use_signal(|| "Siswa Integrasi LMS".to_string());
    let mut lms_email = use_signal(|| "siswa.lms@sekolah.sch.id".to_string());
    let mut lms_user_role = use_signal(|| "member".to_string());
    let mut lms_syncing = use_signal(|| false);
    let mut lms_test_result = use_signal(|| None::<(bool, String)>);
    let mut selected_embed_book_id = use_signal(String::new);

    // Double-Password Reset Modal state
    let mut reset_modal_open = use_signal(|| false);
    let mut reset_pass_one = use_signal(String::new);
    let mut reset_pass_two = use_signal(String::new);
    let mut reset_error = use_signal(|| None::<String>);
    let mut reset_success = use_signal(|| None::<String>);
    let mut resetting = use_signal(|| false);

    // Clone loaded collections into owned values so RSX closures stay clean
    let needs_setup = auth_status_res
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(|s| s.needs_initial_setup)
        .unwrap_or(false);

    let catalog_loaded = matches!(&*catalog_res.read(), Some(Some(_)));
    let digital_books: Vec<DigitalBook> = match &*catalog_res.read() {
        Some(Some(list)) => list.clone(),
        _ => Vec::new(),
    };
    let physical_books: Vec<PhysicalBook> = match &*physical_res.read() {
        Some(Some(list)) => list.clone(),
        _ => Vec::new(),
    };
    let loans: Vec<LoanRecord> = match &*loans_res.read() {
        Some(Some(list)) => list.clone(),
        _ => Vec::new(),
    };
    let reservations: Vec<ReservationRecord> = match &*reservations_res.read() {
        Some(Some(list)) => list.clone(),
        _ => Vec::new(),
    };
    let users: Vec<LibraryUser> = match &*users_res.read() {
        Some(Some(list)) => list.clone(),
        _ => Vec::new(),
    };

    let current_role = admin_user()
        .as_ref()
        .map(|u| u.role.clone())
        .unwrap_or_else(|| "admin".to_string());
    let is_admin_role = current_role.eq_ignore_ascii_case("admin");
    let role_badge_label = if is_admin_role {
        "ADMIN"
    } else {
        "PUSTAKAWAN"
    };

    // Computed real stats from backend collections + checked PDF health map
    let health_snapshot = pdf_health_map();
    let valid_pdf_count = digital_books
        .iter()
        .filter(|b| health_snapshot.get(&b.id).copied() == Some(true))
        .count();
    let broken_pdf_count = digital_books
        .iter()
        .filter(|b| health_snapshot.get(&b.id).copied() == Some(false))
        .count();

    let total_physical_stock: i32 = physical_books.iter().map(|b| b.total_copies).sum();
    let avail_physical_stock: i32 = physical_books.iter().map(|b| b.available_copies).sum();

    let active_loans_count = loans.iter().filter(|l| l.returned_at.is_none()).count();
    let overdue_loans_count = loans
        .iter()
        .filter(|l| l.returned_at.is_none() && l.status == "overdue")
        .count();
    let pending_reservations_count = reservations
        .iter()
        .filter(|r| r.status == "pending")
        .count();

    // Filtered views
    let d_search = digital_search().trim().to_lowercase();
    let d_genre = digital_genre();
    let d_status = digital_status_filter();
    let filtered_digital_books: Vec<DigitalBook> = digital_books
        .iter()
        .filter(|book| {
            if !d_search.is_empty() {
                let matches = book.title.to_lowercase().contains(&d_search)
                    || book.author.to_lowercase().contains(&d_search)
                    || book
                        .isbn
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&d_search);
                if !matches {
                    return false;
                }
            }
            if d_genre != "Semua" && book.genre != d_genre {
                return false;
            }
            let status_opt = health_snapshot.get(&book.id).copied();
            match d_status.as_str() {
                "valid" => status_opt == Some(true),
                "broken" => status_opt == Some(false),
                "unchecked" => status_opt.is_none(),
                _ => true,
            }
        })
        .cloned()
        .collect();

    let l_search = loan_search().trim().to_lowercase();
    let l_filter = loan_status_filter();
    let filtered_loans: Vec<LoanRecord> = loans
        .iter()
        .filter(|loan| {
            if !l_search.is_empty()
                && !loan.book_title.to_lowercase().contains(&l_search)
                && !loan.user_name.to_lowercase().contains(&l_search)
            {
                return false;
            }
            match l_filter.as_str() {
                "active" => loan.returned_at.is_none() && loan.status != "overdue",
                "overdue" => loan.returned_at.is_none() && loan.status == "overdue",
                "returned" => loan.returned_at.is_some() || loan.status == "returned",
                _ => true,
            }
        })
        .cloned()
        .collect();

    let inv_search = inventory_search().trim().to_lowercase();
    let filtered_physical_books: Vec<PhysicalBook> = physical_books
        .iter()
        .filter(|b| {
            if inv_search.is_empty() {
                true
            } else {
                b.title.to_lowercase().contains(&inv_search)
                    || b.author.to_lowercase().contains(&inv_search)
                    || b.shelf_code.to_lowercase().contains(&inv_search)
                    || b.isbn.to_lowercase().contains(&inv_search)
            }
        })
        .cloned()
        .collect();

    let m_search = member_search().trim().to_lowercase();
    let filtered_users: Vec<LibraryUser> = users
        .iter()
        .filter(|u| {
            if m_search.is_empty() {
                true
            } else {
                u.full_name.to_lowercase().contains(&m_search)
                    || u.email.to_lowercase().contains(&m_search)
                    || u.role.to_lowercase().contains(&m_search)
            }
        })
        .cloned()
        .collect();

    // Clone digital books list for bulk PDF health check closure
    let books_for_bulk_check = digital_books.clone();
    let books_for_bulk_check_tab = digital_books.clone();

    let default_user_id_loan = users.first().map(|u| u.id.to_string()).unwrap_or_default();
    let default_user_id_res = default_user_id_loan.clone();
    let default_phys_id_loan = physical_books
        .first()
        .map(|b| b.id.to_string())
        .unwrap_or_default();
    let default_phys_id_res = default_phys_id_loan.clone();

    let active_embed_id = {
        let sel = selected_embed_book_id();
        if !sel.is_empty() {
            sel
        } else {
            digital_books
                .first()
                .map(|b| b.id.to_string())
                .unwrap_or_else(|| "00000000-0000-0000-0000-000000000001".to_string())
        }
    };
    let embed_iframe_code = format!(
        "<iframe src=\"{}/embed/{}\" width=\"100%\" height=\"600\" frameborder=\"0\"></iframe>",
        current_origin(),
        active_embed_id
    );

    rsx! {
        div { class: "min-h-[100dvh] w-full bg-stone-50 text-stone-900 font-sans pb-12 flex flex-col",
            // Single Unified Panel Pengelola Header
            header { class: "bg-white border-b border-stone-200 sticky top-0 z-30 shadow-2xs w-full",
                div { class: "w-full max-w-none mx-0 px-2 sm:px-4",
                    div { class: "py-3.5 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3",
                        div { class: "flex items-center gap-3 min-w-0",
                            Link {
                                to: Route::Bookshelf {},
                                class: "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-800 shrink-0",
                                svg {
                                    class: "w-3.5 h-3.5",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    view_box: "0 0 24 24",
                                    "aria-hidden": "true",
                                    path { d: "M19 12H5M12 19l-7-7 7-7" }
                                }
                                span { "Rak Buku" }
                            }
                            div { class: "hidden sm:block shrink-0",
                                PustakaLogo { light_mode: true }
                            }
                            div { class: "min-w-0",
                                div { class: "flex items-center gap-2",
                                    h1 { class: "text-base font-bold text-stone-900 tracking-tight truncate",
                                        "Pustaka Literasi · Panel Pengelola"
                                    }
                                    if auth_token().is_some() {
                                        span { class: "inline-flex items-center gap-1 px-2 py-0.5 text-[11px] font-mono font-semibold rounded bg-stone-100 text-stone-700 border border-stone-200 shrink-0",
                                            svg {
                                                class: "w-3.5 h-3.5 text-teal-700",
                                                fill: "none",
                                                stroke: "currentColor",
                                                stroke_width: "2",
                                                view_box: "0 0 24 24",
                                                "aria-hidden": "true",
                                                path { d: "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" }
                                                path { d: "M9 12l2 2 4-4" }
                                            }
                                            span { "{role_badge_label}" }
                                        }
                                    }
                                }
                                p { class: "text-xs text-stone-500 mt-0.5 truncate",
                                    "Semua manajemen e-book, peminjaman, reservasi, inventaris fisik, anggota & API LMS dalam satu panel."
                                }
                            }
                        }

                        if auth_token().is_some() {
                            div { class: "flex items-center gap-2 self-end sm:self-auto shrink-0",
                                if is_admin_role {
                                    button {
                                        r#type: "button",
                                        class: "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-bold rounded-lg bg-rose-600 hover:bg-rose-700 text-white shadow-xs cursor-pointer transition-colors",
                                        onclick: move |_| {
                                            reset_pass_one.set(String::new());
                                            reset_pass_two.set(String::new());
                                            reset_error.set(None);
                                            reset_modal_open.set(true);
                                        },
                                        svg {
                                            class: "w-3.5 h-3.5",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            path { d: "M7.86 2h8.28L22 7.86v8.28L16.14 22H7.86L2 16.14V7.86L7.86 2z" }
                                            line { x1: "12", y1: "8", x2: "12", y2: "12" }
                                            line { x1: "12", y1: "16", x2: "12.01", y2: "16" }
                                        }
                                        span { "Reset Seluruh Data" }
                                    }
                                }

                                button {
                                    r#type: "button",
                                    title: "Segarkan data seluruh sistem",
                                    class: "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-300 bg-white hover:bg-stone-50 text-stone-800 cursor-pointer",
                                    onclick: move |_| admin_refresh.set(admin_refresh() + 1),
                                    svg {
                                        class: "w-3.5 h-3.5",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "2",
                                        view_box: "0 0 24 24",
                                        "aria-hidden": "true",
                                        path { d: "M21 2v6h-6" }
                                        path { d: "M3 12a9 9 0 0 1 15-6.7L21 8" }
                                        path { d: "M3 22v-6h6" }
                                        path { d: "M21 12a9 9 0 0 1-15 6.7L3 16" }
                                    }
                                    span { class: "hidden sm:inline", "Segarkan" }
                                }

                                button {
                                    r#type: "button",
                                    class: "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg border border-rose-200 bg-rose-50 hover:bg-rose-100 text-rose-800 cursor-pointer",
                                    onclick: move |_| {
                                        auth_token.set(None);
                                        admin_user.set(None);
                                    },
                                    svg {
                                        class: "w-3.5 h-3.5",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "2",
                                        view_box: "0 0 24 24",
                                        "aria-hidden": "true",
                                        path { d: "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" }
                                        polyline { points: "16 17 21 12 16 7" }
                                        line { x1: "21", y1: "12", x2: "9", y2: "12" }
                                    }
                                    span { "Keluar" }
                                }
                            }
                        }
                    }

                    // Unified 6-Module Navigation Tabs (shown when authenticated)
                    if auth_token().is_some() {
                        nav {
                            class: "flex items-center gap-1 overflow-x-auto border-t border-stone-100 pt-1.5 pb-2",
                            "aria-label": "Modul Pengelola Perpustakaan",
                            button {
                                r#type: "button",
                                onclick: move |_| active_tab.set(AdminTab::Overview),
                                class: if active_tab() == AdminTab::Overview {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-stone-900 text-white shadow-xs whitespace-nowrap cursor-pointer transition-colors"
                                } else {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg text-stone-600 hover:bg-stone-100 whitespace-nowrap cursor-pointer transition-colors"
                                },
                                svg {
                                    class: "w-3.5 h-3.5",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    view_box: "0 0 24 24",
                                    "aria-hidden": "true",
                                    rect { x: "3", y: "3", width: "7", height: "9", rx: "1" }
                                    rect { x: "14", y: "3", width: "7", height: "5", rx: "1" }
                                    rect { x: "14", y: "12", width: "7", height: "9", rx: "1" }
                                    rect { x: "3", y: "16", width: "7", height: "5", rx: "1" }
                                }
                                span { "Ikhtisar" }
                            }

                            button {
                                r#type: "button",
                                onclick: move |_| active_tab.set(AdminTab::Digital),
                                class: if active_tab() == AdminTab::Digital {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-stone-900 text-white shadow-xs whitespace-nowrap cursor-pointer transition-colors"
                                } else {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg text-stone-600 hover:bg-stone-100 whitespace-nowrap cursor-pointer transition-colors"
                                },
                                svg {
                                    class: "w-3.5 h-3.5",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    view_box: "0 0 24 24",
                                    "aria-hidden": "true",
                                    path { d: "M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z" }
                                    path { d: "M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z" }
                                }
                                span { "Katalog E-Book" }
                                span { class: "text-[10px] px-1.5 py-0.5 rounded-full bg-stone-200 text-stone-800 tabular-nums font-mono",
                                    "{digital_books.len()}"
                                }
                            }

                            button {
                                r#type: "button",
                                onclick: move |_| active_tab.set(AdminTab::Circulation),
                                class: if active_tab() == AdminTab::Circulation {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-teal-800 text-white shadow-xs whitespace-nowrap cursor-pointer transition-colors"
                                } else {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg text-stone-600 hover:bg-stone-100 whitespace-nowrap cursor-pointer transition-colors"
                                },
                                svg {
                                    class: "w-3.5 h-3.5",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    view_box: "0 0 24 24",
                                    "aria-hidden": "true",
                                    path { d: "M8 3L4 7l4 4" }
                                    path { d: "M4 7h16" }
                                    path { d: "M16 21l4-4-4-4" }
                                    path { d: "M20 17H4" }
                                }
                                span { "Sirkulasi & Reservasi" }
                                if active_loans_count + pending_reservations_count > 0 {
                                    span { class: "text-[10px] px-1.5 py-0.5 rounded-full bg-teal-100 text-teal-800 font-bold tabular-nums font-mono",
                                        "{active_loans_count + pending_reservations_count}"
                                    }
                                }
                            }

                            button {
                                r#type: "button",
                                onclick: move |_| active_tab.set(AdminTab::Inventory),
                                class: if active_tab() == AdminTab::Inventory {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-stone-900 text-white shadow-xs whitespace-nowrap cursor-pointer transition-colors"
                                } else {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg text-stone-600 hover:bg-stone-100 whitespace-nowrap cursor-pointer transition-colors"
                                },
                                svg {
                                    class: "w-3.5 h-3.5",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    view_box: "0 0 24 24",
                                    "aria-hidden": "true",
                                    path { d: "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20" }
                                    polyline { points: "10 2 10 10 13 7 16 10 16 2" }
                                }
                                span { "Buku Fisik" }
                                span { class: "text-[10px] px-1.5 py-0.5 rounded-full bg-stone-200 text-stone-800 tabular-nums font-mono",
                                    "{physical_books.len()}"
                                }
                            }

                            button {
                                r#type: "button",
                                onclick: move |_| active_tab.set(AdminTab::Members),
                                class: if active_tab() == AdminTab::Members {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-stone-900 text-white shadow-xs whitespace-nowrap cursor-pointer transition-colors"
                                } else {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg text-stone-600 hover:bg-stone-100 whitespace-nowrap cursor-pointer transition-colors"
                                },
                                svg {
                                    class: "w-3.5 h-3.5",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    view_box: "0 0 24 24",
                                    "aria-hidden": "true",
                                    path { d: "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" }
                                    circle { cx: "9", cy: "7", r: "4" }
                                    path { d: "M22 21v-2a4 4 0 0 0-3-3.87" }
                                    path { d: "M16 3.13a4 4 0 0 1 0 7.75" }
                                }
                                span { "Anggota" }
                                span { class: "text-[10px] px-1.5 py-0.5 rounded-full bg-stone-200 text-stone-800 tabular-nums font-mono",
                                    "{users.len()}"
                                }
                            }

                            button {
                                r#type: "button",
                                onclick: move |_| active_tab.set(AdminTab::Lms),
                                class: if active_tab() == AdminTab::Lms {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg bg-stone-900 text-white shadow-xs whitespace-nowrap cursor-pointer transition-colors"
                                } else {
                                    "inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg text-stone-600 hover:bg-stone-100 whitespace-nowrap cursor-pointer transition-colors"
                                },
                                svg {
                                    class: "w-3.5 h-3.5",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    view_box: "0 0 24 24",
                                    "aria-hidden": "true",
                                    circle { cx: "7.5", cy: "15.5", r: "5.5" }
                                    path { d: "m21 2-9.6 9.6" }
                                    path { d: "m15.5 7.5 3 3L22 7l-3-3" }
                                }
                                span { "Integrasi LMS" }
                            }
                        }
                    }
                }
            }

            main { class: "w-full max-w-none mx-0 flex-1 px-2 sm:px-4 pt-6 space-y-6",
                if auth_token().is_none() {
                    if needs_setup {
                        section { class: "max-w-md mx-auto bg-white border border-stone-200 rounded-2xl p-6 shadow-sm space-y-4 mt-4",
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
                                    class: "w-full py-2.5 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer",
                                    if setting_up() { "Menyimpan..." } else { "Aktifkan Super Admin" }
                                }
                            }
                        }
                    } else {
                        section { class: "max-w-md mx-auto bg-white border border-stone-200 rounded-2xl p-6 shadow-sm space-y-4 mt-4",
                            h2 { class: "text-base font-bold text-stone-900", "Masuk Panel Pengelola" }
                            p { class: "text-xs text-stone-600",
                                "Gunakan kredensial Super Admin atau Pustakawan untuk membuka manajemen katalog, sirkulasi, dan integrasi LMS."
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
                                    if logging_in() { "Memverifikasi..." } else { "Masuk Panel Pengelola" }
                                }
                            }
                        }
                    }
                } else {
                    if let Some(msg) = reset_success() {
                        div {
                            role: "status",
                            class: "rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-xs font-medium text-emerald-900 flex items-center justify-between gap-3",
                            span { "{msg}" }
                            button {
                                r#type: "button",
                                class: "text-emerald-800 font-bold cursor-pointer",
                                onclick: move |_| reset_success.set(None),
                                "✕"
                            }
                        }
                    }

                    // ======================= TAB 1: IKHTISAR =======================
                    if active_tab() == AdminTab::Overview {
                        div { class: "space-y-6",
                            // 6 KPI Cards Grid
                            div { class: "grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-3.5",
                                div { class: "bg-white border border-stone-200 rounded-xl p-4 shadow-2xs",
                                    p { class: "text-[11px] font-semibold text-stone-500 uppercase tracking-wide",
                                        "E-BOOK DIGITAL"
                                    }
                                    p { class: "text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums",
                                        "{digital_books.len()}"
                                    }
                                    p { class: "text-[11px] text-stone-500 mt-1 flex items-center gap-1",
                                        span { class: "text-emerald-700 font-semibold", "{valid_pdf_count} aktif" }
                                        span { "·" }
                                        span { class: "text-rose-700", "{broken_pdf_count} mati" }
                                    }
                                }

                                div { class: "bg-white border border-stone-200 rounded-xl p-4 shadow-2xs",
                                    p { class: "text-[11px] font-semibold text-stone-500 uppercase tracking-wide",
                                        "KOLEKSI BUKU FISIK"
                                    }
                                    p { class: "text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums",
                                        "{physical_books.len()}"
                                    }
                                    p { class: "text-[11px] text-stone-500 mt-1",
                                        "Stok {avail_physical_stock}/{total_physical_stock}"
                                    }
                                }

                                div { class: "bg-white border border-stone-200 rounded-xl p-4 shadow-2xs",
                                    p { class: "text-[11px] font-semibold text-stone-500 uppercase tracking-wide",
                                        "PEMINJAMAN AKTIF"
                                    }
                                    p { class: "text-2xl font-bold font-mono text-teal-800 mt-1 tabular-nums",
                                        "{active_loans_count}"
                                    }
                                    p { class: "text-[11px] text-stone-500 mt-1",
                                        if overdue_loans_count > 0 {
                                            span { class: "text-rose-700 font-semibold", "{overdue_loans_count} lewat tempo" }
                                        } else {
                                            span { "Semua tepat waktu" }
                                        }
                                    }
                                }

                                div { class: "bg-white border border-stone-200 rounded-xl p-4 shadow-2xs",
                                    p { class: "text-[11px] font-semibold text-stone-500 uppercase tracking-wide",
                                        "ANTREAN RESERVASI"
                                    }
                                    p { class: "text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums",
                                        "{pending_reservations_count}"
                                    }
                                    p { class: "text-[11px] text-stone-500 mt-1", "Siap diproses" }
                                }

                                div { class: "bg-white border border-stone-200 rounded-xl p-4 shadow-2xs",
                                    p { class: "text-[11px] font-semibold text-stone-500 uppercase tracking-wide",
                                        "ANGGOTA PERPUSTAKAAN"
                                    }
                                    p { class: "text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums",
                                        "{users.len()}"
                                    }
                                    p { class: "text-[11px] text-stone-500 mt-1", "Siswa, guru & staf" }
                                }

                                div { class: "bg-white border border-stone-200 rounded-xl p-4 shadow-2xs",
                                    p { class: "text-[11px] font-semibold text-stone-500 uppercase tracking-wide",
                                        "API & LMS"
                                    }
                                    if catalog_loaded {
                                        p { class: "text-2xl font-bold font-mono text-emerald-700 mt-1", "Terhubung" }
                                        p { class: "text-[11px] text-stone-500 mt-1", "Sesi Bearer & Sync LMS" }
                                    } else {
                                        p { class: "text-2xl font-bold font-mono text-amber-700 mt-1", "Memuat" }
                                        p { class: "text-[11px] text-stone-500 mt-1", "Memeriksa layanan" }
                                    }
                                }
                            }

                            // Tindakan Cepat Pustakawan (5 Cards)
                            div { class: "bg-white border border-stone-200 rounded-2xl p-5 shadow-xs",
                                h2 { class: "text-sm font-bold text-stone-900 mb-3", "Tindakan Cepat Pustakawan" }
                                div { class: "grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3",
                                    button {
                                        r#type: "button",
                                        onclick: move |_| active_tab.set(AdminTab::Circulation),
                                        class: "flex flex-col items-center justify-center p-3.5 rounded-xl border border-teal-200 bg-teal-50/70 hover:bg-teal-100 text-teal-900 transition-colors cursor-pointer text-center",
                                        svg {
                                            class: "w-5 h-5 mb-1.5 text-teal-700",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            path { d: "M8 3L4 7l4 4" }
                                            path { d: "M4 7h16" }
                                            path { d: "M16 21l4-4-4-4" }
                                            path { d: "M20 17H4" }
                                        }
                                        span { class: "text-xs font-bold", "Catat Peminjaman" }
                                        span { class: "text-[10px] text-teal-700 mt-0.5", "Sirkulasi & pengembalian" }
                                    }

                                    button {
                                        r#type: "button",
                                        onclick: move |_| {
                                            book_error.set(None);
                                            digital_modal_open.set(true);
                                        },
                                        class: "flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center",
                                        svg {
                                            class: "w-5 h-5 mb-1.5 text-[#E07A2B]",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            line { x1: "12", y1: "5", x2: "12", y2: "19" }
                                            line { x1: "5", y1: "12", x2: "19", y2: "12" }
                                        }
                                        span { class: "text-xs font-bold", "Tambah E-Book Manual" }
                                        span { class: "text-[10px] text-stone-500 mt-0.5", "Input data tanpa scraping" }
                                    }

                                    button {
                                        r#type: "button",
                                        onclick: move |_| {
                                            phys_error.set(None);
                                            physical_modal_open.set(true);
                                        },
                                        class: "flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center",
                                        svg {
                                            class: "w-5 h-5 mb-1.5 text-stone-700",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            path { d: "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20" }
                                            polyline { points: "10 2 10 10 13 7 16 10 16 2" }
                                        }
                                        span { class: "text-xs font-bold", "Tambah Buku Fisik" }
                                        span { class: "text-[10px] text-stone-500 mt-0.5", "Atur stok & kode rak" }
                                    }

                                    button {
                                        r#type: "button",
                                        onclick: move |_| {
                                            member_error.set(None);
                                            user_modal_open.set(true);
                                        },
                                        class: "flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center",
                                        svg {
                                            class: "w-5 h-5 mb-1.5 text-stone-700",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            path { d: "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" }
                                            circle { cx: "9", cy: "7", r: "4" }
                                            line { x1: "19", y1: "8", x2: "19", y2: "14" }
                                            line { x1: "22", y1: "11", x2: "16", y2: "11" }
                                        }
                                        span { class: "text-xs font-bold", "Daftarkan Anggota" }
                                        span { class: "text-[10px] text-stone-500 mt-0.5", "Tambah siswa / guru" }
                                    }

                                    button {
                                        r#type: "button",
                                        disabled: health_checking_all(),
                                        onclick: move |_| {
                                            let books_snapshot = books_for_bulk_check.clone();
                                            health_checking_all.set(true);
                                            health_feedback.set(None);
                                            spawn(async move {
                                                let mut next_map = pdf_health_map();
                                                let mut checked = 0usize;
                                                let mut valid = 0usize;
                                                let mut broken = 0usize;
                                                for b in books_snapshot {
                                                    if b.pdf_url.trim().is_empty() {
                                                        continue;
                                                    }
                                                    let ok = check_pdf_url_health(&b.pdf_url).await;
                                                    next_map.insert(b.id, ok);
                                                    checked += 1;
                                                    if ok {
                                                        valid += 1;
                                                    } else {
                                                        broken += 1;
                                                    }
                                                }
                                                pdf_health_map.set(next_map);
                                                health_feedback.set(Some(format!(
                                                    "Pemeriksaan selesai: {} tautan PDF diperiksa ({} tautan aktif, {} tautan tidak terjangkau/CORS).",
                                                    checked, valid, broken
                                                )));
                                                health_checking_all.set(false);
                                            });
                                        },
                                        class: "flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center disabled:opacity-50",
                                        svg {
                                            class: "w-5 h-5 mb-1.5 text-teal-700",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            polyline { points: "22 12 18 12 15 21 9 3 6 12 2 12" }
                                        }
                                        span { class: "text-xs font-bold",
                                            if health_checking_all() { "Memeriksa..." } else { "Health Check PDF" }
                                        }
                                        span { class: "text-[10px] text-stone-500 mt-0.5", "Verifikasi tautan aktif" }
                                    }
                                }
                                if let Some(msg) = health_feedback() {
                                    p { class: "mt-3 text-xs px-3 py-2 rounded-lg bg-teal-50 border border-teal-200 text-teal-900",
                                        "{msg}"
                                    }
                                }
                            }

                            // Overview Recent Tables Split
                            div { class: "grid grid-cols-1 lg:grid-cols-2 gap-6",
                                // Sirkulasi Terbaru
                                div { class: "bg-white border border-stone-200 rounded-2xl p-5 shadow-xs",
                                    div { class: "flex items-center justify-between mb-3",
                                        h3 { class: "text-sm font-bold text-stone-900", "Sirkulasi Terbaru" }
                                        button {
                                            r#type: "button",
                                            onclick: move |_| active_tab.set(AdminTab::Circulation),
                                            class: "text-xs font-semibold text-teal-800 hover:underline cursor-pointer",
                                            "Buka Sirkulasi Penuh →"
                                        }
                                    }
                                    if loans.is_empty() {
                                        p { class: "py-8 text-center text-xs text-stone-500",
                                            "Belum ada catatan peminjaman buku fisik."
                                        }
                                    } else {
                                        div { class: "divide-y divide-stone-100",
                                            for loan in loans.iter().take(5) {
                                                div { key: "{loan.id}", class: "py-2.5 flex items-center justify-between gap-2 text-xs",
                                                    div { class: "min-w-0",
                                                        p { class: "font-bold text-stone-900 truncate", "{loan.book_title}" }
                                                        p { class: "text-[11px] text-stone-500",
                                                            "{loan.user_name} · Jatuh Tempo "
                                                            span { class: "font-mono tabular-nums", "{loan.due_date}" }
                                                        }
                                                    }
                                                    span { class: "text-[11px] font-semibold shrink-0",
                                                        if loan.status == "returned" || loan.returned_at.is_some() {
                                                            span { class: "text-emerald-700", "Dikembalikan" }
                                                        } else if loan.status == "overdue" {
                                                            span { class: "text-rose-700", "Terlambat" }
                                                        } else {
                                                            span { class: "text-teal-700", "Aktif" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                // Status Dokumen PDF E-Book
                                div { class: "bg-white border border-stone-200 rounded-2xl p-5 shadow-xs",
                                    div { class: "flex items-center justify-between mb-3",
                                        h3 { class: "text-sm font-bold text-stone-900", "Status Dokumen PDF E-Book" }
                                        button {
                                            r#type: "button",
                                            onclick: move |_| active_tab.set(AdminTab::Digital),
                                            class: "text-xs font-semibold text-teal-800 hover:underline cursor-pointer",
                                            "Buka Katalog E-Book →"
                                        }
                                    }
                                    if digital_books.is_empty() {
                                        p { class: "py-8 text-center text-xs text-stone-500",
                                            "Belum ada koleksi e-book digital."
                                        }
                                    } else {
                                        div { class: "divide-y divide-stone-100",
                                            for book in digital_books.iter().take(5) {
                                                {
                                                    let link_state = health_snapshot.get(&book.id).copied();
                                                    rsx! {
                                                        div { key: "{book.id}", class: "py-2.5 flex items-center justify-between gap-2 text-xs",
                                                            div { class: "min-w-0",
                                                                p { class: "font-bold text-stone-900 truncate", "{book.title}" }
                                                                p { class: "text-[11px] text-stone-500 truncate",
                                                                    "{book.author} · {book.genre}"
                                                                }
                                                            }
                                                            div { class: "flex items-center gap-1.5 shrink-0",
                                                                if link_state == Some(true) {
                                                                    span { class: "text-[11px] font-semibold text-emerald-700", "Link Aktif" }
                                                                } else if link_state == Some(false) {
                                                                    span { class: "text-[11px] font-bold text-rose-700", "Link Mati" }
                                                                } else {
                                                                    span { class: "text-[11px] text-stone-400", "Belum Dicek" }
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
                        }
                    }

                    // ======================= TAB 2: KATALOG E-BOOK =======================
                    if active_tab() == AdminTab::Digital {
                        div { class: "space-y-5",
                            // Toolbar, Filters & Integrated Scraper
                            div { class: "bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col gap-3",
                                div { class: "flex flex-col sm:flex-row sm:items-center justify-between gap-3",
                                    div { class: "flex flex-wrap items-center gap-2 flex-1 min-w-0",
                                        div { class: "relative flex-1 min-w-[200px]",
                                            svg {
                                                class: "w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none",
                                                fill: "none",
                                                stroke: "currentColor",
                                                stroke_width: "2",
                                                view_box: "0 0 24 24",
                                                "aria-hidden": "true",
                                                circle { cx: "11", cy: "11", r: "8" }
                                                line { x1: "21", y1: "21", x2: "16.65", y2: "16.65" }
                                            }
                                            input {
                                                r#type: "search",
                                                placeholder: "Cari judul, penulis, ISBN...",
                                                value: "{digital_search}",
                                                oninput: move |e| digital_search.set(e.value()),
                                                class: "w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-teal-700",
                                            }
                                        }

                                        select {
                                            value: "{digital_genre}",
                                            onchange: move |e| digital_genre.set(e.value()),
                                            class: "px-2.5 py-1.5 text-xs bg-white border border-stone-300 rounded-lg",
                                            option { value: "Semua", "Semua Genre" }
                                            option { value: "Teknologi", "Teknologi" }
                                            option { value: "Sains", "Sains" }
                                            option { value: "Sejarah", "Sejarah" }
                                            option { value: "Fiksi", "Fiksi" }
                                            option { value: "Sastra", "Sastra" }
                                            option { value: "Arsitektur", "Arsitektur" }
                                            option { value: "Referensi", "Referensi" }
                                        }

                                        select {
                                            value: "{digital_status_filter}",
                                            onchange: move |e| digital_status_filter.set(e.value()),
                                            class: "px-2.5 py-1.5 text-xs bg-white border border-stone-300 rounded-lg",
                                            option { value: "all", "Semua Status Link" }
                                            option { value: "valid", "Link Aktif" }
                                            option { value: "broken", "Link Mati" }
                                            option { value: "unchecked", "Belum Dicek" }
                                        }
                                    }

                                    div { class: "flex items-center gap-2 shrink-0",
                                        button {
                                            r#type: "button",
                                            onclick: move |_| {
                                                book_error.set(None);
                                                digital_modal_open.set(true);
                                            },
                                            class: "inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-[#E07A2B] hover:bg-[#c8671e] text-white shadow-xs cursor-pointer",
                                            svg {
                                                class: "w-3.5 h-3.5",
                                                fill: "none",
                                                stroke: "currentColor",
                                                stroke_width: "2",
                                                view_box: "0 0 24 24",
                                                "aria-hidden": "true",
                                                line { x1: "12", y1: "5", x2: "12", y2: "19" }
                                                line { x1: "5", y1: "12", x2: "19", y2: "12" }
                                            }
                                            span { "Tambah E-Book Manual" }
                                        }

                                        button {
                                            r#type: "button",
                                            disabled: health_checking_all(),
                                            onclick: move |_| {
                                                let books_snapshot = books_for_bulk_check_tab.clone();
                                                health_checking_all.set(true);
                                                health_feedback.set(None);
                                                spawn(async move {
                                                    let mut next_map = pdf_health_map();
                                                    let mut checked = 0usize;
                                                    let mut valid = 0usize;
                                                    let mut broken = 0usize;
                                                    for b in books_snapshot {
                                                        if b.pdf_url.trim().is_empty() {
                                                            continue;
                                                        }
                                                        let ok = check_pdf_url_health(&b.pdf_url).await;
                                                        next_map.insert(b.id, ok);
                                                        checked += 1;
                                                        if ok {
                                                            valid += 1;
                                                        } else {
                                                            broken += 1;
                                                        }
                                                    }
                                                    pdf_health_map.set(next_map);
                                                    health_feedback.set(Some(format!(
                                                        "Pemeriksaan selesai: {} tautan PDF diperiksa ({} tautan aktif, {} tautan tidak terjangkau/CORS).",
                                                        checked, valid, broken
                                                    )));
                                                    health_checking_all.set(false);
                                                });
                                            },
                                            class: "inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-stone-900 hover:bg-stone-800 text-white shadow-xs disabled:opacity-50 cursor-pointer",
                                            svg {
                                                class: "w-3.5 h-3.5",
                                                fill: "none",
                                                stroke: "currentColor",
                                                stroke_width: "2",
                                                view_box: "0 0 24 24",
                                                "aria-hidden": "true",
                                                polyline { points: "22 12 18 12 15 21 9 3 6 12 2 12" }
                                            }
                                            span {
                                                if health_checking_all() { "Mengecek..." } else { "Health Check Semua" }
                                            }
                                        }
                                    }
                                }

                                // Integrated Quick Scraper / Recursive Domain Crawler
                                form {
                                    class: "pt-3 border-t border-stone-100 flex flex-col md:flex-row md:items-center gap-2.5",
                                    onsubmit: move |evt| {
                                        evt.prevent_default();
                                        let url_val = scrape_url();
                                        let Some(token) = auth_token() else { return; };
                                        scraping.set(true);
                                        scrape_status.set(None);
                                        scrape_ok.set(true);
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
                                                    let is_http_ok = resp.ok();
                                                    let data = resp.json::<serde_json::Value>().await.ok();
                                                    let initial_msg = data
                                                        .as_ref()
                                                        .and_then(|v| {
                                                            v.get("message")
                                                                .or_else(|| v.get("error"))
                                                                .and_then(|s| s.as_str())
                                                        })
                                                        .unwrap_or("Proses scraping berjalan.")
                                                        .to_string();
                                                    scrape_ok.set(is_http_ok);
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
                                                                    scrape_ok.set(job_status != "failed");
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
                                                    scrape_ok.set(false);
                                                    scrape_status.set(Some("Gagal menghubungi layanan scraping.".to_string()));
                                                }
                                            }
                                            scraping.set(false);
                                        });
                                    },
                                    div { class: "flex items-center gap-2 text-xs font-semibold text-stone-700 whitespace-nowrap",
                                        svg {
                                            class: "w-3.5 h-3.5 text-[#E07A2B]",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            circle { cx: "12", cy: "12", r: "10" }
                                            line { x1: "2", y1: "12", x2: "22", y2: "12" }
                                            path { d: "M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" }
                                        }
                                        span { "Impor Cepat SIBI / Crawling URL:" }
                                    }
                                    input {
                                        r#type: "url",
                                        required: true,
                                        value: "{scrape_url}",
                                        oninput: move |e| scrape_url.set(e.value()),
                                        placeholder: "https://buku.kemendikdasmen.go.id/katalog/...",
                                        class: "flex-1 min-w-[200px] px-3 py-1.5 text-xs font-mono bg-stone-50 border border-stone-300 rounded-lg",
                                    }
                                    button {
                                        r#type: "button",
                                        onclick: move |_| scrape_url.set("https://buku.kemendikdasmen.go.id/katalog/".to_string()),
                                        class: "px-2.5 py-1.5 text-[11px] font-medium bg-stone-100 hover:bg-stone-200 text-stone-700 rounded-lg cursor-pointer whitespace-nowrap",
                                        "Katalog SIBI"
                                    }
                                    button {
                                        r#type: "button",
                                        disabled: scraping(),
                                        onclick: move |_| {
                                            let url_val = "https://buku.kemendikdasmen.go.id/katalog/".to_string();
                                            scrape_url.set(url_val.clone());
                                            let Some(token) = auth_token() else { return; };
                                            scraping.set(true);
                                            scrape_status.set(None);
                                            scrape_ok.set(true);
                                            spawn(async move {
                                                let res = Request::post("/api/admin/scrape")
                                                    .header("Authorization", &format!("Bearer {}", token))
                                                    .json(&serde_json::json!({ "url": url_val, "use_dummy": true }))
                                                    .unwrap()
                                                    .send()
                                                    .await;
                                                match res {
                                                    Ok(resp) => {
                                                        let status_code = resp.status();
                                                        let is_http_ok = resp.ok();
                                                        let data = resp.json::<serde_json::Value>().await.ok();
                                                        let initial_msg = data
                                                            .as_ref()
                                                            .and_then(|v| {
                                                                v.get("message")
                                                                    .or_else(|| v.get("error"))
                                                                    .and_then(|s| s.as_str())
                                                            })
                                                            .unwrap_or("Memuat dataset dummy scrape SIBI.")
                                                            .to_string();
                                                        scrape_ok.set(is_http_ok);
                                                        scrape_status.set(Some(initial_msg));

                                                        let status_url = data
                                                            .as_ref()
                                                            .and_then(|v| v.get("status_url").and_then(|s| s.as_str()))
                                                            .map(String::from);

                                                        if status_code == 202 {
                                                            if let Some(poll_url) = status_url {
                                                                for _ in 0..30 {
                                                                    gloo_timers::future::TimeoutFuture::new(500).await;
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
                                                                        scrape_ok.set(job_status != "failed");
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
                                                        scrape_ok.set(false);
                                                        scrape_status.set(Some("Gagal memuat dummy scrape SIBI.".to_string()));
                                                    }
                                                }
                                                scraping.set(false);
                                            });
                                        },
                                        class: "px-3 py-1.5 text-xs font-semibold bg-amber-50 hover:bg-amber-100 text-amber-900 border border-amber-200 rounded-lg disabled:opacity-50 cursor-pointer whitespace-nowrap",
                                        "Dummy Scrape SIBI"
                                    }
                                    button {
                                        r#type: "submit",
                                        disabled: scraping(),
                                        class: "px-3.5 py-1.5 text-xs font-bold bg-teal-800 hover:bg-teal-900 text-white rounded-lg disabled:opacity-50 cursor-pointer whitespace-nowrap",
                                        if scraping() { "Merayapi..." } else { "Scrape & Indeks" }
                                    }
                                }

                                if let Some(status) = scrape_status() {
                                    p {
                                        class: if scrape_ok() {
                                            "text-xs px-3 py-2 rounded-lg border bg-emerald-50 border-emerald-200 text-emerald-900"
                                        } else {
                                            "text-xs px-3 py-2 rounded-lg border bg-rose-50 border-rose-200 text-rose-900"
                                        },
                                        "{status}"
                                    }
                                }
                                if let Some(msg) = health_feedback() {
                                    p { class: "text-xs px-3 py-2 rounded-lg bg-teal-50 border border-teal-200 text-teal-900",
                                        "{msg}"
                                    }
                                }
                                if let Some(msg) = catalog_notice() {
                                    p { class: "text-xs px-3 py-2 rounded-lg bg-stone-100 border border-stone-200 text-stone-800",
                                        "{msg}"
                                    }
                                }
                            }

                            // E-Book Catalog Table
                            div { class: "bg-white border border-stone-200 rounded-2xl shadow-xs overflow-hidden",
                                div { class: "overflow-x-auto",
                                    table { class: "w-full text-left text-xs",
                                        thead { class: "bg-stone-50 border-b border-stone-200 text-stone-600",
                                            tr {
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Cover" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Judul & Penulis" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Sumber PDF" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Status Link" }
                                                th { class: "py-3 px-4 text-right font-semibold whitespace-nowrap", "Aksi" }
                                            }
                                        }
                                        tbody { class: "divide-y divide-stone-200",
                                            if filtered_digital_books.is_empty() {
                                                tr {
                                                    td { "colspan": "5", class: "py-8 text-center text-stone-500",
                                                        "Tidak ada buku digital yang sesuai dengan filter."
                                                    }
                                                }
                                            } else {
                                                for book in filtered_digital_books {
                                                    {
                                                        let bid = book.id;
                                                        let safe_pdf = is_safe_display_href(&book.pdf_url);
                                                        let pdf_check_target = book.pdf_url.clone();
                                                        let has_pdf = safe_pdf.is_some();
                                                        let link_state = health_snapshot.get(&bid).copied();
                                                        let cover_opt = book.cover_url.clone().filter(|u| is_safe_display_href(u).is_some());
                                                        let is_checking_row = checking_single_id() == Some(bid);
                                                        rsx! {
                                                            tr { key: "{bid}", class: "hover:bg-stone-50/80 transition-colors",
                                                                td { class: "py-3 px-4",
                                                                    if let Some(cover) = cover_opt {
                                                                        img {
                                                                            src: "{cover}",
                                                                            alt: "{book.title}",
                                                                            class: "w-10 h-14 object-cover rounded border border-stone-200",
                                                                        }
                                                                    } else {
                                                                        div { class: "w-10 h-14 rounded bg-slate-700 flex items-center justify-center text-[9px] font-mono text-white font-bold",
                                                                            "PDF"
                                                                        }
                                                                    }
                                                                }

                                                                td { class: "py-3 px-4 max-w-[300px]",
                                                                    p { class: "font-bold text-stone-900 line-clamp-2", "{book.title}" }
                                                                    p { class: "text-[11px] text-stone-500 truncate mt-0.5",
                                                                        "{book.author} · {book.genre} · {book.published_year} · {book.total_pages} hlm"
                                                                    }
                                                                }

                                                                td { class: "py-3 px-4 max-w-[230px]",
                                                                    if let Some(pdf_href) = safe_pdf {
                                                                        a {
                                                                            href: "{pdf_href}",
                                                                            target: "_blank",
                                                                            rel: "noreferrer",
                                                                            title: "{pdf_href}",
                                                                            class: "inline-flex items-center gap-1 font-mono text-[11px] text-amber-800 hover:underline truncate max-w-[210px]",
                                                                            span { class: "truncate", "{pdf_href}" }
                                                                            svg {
                                                                                class: "w-3 h-3 shrink-0",
                                                                                fill: "none",
                                                                                stroke: "currentColor",
                                                                                stroke_width: "2",
                                                                                view_box: "0 0 24 24",
                                                                                "aria-hidden": "true",
                                                                                path { d: "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" }
                                                                                polyline { points: "15 3 21 3 21 9" }
                                                                                line { x1: "10", y1: "14", x2: "21", y2: "3" }
                                                                            }
                                                                        }
                                                                    } else {
                                                                        span { class: "text-stone-400 text-[11px]", "Teks Flipbook" }
                                                                    }
                                                                }

                                                                td { class: "py-3 px-4 whitespace-nowrap",
                                                                    if link_state == Some(true) {
                                                                        span { class: "inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[11px] font-semibold bg-emerald-50 text-emerald-800 border border-emerald-200",
                                                                            "Link Aktif"
                                                                        }
                                                                    } else if link_state == Some(false) {
                                                                        span { class: "inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[11px] font-bold bg-rose-600 text-white",
                                                                            "Link Mati"
                                                                        }
                                                                    } else {
                                                                        span { class: "inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[11px] font-medium bg-stone-100 text-stone-600",
                                                                            "Belum Dicek"
                                                                        }
                                                                    }
                                                                }

                                                                td { class: "py-3 px-4 text-right whitespace-nowrap",
                                                                    div { class: "inline-flex items-center gap-1.5",
                                                                        Link {
                                                                            to: Route::ReadBook { id: bid },
                                                                            title: "Buka Flipbook Reader",
                                                                            class: "p-1.5 text-stone-600 hover:text-stone-900 rounded border border-stone-200 inline-flex items-center justify-center",
                                                                            svg {
                                                                                class: "w-3.5 h-3.5",
                                                                                fill: "none",
                                                                                stroke: "currentColor",
                                                                                stroke_width: "2",
                                                                                view_box: "0 0 24 24",
                                                                                "aria-hidden": "true",
                                                                                path { d: "M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" }
                                                                                circle { cx: "12", cy: "12", r: "3" }
                                                                            }
                                                                        }

                                                                        button {
                                                                            r#type: "button",
                                                                            disabled: is_checking_row || !has_pdf,
                                                                            title: "Periksa Tautan PDF",
                                                                            class: "px-2 py-1 text-[11px] font-semibold rounded bg-stone-900 text-white hover:bg-stone-800 disabled:opacity-40 cursor-pointer",
                                                                            onclick: move |_| {
                                                                                let url_to_check = pdf_check_target.clone();
                                                                                checking_single_id.set(Some(bid));
                                                                                spawn(async move {
                                                                                    let ok = check_pdf_url_health(&url_to_check).await;
                                                                                    let mut map = pdf_health_map();
                                                                                    map.insert(bid, ok);
                                                                                    pdf_health_map.set(map);
                                                                                    checking_single_id.set(None);
                                                                                });
                                                                            },
                                                                            if is_checking_row { "Cek..." } else { "Health" }
                                                                        }

                                                                        if is_admin_role {
                                                                            button {
                                                                                r#type: "button",
                                                                                title: "Hapus E-Book",
                                                                                class: "px-2 py-1 text-[11px] font-semibold rounded border border-rose-200 text-rose-700 hover:bg-rose-50 cursor-pointer",
                                                                                onclick: move |_| {
                                                                                    let Some(token) = auth_token() else { return; };
                                                                                    spawn(async move {
                                                                                        match Request::delete(&format!("/api/admin/books/{}", bid))
                                                                                            .header("Authorization", &format!("Bearer {}", token))
                                                                                            .send()
                                                                                            .await
                                                                                        {
                                                                                            Ok(r) if r.ok() => {
                                                                                                catalog_notice.set(Some("E-Book berhasil dihapus dari katalog.".to_string()));
                                                                                                admin_refresh.set(admin_refresh() + 1);
                                                                                            }
                                                                                            _ => {
                                                                                                catalog_notice.set(Some("Gagal menghapus e-book dari server.".to_string()));
                                                                                            }
                                                                                        }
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
                                    }
                                }
                            }
                        }
                    }

                    // ======================= TAB 3: SIRKULASI & RESERVASI =======================
                    if active_tab() == AdminTab::Circulation {
                        div { class: "space-y-5",
                            // Header banner
                            div { class: "bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3",
                                div {
                                    h2 { class: "text-sm font-bold text-stone-900", "Meja Pustakawan & Sirkulasi Peminjaman" }
                                    p { class: "text-xs text-stone-500 mt-0.5",
                                        "Catat peminjaman buku fisik, pantau tanggal jatuh tempo, proses pengembalian, dan kelola antrean reservasi."
                                    }
                                }
                                Link {
                                    to: Route::Loans {},
                                    class: "px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-800 shrink-0",
                                    "Lihat Halaman Publik Sirkulasi →"
                                }
                            }

                            // Quick Loan Creation Form
                            form {
                                class: "bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-4",
                                onsubmit: move |evt| {
                                    evt.prevent_default();
                                    loan_feedback.set(None);
                                    let chosen_uid = {
                                        let v = loan_user_id();
                                        if !v.is_empty() {
                                            v
                                        } else {
                                            default_user_id_loan.clone()
                                        }
                                    };
                                    let chosen_bid = {
                                        let v = loan_book_id();
                                        if !v.is_empty() {
                                            v
                                        } else {
                                            default_phys_id_loan.clone()
                                        }
                                    };
                                    let Ok(user_id) = Uuid::parse_str(&chosen_uid) else {
                                        loan_feedback.set(Some((false, "Pilih anggota peminjam terlebih dahulu.".to_string())));
                                        return;
                                    };
                                    let Ok(book_physical_id) = Uuid::parse_str(&chosen_bid) else {
                                        loan_feedback.set(Some((false, "Pilih buku fisik yang tersedia terlebih dahulu.".to_string())));
                                        return;
                                    };
                                    let Some(token) = auth_token() else {
                                        loan_feedback.set(Some((false, "Sesi petugas tidak ditemukan. Silakan masuk ulang.".to_string())));
                                        return;
                                    };
                                    let days = loan_duration_days().clamp(1, 30);
                                    loan_submitting.set(true);
                                    spawn(async move {
                                        let payload = CreateLoanRequest {
                                            user_id,
                                            book_physical_id,
                                            duration_days: days,
                                        };
                                        match Request::post("/api/loans")
                                            .header("Authorization", &format!("Bearer {}", token))
                                            .json(&payload)
                                            .unwrap()
                                            .send()
                                            .await
                                        {
                                            Ok(resp) if resp.ok() => {
                                                loan_feedback.set(Some((true, "Peminjaman buku fisik berhasil dicatat.".to_string())));
                                                admin_refresh.set(admin_refresh() + 1);
                                            }
                                            Ok(resp) if resp.status() == 409 => {
                                                loan_feedback.set(Some((false, "Stok buku fisik sedang habis (available_copies = 0).".to_string())));
                                            }
                                            _ => {
                                                loan_feedback.set(Some((false, "Gagal mencatat peminjaman.".to_string())));
                                            }
                                        }
                                        loan_submitting.set(false);
                                    });
                                },
                                div { class: "flex items-center justify-between border-b border-stone-100 pb-3",
                                    h3 { class: "text-sm font-bold text-stone-900", "Catat Peminjaman Buku Fisik" }
                                    span { class: "text-[11px] font-medium text-teal-800 bg-teal-50 border border-teal-200 px-2 py-0.5 rounded",
                                        "Durasi 1–30 Hari"
                                    }
                                }

                                div { class: "grid grid-cols-1 sm:grid-cols-3 gap-3.5",
                                    div {
                                        label { class: "block text-xs font-semibold text-stone-700 mb-1", "Anggota Peminjam" }
                                        select {
                                            class: "w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg",
                                            value: "{loan_user_id}",
                                            onchange: move |e| loan_user_id.set(e.value()),
                                            option { value: "", "Pilih anggota..." }
                                            for u in &users {
                                                option { value: "{u.id}", "{u.full_name} ({u.role})" }
                                            }
                                        }
                                    }

                                    div {
                                        label { class: "block text-xs font-semibold text-stone-700 mb-1", "Buku Fisik" }
                                        select {
                                            class: "w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg",
                                            value: "{loan_book_id}",
                                            onchange: move |e| loan_book_id.set(e.value()),
                                            option { value: "", "Pilih buku fisik..." }
                                            for b in &physical_books {
                                                option { value: "{b.id}", "{b.title} (Sisa {b.available_copies}/{b.total_copies} · {b.shelf_code})" }
                                            }
                                        }
                                    }

                                    div {
                                        label { class: "block text-xs font-semibold text-stone-700 mb-1", "Durasi Peminjaman (Hari)" }
                                        input {
                                            r#type: "number",
                                            min: "1",
                                            max: "30",
                                            value: "{loan_duration_days}",
                                            oninput: move |e| {
                                                if let Ok(v) = e.value().parse::<i64>() {
                                                    loan_duration_days.set(v);
                                                }
                                            },
                                            class: "w-full px-3 py-2 text-xs font-mono tabular-nums bg-white text-stone-900 border border-stone-300 rounded-lg",
                                        }
                                    }
                                }

                                if let Some((ok, msg)) = loan_feedback() {
                                    p {
                                        class: if ok {
                                            "text-xs font-medium text-emerald-800 bg-emerald-50 border border-emerald-200 rounded-lg px-3 py-2"
                                        } else {
                                            "text-xs font-medium text-rose-700 bg-rose-50 border border-rose-200 rounded-lg px-3 py-2"
                                        },
                                        "{msg}"
                                    }
                                }

                                div { class: "flex justify-end",
                                    button {
                                        r#type: "submit",
                                        disabled: loan_submitting(),
                                        class: "px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white transition-colors disabled:opacity-50 cursor-pointer",
                                        if loan_submitting() { "Menyimpan..." } else { "Simpan Peminjaman" }
                                    }
                                }
                            }

                            // Circulation Data Table
                            div { class: "bg-white border border-stone-200 rounded-2xl p-4 shadow-xs space-y-3",
                                div { class: "flex flex-col sm:flex-row sm:items-center justify-between gap-3",
                                    div { class: "relative flex-1 max-w-md",
                                        svg {
                                            class: "w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2",
                                            view_box: "0 0 24 24",
                                            "aria-hidden": "true",
                                            circle { cx: "11", cy: "11", r: "8" }
                                            line { x1: "21", y1: "21", x2: "16.65", y2: "16.65" }
                                        }
                                        input {
                                            r#type: "search",
                                            placeholder: "Cari nama peminjam atau judul buku...",
                                            value: "{loan_search}",
                                            oninput: move |e| loan_search.set(e.value()),
                                            class: "w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg",
                                        }
                                    }

                                    div { class: "flex items-center gap-1.5 p-1 rounded-lg bg-stone-100 border border-stone-200",
                                        button {
                                            r#type: "button",
                                            onclick: move |_| loan_status_filter.set("all".to_string()),
                                            class: if loan_status_filter() == "all" {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md bg-white text-stone-900 shadow-2xs cursor-pointer"
                                            } else {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md text-stone-600 cursor-pointer"
                                            },
                                            "Semua"
                                        }
                                        button {
                                            r#type: "button",
                                            onclick: move |_| loan_status_filter.set("active".to_string()),
                                            class: if loan_status_filter() == "active" {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md bg-white text-teal-800 shadow-2xs cursor-pointer"
                                            } else {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md text-stone-600 cursor-pointer"
                                            },
                                            "Aktif"
                                        }
                                        button {
                                            r#type: "button",
                                            onclick: move |_| loan_status_filter.set("overdue".to_string()),
                                            class: if loan_status_filter() == "overdue" {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md bg-white text-rose-800 shadow-2xs cursor-pointer"
                                            } else {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md text-stone-600 cursor-pointer"
                                            },
                                            "Terlambat"
                                        }
                                        button {
                                            r#type: "button",
                                            onclick: move |_| loan_status_filter.set("returned".to_string()),
                                            class: if loan_status_filter() == "returned" {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md bg-white text-stone-900 shadow-2xs cursor-pointer"
                                            } else {
                                                "px-2.5 py-1 text-[11px] font-semibold rounded-md text-stone-600 cursor-pointer"
                                            },
                                            "Selesai"
                                        }
                                    }
                                }

                                div { class: "overflow-x-auto rounded-xl border border-stone-200",
                                    table { class: "w-full text-left text-xs",
                                        thead { class: "bg-stone-50 border-b border-stone-200 text-stone-600",
                                            tr {
                                                th { class: "py-2.5 px-3 font-semibold whitespace-nowrap", "Peminjam" }
                                                th { class: "py-2.5 px-3 font-semibold whitespace-nowrap", "Judul Buku" }
                                                th { class: "py-2.5 px-3 font-semibold whitespace-nowrap", "Tgl Pinjam" }
                                                th { class: "py-2.5 px-3 font-semibold whitespace-nowrap", "Jatuh Tempo" }
                                                th { class: "py-2.5 px-3 font-semibold whitespace-nowrap", "Status" }
                                                th { class: "py-2.5 px-3 text-right font-semibold whitespace-nowrap", "Aksi" }
                                            }
                                        }
                                        tbody { class: "divide-y divide-stone-200",
                                            if filtered_loans.is_empty() {
                                                tr {
                                                    td { "colspan": "6", class: "py-8 text-center text-stone-500",
                                                        "Tidak ada data sirkulasi yang sesuai filter."
                                                    }
                                                }
                                            } else {
                                                for loan in filtered_loans {
                                                    {
                                                        let lid = loan.id;
                                                        let is_returned = loan.returned_at.is_some() || loan.status == "returned";
                                                        let is_overdue = !is_returned && loan.status == "overdue";
                                                        rsx! {
                                                            tr { key: "{lid}", class: "hover:bg-stone-50/80 transition-colors",
                                                                td { class: "py-2.5 px-3 font-semibold text-stone-900 whitespace-nowrap", "{loan.user_name}" }
                                                                td { class: "py-2.5 px-3 text-stone-800 max-w-[260px] truncate", "{loan.book_title}" }
                                                                td { class: "py-2.5 px-3 font-mono tabular-nums text-stone-500 whitespace-nowrap", "{loan.borrowed_at}" }
                                                                td { class: "py-2.5 px-3 font-mono tabular-nums whitespace-nowrap",
                                                                    span {
                                                                        class: if is_overdue { "text-rose-700 font-bold" } else { "text-stone-700" },
                                                                        "{loan.due_date}"
                                                                    }
                                                                }
                                                                td { class: "py-2.5 px-3 whitespace-nowrap",
                                                                    if is_returned {
                                                                        span { class: "text-emerald-700 font-semibold", "Dikembalikan" }
                                                                    } else if is_overdue {
                                                                        span { class: "text-rose-700 font-semibold", "Melewati Tempo" }
                                                                    } else {
                                                                        span { class: "text-teal-700 font-semibold", "Aktif" }
                                                                    }
                                                                }
                                                                td { class: "py-2.5 px-3 text-right whitespace-nowrap",
                                                                    if !is_returned {
                                                                        button {
                                                                            r#type: "button",
                                                                            class: "px-2.5 py-1 text-[11px] font-semibold bg-teal-800 text-white rounded hover:bg-teal-900 cursor-pointer",
                                                                            onclick: move |_| {
                                                                                let Some(token) = auth_token() else { return; };
                                                                                spawn(async move {
                                                                                    let _ = Request::post(&format!("/api/loans/{}/return", lid))
                                                                                        .header("Authorization", &format!("Bearer {}", token))
                                                                                        .send()
                                                                                        .await;
                                                                                    admin_refresh.set(admin_refresh() + 1);
                                                                                });
                                                                            },
                                                                            "Kembalikan"
                                                                        }
                                                                    } else {
                                                                        span { class: "text-[11px] text-stone-400", "Selesai" }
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
                            }

                            // Reservasi Section
                            div { class: "grid grid-cols-1 md:grid-cols-12 gap-5 pt-2",
                                form {
                                    class: "md:col-span-5 bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-3.5",
                                    onsubmit: move |evt| {
                                        evt.prevent_default();
                                        res_feedback.set(None);
                                        let chosen_uid = {
                                            let v = res_user_id();
                                            if !v.is_empty() {
                                                v
                                            } else {
                                                default_user_id_res.clone()
                                            }
                                        };
                                        let chosen_bid = {
                                            let v = res_book_id();
                                            if !v.is_empty() {
                                                v
                                            } else {
                                                default_phys_id_res.clone()
                                            }
                                        };
                                        let (Ok(user_id), Ok(book_physical_id)) = (
                                            Uuid::parse_str(&chosen_uid),
                                            Uuid::parse_str(&chosen_bid),
                                        ) else {
                                            res_feedback.set(Some((false, "Pilih anggota dan judul buku fisik untuk reservasi.".to_string())));
                                            return;
                                        };
                                        let Some(token) = auth_token() else {
                                            res_feedback.set(Some((false, "Sesi petugas tidak ditemukan. Silakan masuk ulang.".to_string())));
                                            return;
                                        };
                                        res_submitting.set(true);
                                        spawn(async move {
                                            let payload = CreateReservationRequest {
                                                user_id,
                                                book_physical_id,
                                            };
                                            match Request::post("/api/reservations")
                                                .header("Authorization", &format!("Bearer {}", token))
                                                .json(&payload)
                                                .unwrap()
                                                .send()
                                                .await
                                            {
                                                Ok(resp) if resp.ok() => {
                                                    res_feedback.set(Some((true, "Antrean reservasi berhasil disimpan.".to_string())));
                                                    admin_refresh.set(admin_refresh() + 1);
                                                }
                                                _ => {
                                                    res_feedback.set(Some((false, "Gagal menyimpan antrean reservasi.".to_string())));
                                                }
                                            }
                                            res_submitting.set(false);
                                        });
                                    },
                                    div { class: "flex items-center gap-2 text-teal-800 border-b border-stone-100 pb-2.5",
                                        h3 { class: "text-sm font-bold text-stone-900", "Buat Reservasi Baru" }
                                    }

                                    div {
                                        label { class: "block text-xs font-semibold text-stone-700 mb-1", "Anggota" }
                                        select {
                                            value: "{res_user_id}",
                                            onchange: move |e| res_user_id.set(e.value()),
                                            class: "w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg",
                                            option { value: "", "Pilih anggota..." }
                                            for u in &users {
                                                option { value: "{u.id}", "{u.full_name} ({u.role})" }
                                            }
                                        }
                                    }

                                    div {
                                        label { class: "block text-xs font-semibold text-stone-700 mb-1", "Buku Fisik" }
                                        select {
                                            value: "{res_book_id}",
                                            onchange: move |e| res_book_id.set(e.value()),
                                            class: "w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg",
                                            option { value: "", "Pilih buku fisik..." }
                                            for b in &physical_books {
                                                option { value: "{b.id}", "{b.title} (Sisa {b.available_copies}/{b.total_copies} di {b.shelf_code})" }
                                            }
                                        }
                                    }

                                    if let Some((ok, msg)) = res_feedback() {
                                        p {
                                            class: if ok {
                                                "text-xs text-emerald-800 bg-emerald-50 border border-emerald-200 rounded-lg p-2.5"
                                            } else {
                                                "text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5"
                                            },
                                            "{msg}"
                                        }
                                    }

                                    button {
                                        r#type: "submit",
                                        disabled: res_submitting(),
                                        class: "w-full py-2.5 text-xs font-bold rounded-lg bg-teal-800 text-white hover:bg-teal-900 transition-colors disabled:opacity-50 cursor-pointer",
                                        if res_submitting() { "Memproses..." } else { "Simpan Antrean Reservasi" }
                                    }
                                }

                                div { class: "md:col-span-7 bg-white border border-stone-200 rounded-2xl p-5 shadow-xs",
                                    h3 { class: "text-sm font-bold text-stone-900 mb-3", "Daftar Antrean Reservasi" }
                                    if reservations.is_empty() {
                                        p { class: "py-12 text-center text-xs text-stone-500",
                                            "Belum ada antrean reservasi buku fisik."
                                        }
                                    } else {
                                        div { class: "divide-y divide-stone-100",
                                            for res in &reservations {
                                                {
                                                    let expires_str = res.expires_at.format("%Y-%m-%d").to_string();
                                                    rsx! {
                                                        div { key: "{res.id}", class: "py-3 flex flex-wrap items-center justify-between gap-3 text-xs",
                                                            div { class: "min-w-0",
                                                                p { class: "font-bold text-stone-900 truncate", "{res.book_title}" }
                                                                p { class: "text-[11px] text-stone-500",
                                                                    "{res.user_name} · Berlaku s.d. "
                                                                    span { class: "font-mono tabular-nums", "{expires_str}" }
                                                                }
                                                            }
                                                            span { class: "text-[11px] font-mono text-stone-600 capitalize px-2 py-0.5 rounded bg-stone-100",
                                                                "{res.status}"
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
                    }

                    // ======================= TAB 4: BUKU FISIK =======================
                    if active_tab() == AdminTab::Inventory {
                        div { class: "space-y-5",
                            div { class: "bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col sm:flex-row sm:items-center justify-between gap-3",
                                div { class: "relative flex-1 max-w-md",
                                    svg {
                                        class: "w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "2",
                                        view_box: "0 0 24 24",
                                        "aria-hidden": "true",
                                        circle { cx: "11", cy: "11", r: "8" }
                                        line { x1: "21", y1: "21", x2: "16.65", y2: "16.65" }
                                    }
                                    input {
                                        r#type: "search",
                                        placeholder: "Cari buku fisik, penulis, ISBN, atau kode rak...",
                                        value: "{inventory_search}",
                                        oninput: move |e| inventory_search.set(e.value()),
                                        class: "w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg",
                                    }
                                }

                                button {
                                    r#type: "button",
                                    onclick: move |_| {
                                        phys_error.set(None);
                                        physical_modal_open.set(true);
                                    },
                                    class: "inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white shadow-xs cursor-pointer",
                                    svg {
                                        class: "w-3.5 h-3.5",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "2",
                                        view_box: "0 0 24 24",
                                        "aria-hidden": "true",
                                        line { x1: "12", y1: "5", x2: "12", y2: "19" }
                                        line { x1: "5", y1: "12", x2: "19", y2: "12" }
                                    }
                                    span { "Tambah Buku Fisik Baru" }
                                }
                            }

                            div { class: "bg-white border border-stone-200 rounded-2xl shadow-xs overflow-hidden",
                                div { class: "overflow-x-auto",
                                    table { class: "w-full text-left text-xs",
                                        thead { class: "bg-stone-50 border-b border-stone-200 text-stone-600",
                                            tr {
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Judul Buku Fisik" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Penulis & Genre" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "ISBN" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Kode Rak" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Stok Eksemplar" }
                                            }
                                        }
                                        tbody { class: "divide-y divide-stone-200",
                                            if filtered_physical_books.is_empty() {
                                                tr {
                                                    td { "colspan": "5", class: "py-8 text-center text-stone-500",
                                                        "Tidak ada buku fisik yang ditemukan."
                                                    }
                                                }
                                            } else {
                                                for book in filtered_physical_books {
                                                    tr { key: "{book.id}", class: "hover:bg-stone-50/80 transition-colors",
                                                        td { class: "py-3 px-4 font-bold text-stone-900 max-w-[280px]", "{book.title}" }
                                                        td { class: "py-3 px-4 text-stone-600", "{book.author} · {book.genre}" }
                                                        td { class: "py-3 px-4 font-mono text-[11px] text-stone-500", "{book.isbn}" }
                                                        td { class: "py-3 px-4 font-mono text-xs font-semibold text-teal-800", "{book.shelf_code}" }
                                                        td { class: "py-3 px-4 font-mono tabular-nums whitespace-nowrap",
                                                            span { class: "font-bold text-stone-900", "{book.available_copies}" }
                                                            span { class: "text-stone-400", " / {book.total_copies} tersedia" }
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

                    // ======================= TAB 5: ANGGOTA =======================
                    if active_tab() == AdminTab::Members {
                        div { class: "space-y-5",
                            div { class: "bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col sm:flex-row sm:items-center justify-between gap-3",
                                div { class: "relative flex-1 max-w-md",
                                    svg {
                                        class: "w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "2",
                                        view_box: "0 0 24 24",
                                        "aria-hidden": "true",
                                        circle { cx: "11", cy: "11", r: "8" }
                                        line { x1: "21", y1: "21", x2: "16.65", y2: "16.65" }
                                    }
                                    input {
                                        r#type: "search",
                                        placeholder: "Cari nama anggota, email, atau peran...",
                                        value: "{member_search}",
                                        oninput: move |e| member_search.set(e.value()),
                                        class: "w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg",
                                    }
                                }

                                button {
                                    r#type: "button",
                                    onclick: move |_| {
                                        member_error.set(None);
                                        user_modal_open.set(true);
                                    },
                                    class: "inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white shadow-xs cursor-pointer",
                                    svg {
                                        class: "w-3.5 h-3.5",
                                        fill: "none",
                                        stroke: "currentColor",
                                        stroke_width: "2",
                                        view_box: "0 0 24 24",
                                        "aria-hidden": "true",
                                        path { d: "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" }
                                        circle { cx: "9", cy: "7", r: "4" }
                                        line { x1: "19", y1: "8", x2: "19", y2: "14" }
                                        line { x1: "22", y1: "11", x2: "16", y2: "11" }
                                    }
                                    span { "Daftarkan Anggota Baru" }
                                }
                            }

                            div { class: "bg-white border border-stone-200 rounded-2xl shadow-xs overflow-hidden",
                                div { class: "overflow-x-auto",
                                    table { class: "w-full text-left text-xs",
                                        thead { class: "bg-stone-50 border-b border-stone-200 text-stone-600",
                                            tr {
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Nama Anggota" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Email" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Peran" }
                                                th { class: "py-3 px-4 font-semibold whitespace-nowrap", "Pinjaman Aktif" }
                                            }
                                        }
                                        tbody { class: "divide-y divide-stone-200",
                                            if filtered_users.is_empty() {
                                                tr {
                                                    td { "colspan": "4", class: "py-8 text-center text-stone-500",
                                                        "Tidak ada anggota yang cocok dengan pencarian."
                                                    }
                                                }
                                            } else {
                                                for u in filtered_users {
                                                    {
                                                        let active_count = loans
                                                            .iter()
                                                            .filter(|l| l.user_id == u.id && l.returned_at.is_none())
                                                            .count();
                                                        rsx! {
                                                            tr { key: "{u.id}", class: "hover:bg-stone-50/80 transition-colors",
                                                                td { class: "py-3 px-4 font-bold text-stone-900", "{u.full_name}" }
                                                                td { class: "py-3 px-4 text-stone-600", "{u.email}" }
                                                                td { class: "py-3 px-4 uppercase font-mono text-[11px]",
                                                                    span { class: "px-2 py-0.5 rounded bg-stone-100 border border-stone-200",
                                                                        "{u.role}"
                                                                    }
                                                                }
                                                                td { class: "py-3 px-4 font-mono tabular-nums",
                                                                    if active_count > 0 {
                                                                        span { class: "text-teal-800 font-bold", "{active_count} buku" }
                                                                    } else {
                                                                        span { class: "text-stone-400", "0" }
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
                            }
                        }
                    }

                    // ======================= TAB 6: INTEGRASI LMS =======================
                    if active_tab() == AdminTab::Lms {
                        div { class: "space-y-6",
                            div { class: "grid grid-cols-1 md:grid-cols-2 gap-6",
                                // Sync Users via POST /api/v1/lms/sync-users
                                form {
                                    class: "bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-4",
                                    onsubmit: move |evt| {
                                        evt.prevent_default();
                                        let key_val = lms_api_key().trim().to_string();
                                        let inst_val = lms_inst_code().trim().to_string();
                                        let ext_id = lms_ext_id().trim().to_string();
                                        let name = lms_full_name().trim().to_string();
                                        let email = lms_email().trim().to_string();
                                        let role = lms_user_role();
                                        if key_val.is_empty() {
                                            lms_test_result.set(Some((false, "Header X-API-Key wajib diisi untuk otentikasi LMS.".to_string())));
                                            return;
                                        }
                                        if ext_id.is_empty() || name.is_empty() || email.is_empty() {
                                            lms_test_result.set(Some((false, "ID LMS, Nama Lengkap, dan Email pengguna wajib diisi.".to_string())));
                                            return;
                                        }
                                        lms_syncing.set(true);
                                        lms_test_result.set(None);
                                        spawn(async move {
                                            let payload = LmsSyncUsersRequest {
                                                institution_code: inst_val,
                                                users: vec![LmsUserPayload {
                                                    external_lms_id: ext_id,
                                                    full_name: name,
                                                    email,
                                                    role,
                                                }],
                                            };
                                            match Request::post("/api/v1/lms/sync-users")
                                                .header("X-API-Key", &key_val)
                                                .json(&payload)
                                                .unwrap()
                                                .send()
                                                .await
                                            {
                                                Ok(resp) if resp.ok() => {
                                                    match resp.json::<LmsSyncUsersResponse>().await {
                                                        Ok(parsed) => {
                                                            lms_test_result.set(Some((
                                                                true,
                                                                format!(
                                                                    "Berhasil sinkronisasi {} pengguna LMS ke institusi {}.",
                                                                    parsed.synced_count, parsed.institution_code
                                                                ),
                                                            )));
                                                            admin_refresh.set(admin_refresh() + 1);
                                                        }
                                                        Err(_) => {
                                                            lms_test_result.set(Some((true, "Sinkronisasi LMS berhasil.".to_string())));
                                                        }
                                                    }
                                                }
                                                Ok(resp) if resp.status() == 401 => {
                                                    lms_test_result.set(Some((false, "HTTP 401 Unauthorized: X-API-Key tidak valid atau sudah dicabut.".to_string())));
                                                }
                                                Ok(resp) => {
                                                    lms_test_result.set(Some((false, format!("Sinkronisasi gagal (HTTP {}).", resp.status()))));
                                                }
                                                Err(_) => {
                                                    lms_test_result.set(Some((false, "Tidak dapat menghubungi endpoint /api/v1/lms/sync-users.".to_string())));
                                                }
                                            }
                                            lms_syncing.set(false);
                                        });
                                    },
                                    div { class: "flex items-center gap-2 text-teal-800 border-b border-stone-100 pb-3",
                                        h3 { class: "text-sm font-bold text-stone-900", "Sinkronisasi Pengguna LMS (POST /api/v1/lms/sync-users)" }
                                    }

                                    div { class: "space-y-3",
                                        div {
                                            label { class: "block text-xs font-semibold text-stone-700 mb-1", "Header X-API-Key Aktif" }
                                            input {
                                                r#type: "text",
                                                placeholder: "Tempel X-API-Key institusi...",
                                                value: "{lms_api_key}",
                                                oninput: move |e| lms_api_key.set(e.value()),
                                                class: "w-full px-3 py-2 text-xs font-mono bg-stone-50 border border-stone-300 rounded-lg",
                                            }
                                        }

                                        div { class: "grid grid-cols-1 sm:grid-cols-2 gap-3",
                                            div {
                                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Kode Institusi" }
                                                input {
                                                    r#type: "text",
                                                    value: "{lms_inst_code}",
                                                    oninput: move |e| lms_inst_code.set(e.value()),
                                                    class: "w-full px-3 py-2 text-xs font-mono bg-stone-50 border border-stone-300 rounded-lg",
                                                }
                                            }
                                            div {
                                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "External LMS ID" }
                                                input {
                                                    r#type: "text",
                                                    value: "{lms_ext_id}",
                                                    oninput: move |e| lms_ext_id.set(e.value()),
                                                    class: "w-full px-3 py-2 text-xs font-mono bg-stone-50 border border-stone-300 rounded-lg",
                                                }
                                            }
                                        }

                                        div { class: "grid grid-cols-1 sm:grid-cols-2 gap-3",
                                            div {
                                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Nama Lengkap" }
                                                input {
                                                    r#type: "text",
                                                    value: "{lms_full_name}",
                                                    oninput: move |e| lms_full_name.set(e.value()),
                                                    class: "w-full px-3 py-2 text-xs bg-stone-50 border border-stone-300 rounded-lg",
                                                }
                                            }
                                            div {
                                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Email & Peran" }
                                                div { class: "flex gap-2",
                                                    input {
                                                        r#type: "email",
                                                        value: "{lms_email}",
                                                        oninput: move |e| lms_email.set(e.value()),
                                                        class: "flex-1 min-w-0 px-3 py-2 text-xs bg-stone-50 border border-stone-300 rounded-lg",
                                                    }
                                                    select {
                                                        value: "{lms_user_role}",
                                                        onchange: move |e| lms_user_role.set(e.value()),
                                                        class: "px-2 py-2 text-xs bg-white border border-stone-300 rounded-lg",
                                                        option { value: "member", "member" }
                                                        option { value: "librarian", "librarian" }
                                                    }
                                                }
                                            }
                                        }

                                        button {
                                            r#type: "submit",
                                            disabled: lms_syncing(),
                                            class: "w-full py-2.5 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white transition-colors disabled:opacity-50 cursor-pointer",
                                            if lms_syncing() { "Menyinkronkan..." } else { "Kirim Sinkronisasi Pengguna LMS (POST)" }
                                        }

                                        if let Some((ok, msg)) = lms_test_result() {
                                            p {
                                                class: if ok {
                                                    "text-xs p-3 rounded-lg bg-teal-50 border border-teal-200 text-teal-900 font-mono"
                                                } else {
                                                    "text-xs p-3 rounded-lg bg-rose-50 border border-rose-200 text-rose-900 font-mono"
                                                },
                                                "{msg}"
                                            }
                                        }
                                    }
                                }

                                // Real Backend Endpoints Reference
                                div { class: "bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-4",
                                    div { class: "border-b border-stone-100 pb-3",
                                        h3 { class: "text-sm font-bold text-stone-900", "Spesifikasi Endpoint Integrasi Aktif" }
                                    }
                                    div { class: "space-y-3 text-xs text-stone-600",
                                        div { class: "p-3 rounded-xl bg-stone-50 border border-stone-200 space-y-1",
                                            p { class: "font-mono font-bold text-stone-900", "POST /api/v1/lms/sync-users" }
                                            p { "Otentikasi menggunakan header X-API-Key (divalidasi terhadap tabel api_keys). Melakukan upsert data pengguna berdasarkan external_lms_id." }
                                        }
                                        div { class: "p-3 rounded-xl bg-stone-50 border border-stone-200 space-y-1",
                                            p { class: "font-mono font-bold text-stone-900", "GET /embed/book/:id?token=<JWT>" }
                                            p { "Memvalidasi token JWT bertanda tangan HS256 lalu mengarahkan ke pembaca flipbook ringkas /embed/:id untuk disematkan ke Moodle, Canvas, atau Google Classroom." }
                                        }
                                        div { class: "p-3 rounded-xl bg-stone-50 border border-stone-200 space-y-1",
                                            p { class: "font-mono font-bold text-stone-900", "GET /api/books/digital · GET /api/loans" }
                                            p { "Endpoint katalog buku digital dan sirkulasi peminjaman aktif yang terhubung langsung dengan basis data PostgreSQL produksi." }
                                        }
                                    }
                                }
                            }

                            // Flipbook Iframe Embed Generator
                            div { class: "bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-3",
                                h3 { class: "text-sm font-bold text-stone-900", "Generator Iframe Embed Flipbook LMS" }
                                p { class: "text-xs text-stone-500",
                                    "Sematkan buku digital ke LMS institusi (Moodle, Canvas, atau Google Classroom) dalam mode pembaca flipbook tertanam:"
                                }
                                div { class: "grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1",
                                    div {
                                        label { class: "block text-xs font-semibold text-stone-700 mb-1", "Pilih Buku Digital" }
                                        select {
                                            value: "{active_embed_id}",
                                            onchange: move |e| selected_embed_book_id.set(e.value()),
                                            class: "w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg",
                                            if digital_books.is_empty() {
                                                option { value: "", "Belum ada e-book di katalog" }
                                            } else {
                                                for b in &digital_books {
                                                    option { value: "{b.id}", "{b.title} ({b.author})" }
                                                }
                                            }
                                        }
                                    }
                                    div {
                                        label { class: "block text-xs font-semibold text-stone-700 mb-1", "Kode HTML Iframe Siap Pakai" }
                                        input {
                                            r#type: "text",
                                            readonly: true,
                                            value: "{embed_iframe_code}",
                                            class: "w-full px-3 py-2 text-xs font-mono bg-stone-100 text-stone-700 border border-stone-300 rounded-lg select-all",
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ======================= MODAL: TAMBAH E-BOOK MANUAL =======================
            if digital_modal_open() {
                div {
                    class: "fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/40 backdrop-blur-xs",
                    role: "dialog",
                    "aria-modal": "true",
                    div { class: "bg-white border border-stone-200 rounded-2xl shadow-xl w-full max-w-xl max-h-[90vh] overflow-y-auto p-6 space-y-4",
                        div { class: "flex items-center justify-between border-b border-stone-200 pb-3",
                            h3 { class: "text-sm font-bold text-stone-900", "Tambah E-Book Digital Manual" }
                            button {
                                r#type: "button",
                                class: "text-xs font-bold text-stone-500 hover:text-stone-900 cursor-pointer",
                                onclick: move |_| digital_modal_open.set(false),
                                "Tutup"
                            }
                        }

                        form {
                            class: "space-y-3.5",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                let Some(token) = auth_token() else { return; };
                                book_error.set(None);
                                saving_book.set(true);
                                let payload = CreateDigitalBookRequest {
                                    title: book_title(),
                                    author: book_author(),
                                    genre: book_genre(),
                                    isbn: {
                                        let s = book_isbn().trim().to_string();
                                        if s.is_empty() { None } else { Some(s) }
                                    },
                                    synopsis: Some(book_synopsis()),
                                    cover_url: Some(book_cover_url()),
                                    pdf_url: Some(book_pdf_url()),
                                    total_pages: Some(book_pages().max(1)),
                                    published_year: Some(book_year().clamp(1900, 2100)),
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
                                            book_isbn.set(String::new());
                                            book_pdf_url.set(String::new());
                                            book_cover_url.set(String::new());
                                            book_synopsis.set(String::new());
                                            digital_modal_open.set(false);
                                            catalog_notice.set(Some("E-Book digital berhasil ditambahkan ke katalog.".to_string()));
                                            admin_refresh.set(admin_refresh() + 1);
                                        }
                                        Ok(r) => {
                                            let msg = r
                                                .json::<serde_json::Value>()
                                                .await
                                                .ok()
                                                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                                                .unwrap_or_else(|| "Gagal menambahkan buku digital.".to_string());
                                            book_error.set(Some(msg));
                                        }
                                        Err(_) => book_error.set(Some("Gagal menghubungi server.".to_string())),
                                    }
                                    saving_book.set(false);
                                });
                            },
                            div { class: "grid grid-cols-1 sm:grid-cols-2 gap-3",
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Judul Buku *" }
                                    input {
                                        r#type: "text",
                                        required: true,
                                        placeholder: "Contoh: Dasar-Dasar Logika Pemrograman",
                                        class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                        value: "{book_title}",
                                        oninput: move |e| book_title.set(e.value()),
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Penulis *" }
                                    input {
                                        r#type: "text",
                                        required: true,
                                        placeholder: "Nama penulis atau penyusun",
                                        class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                        value: "{book_author}",
                                        oninput: move |e| book_author.set(e.value()),
                                    }
                                }
                            }

                            div { class: "grid grid-cols-1 sm:grid-cols-3 gap-3",
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Kategori / Genre" }
                                    select {
                                        value: "{book_genre}",
                                        onchange: move |e| book_genre.set(e.value()),
                                        class: "w-full px-2.5 py-2 text-xs border border-stone-300 rounded-lg bg-white",
                                        option { value: "Teknologi", "Teknologi" }
                                        option { value: "Sains", "Sains" }
                                        option { value: "Sejarah", "Sejarah" }
                                        option { value: "Fiksi", "Fiksi" }
                                        option { value: "Sastra", "Sastra" }
                                        option { value: "Arsitektur", "Arsitektur" }
                                        option { value: "Referensi", "Referensi" }
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Tahun Terbit" }
                                    input {
                                        r#type: "number",
                                        value: "{book_year}",
                                        oninput: move |e| if let Ok(v) = e.value().parse::<i32>() { book_year.set(v); },
                                        class: "w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Jumlah Halaman" }
                                    input {
                                        r#type: "number",
                                        min: "1",
                                        value: "{book_pages}",
                                        oninput: move |e| if let Ok(v) = e.value().parse::<i32>() { book_pages.set(v); },
                                        class: "w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                    }
                                }
                            }

                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "ISBN (Opsional)" }
                                input {
                                    r#type: "text",
                                    placeholder: "978-602-...",
                                    value: "{book_isbn}",
                                    oninput: move |e| book_isbn.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                }
                            }

                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Tautan Dokumen PDF (Opsional)" }
                                input {
                                    r#type: "url",
                                    placeholder: "https://domain.com/buku.pdf",
                                    value: "{book_pdf_url}",
                                    oninput: move |e| book_pdf_url.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                }
                            }

                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Tautan Gambar Sampul (Cover URL)" }
                                input {
                                    r#type: "url",
                                    placeholder: "https://domain.com/cover.png",
                                    value: "{book_cover_url}",
                                    oninput: move |e| book_cover_url.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                }
                            }

                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Sinopsis Ringkas" }
                                textarea {
                                    rows: "3",
                                    placeholder: "Ringkasan isi e-book untuk pembaca...",
                                    value: "{book_synopsis}",
                                    oninput: move |e| book_synopsis.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                }
                            }

                            if let Some(err) = book_error() {
                                p { class: "text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5", "{err}" }
                            }

                            div { class: "flex items-center justify-end gap-2.5 pt-2",
                                button {
                                    r#type: "button",
                                    onclick: move |_| digital_modal_open.set(false),
                                    class: "px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer",
                                    "Batal"
                                }
                                button {
                                    r#type: "submit",
                                    disabled: saving_book(),
                                    class: "px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer",
                                    if saving_book() { "Menyimpan..." } else { "Simpan E-Book" }
                                }
                            }
                        }
                    }
                }
            }

            // ======================= MODAL: TAMBAH BUKU FISIK =======================
            if physical_modal_open() {
                div {
                    class: "fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/40 backdrop-blur-xs",
                    role: "dialog",
                    "aria-modal": "true",
                    div { class: "bg-white border border-stone-200 rounded-2xl shadow-xl w-full max-w-md p-6 space-y-4",
                        div { class: "flex items-center justify-between border-b border-stone-200 pb-3",
                            h3 { class: "text-sm font-bold text-stone-900", "Tambah Buku Fisik Baru" }
                            button {
                                r#type: "button",
                                class: "text-xs font-bold text-stone-500 hover:text-stone-900 cursor-pointer",
                                onclick: move |_| physical_modal_open.set(false),
                                "Tutup"
                            }
                        }

                        form {
                            class: "space-y-3.5",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                phys_error.set(None);
                                let Some(token) = auth_token() else {
                                    phys_error.set(Some("Sesi petugas tidak ditemukan. Silakan masuk ulang.".to_string()));
                                    return;
                                };
                                phys_submitting.set(true);
                                let payload = CreatePhysicalBookRequest {
                                    title: phys_title(),
                                    author: phys_author(),
                                    genre: phys_genre(),
                                    isbn: phys_isbn(),
                                    shelf_code: phys_shelf().trim().to_uppercase(),
                                    total_copies: phys_copies().max(1),
                                };
                                spawn(async move {
                                    match Request::post("/api/books/physical")
                                        .header("Authorization", &format!("Bearer {}", token))
                                        .json(&payload)
                                        .unwrap()
                                        .send()
                                        .await
                                    {
                                        Ok(r) if r.ok() => {
                                            phys_title.set(String::new());
                                            phys_author.set(String::new());
                                            phys_isbn.set(String::new());
                                            physical_modal_open.set(false);
                                            admin_refresh.set(admin_refresh() + 1);
                                        }
                                        Ok(r) => {
                                            let msg = r
                                                .json::<serde_json::Value>()
                                                .await
                                                .ok()
                                                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                                                .unwrap_or_else(|| "Gagal menambahkan buku fisik (cek ISBN unik).".to_string());
                                            phys_error.set(Some(msg));
                                        }
                                        Err(_) => phys_error.set(Some("Gagal menghubungi server.".to_string())),
                                    }
                                    phys_submitting.set(false);
                                });
                            },
                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Judul Buku *" }
                                input {
                                    r#type: "text",
                                    required: true,
                                    placeholder: "Judul buku fisik",
                                    value: "{phys_title}",
                                    oninput: move |e| phys_title.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                }
                            }
                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Penulis *" }
                                input {
                                    r#type: "text",
                                    required: true,
                                    placeholder: "Nama penulis",
                                    value: "{phys_author}",
                                    oninput: move |e| phys_author.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                }
                            }
                            div { class: "grid grid-cols-2 gap-3",
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Kode Rak *" }
                                    input {
                                        r#type: "text",
                                        required: true,
                                        placeholder: "RAK-TEK-01",
                                        value: "{phys_shelf}",
                                        oninput: move |e| phys_shelf.set(e.value()),
                                        class: "w-full px-3 py-2 text-xs font-mono uppercase border border-stone-300 rounded-lg",
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "ISBN *" }
                                    input {
                                        r#type: "text",
                                        required: true,
                                        placeholder: "978-...",
                                        value: "{phys_isbn}",
                                        oninput: move |e| phys_isbn.set(e.value()),
                                        class: "w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                    }
                                }
                            }
                            div { class: "grid grid-cols-2 gap-3",
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Genre" }
                                    select {
                                        value: "{phys_genre}",
                                        onchange: move |e| phys_genre.set(e.value()),
                                        class: "w-full px-2.5 py-2 text-xs bg-white border border-stone-300 rounded-lg",
                                        option { value: "Referensi", "Referensi" }
                                        option { value: "Teknologi", "Teknologi" }
                                        option { value: "Sains", "Sains" }
                                        option { value: "Sejarah", "Sejarah" }
                                        option { value: "Sastra", "Sastra" }
                                    }
                                }
                                div {
                                    label { class: "block text-xs font-semibold text-stone-700 mb-1", "Total Eksemplar" }
                                    input {
                                        r#type: "number",
                                        min: "1",
                                        max: "100",
                                        value: "{phys_copies}",
                                        oninput: move |e| if let Ok(v) = e.value().parse::<i32>() { phys_copies.set(v); },
                                        class: "w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg",
                                    }
                                }
                            }

                            if let Some(err) = phys_error() {
                                p { class: "text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5", "{err}" }
                            }

                            div { class: "flex items-center justify-end gap-2.5 pt-2",
                                button {
                                    r#type: "button",
                                    onclick: move |_| physical_modal_open.set(false),
                                    class: "px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer",
                                    "Batal"
                                }
                                button {
                                    r#type: "submit",
                                    disabled: phys_submitting(),
                                    class: "px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer",
                                    if phys_submitting() { "Menyimpan..." } else { "Simpan Data Fisik" }
                                }
                            }
                        }
                    }
                }
            }

            // ======================= MODAL: DAFTARKAN ANGGOTA =======================
            if user_modal_open() {
                div {
                    class: "fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/40 backdrop-blur-xs",
                    role: "dialog",
                    "aria-modal": "true",
                    div { class: "bg-white border border-stone-200 rounded-2xl shadow-xl w-full max-w-md p-6 space-y-4",
                        div { class: "flex items-center justify-between border-b border-stone-200 pb-3",
                            h3 { class: "text-sm font-bold text-stone-900", "Daftarkan Anggota Baru" }
                            button {
                                r#type: "button",
                                class: "text-xs font-bold text-stone-500 hover:text-stone-900 cursor-pointer",
                                onclick: move |_| user_modal_open.set(false),
                                "Tutup"
                            }
                        }

                        form {
                            class: "space-y-3.5",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                member_error.set(None);
                                let Some(token) = auth_token() else {
                                    member_error.set(Some("Sesi petugas tidak ditemukan. Silakan masuk ulang.".to_string()));
                                    return;
                                };
                                member_submitting.set(true);
                                let payload = CreateUserRequest {
                                    full_name: member_name(),
                                    email: member_email(),
                                    role: Some(member_role()),
                                };
                                spawn(async move {
                                    match Request::post("/api/users")
                                        .header("Authorization", &format!("Bearer {}", token))
                                        .json(&payload)
                                        .unwrap()
                                        .send()
                                        .await
                                    {
                                        Ok(r) if r.ok() => {
                                            member_name.set(String::new());
                                            member_email.set(String::new());
                                            user_modal_open.set(false);
                                            admin_refresh.set(admin_refresh() + 1);
                                        }
                                        Ok(r) => {
                                            let msg = r
                                                .json::<serde_json::Value>()
                                                .await
                                                .ok()
                                                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                                                .unwrap_or_else(|| "Email sudah terdaftar atau tidak valid.".to_string());
                                            member_error.set(Some(msg));
                                        }
                                        Err(_) => member_error.set(Some("Gagal menghubungi server.".to_string())),
                                    }
                                    member_submitting.set(false);
                                });
                            },
                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Nama Lengkap *" }
                                input {
                                    r#type: "text",
                                    required: true,
                                    placeholder: "Contoh: Muhammad Farhan",
                                    value: "{member_name}",
                                    oninput: move |e| member_name.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                }
                            }
                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Alamat Email *" }
                                input {
                                    r#type: "email",
                                    required: true,
                                    placeholder: "farhan@sekolah.sch.id",
                                    value: "{member_email}",
                                    oninput: move |e| member_email.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg",
                                }
                            }
                            div {
                                label { class: "block text-xs font-semibold text-stone-700 mb-1", "Peran Anggota" }
                                select {
                                    value: "{member_role}",
                                    onchange: move |e| member_role.set(e.value()),
                                    class: "w-full px-3 py-2 text-xs bg-white border border-stone-300 rounded-lg",
                                    option { value: "member", "Anggota (Siswa / Mahasiswa / Guru)" }
                                    option { value: "librarian", "Pustakawan" }
                                }
                            }

                            if let Some(err) = member_error() {
                                p { class: "text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5", "{err}" }
                            }

                            div { class: "flex items-center justify-end gap-2.5 pt-2",
                                button {
                                    r#type: "button",
                                    onclick: move |_| user_modal_open.set(false),
                                    class: "px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer",
                                    "Batal"
                                }
                                button {
                                    r#type: "submit",
                                    disabled: member_submitting(),
                                    class: "px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer",
                                    if member_submitting() { "Mendaftarkan..." } else { "Daftarkan Anggota" }
                                }
                            }
                        }
                    }
                }
            }

            // ======================= MODAL: RESET SELURUH DATA (DOUBLE PASSWORD) =======================
            if reset_modal_open() {
                div {
                    class: "fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/60 backdrop-blur-xs",
                    "data-testid": "reset-system-modal",
                    role: "dialog",
                    "aria-modal": "true",
                    div { class: "bg-white border border-rose-200 rounded-2xl shadow-2xl w-full max-w-md p-6 space-y-4",
                        div { class: "flex items-center justify-between border-b border-rose-100 pb-3",
                            div {
                                h3 { class: "text-sm font-bold text-rose-950", "Reset Seluruh Data Sistem" }
                                p { class: "text-[11px] text-rose-700",
                                    "Tindakan permanen · Hanya akun Super Admin yang dipertahankan"
                                }
                            }
                            button {
                                r#type: "button",
                                class: "text-xs font-bold text-stone-500 hover:text-stone-900 cursor-pointer",
                                onclick: move |_| reset_modal_open.set(false),
                                "Tutup"
                            }
                        }

                        p { class: "text-xs text-stone-700 leading-relaxed",
                            "Seluruh buku digital, buku fisik, peminjaman, reservasi, anggota, dan log aktivitas akan dihapus permanen. Masukkan password Admin dua kali secara berurutan untuk konfirmasi."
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
                                            admin_refresh.set(admin_refresh() + 1);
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
                                    if resetting() { "Mereset..." } else { "Konfirmasi & Reset Data" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
