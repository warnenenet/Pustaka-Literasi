use crate::app::Route;
use crate::components::logo::PustakaLogo;
use dioxus::prelude::*;
use gloo_net::http::Request;
use shared::{CreateLoanRequest, LibraryUser, LoanRecord, PhysicalBook, ReservationRecord};
use uuid::Uuid;

#[component]
pub fn LoansDashboard() -> Element {
    let mut drawer_open = use_signal(|| false);
    let mut selected_user_id = use_signal(String::new);
    let mut selected_book_id = use_signal(String::new);
    let mut duration_days = use_signal(|| 7_i64);
    let mut refresh_tick = use_signal(|| 0_u32);
    let mut loan_feedback = use_signal(|| None::<String>);

    let loans_res = use_resource(move || {
        let _ = refresh_tick();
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

    let physical_res = use_resource(move || {
        let _ = refresh_tick();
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

    let users_res = use_resource(move || {
        let _ = refresh_tick();
        async move {
            Request::get("/api/users")
                .send()
                .await
                .ok()?
                .json::<Vec<LibraryUser>>()
                .await
                .ok()
        }
    });

    let reservations_res = use_resource(move || {
        let _ = refresh_tick();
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

    rsx! {
        div { class: "min-h-screen bg-gradient-to-br from-slate-50 via-cyan-50/40 to-teal-50/30 text-slate-900",
            header { class: "border-b border-slate-200/80 bg-white/80 backdrop-blur-md px-6 py-4 flex items-center justify-between gap-8",
                Link { to: Route::Bookshelf {}, class: "inline-flex items-center gap-2.5 text-lg font-bold tracking-tight text-slate-900 whitespace-nowrap shrink-0",
                    PustakaLogo { light_mode: true }
                    span { "Pustaka Literasi" }
                }
                nav { class: "hidden md:flex items-center gap-6 text-sm font-medium text-slate-600",
                    Link { to: Route::Bookshelf {}, class: "hover:text-slate-900 whitespace-nowrap shrink-0", "Rak Digital" }
                    Link { to: Route::Loans {}, class: "text-teal-700 font-semibold whitespace-nowrap shrink-0", "Peminjaman & Reservasi" }
                    Link { to: Route::Admin {}, class: "hover:text-slate-900 whitespace-nowrap shrink-0", "Dashboard Admin" }
                }
                button {
                    r#type: "button",
                    class: "px-4 py-2 text-xs font-semibold rounded-lg bg-slate-900 text-white hover:bg-slate-800 whitespace-nowrap shrink-0 cursor-pointer",
                    onclick: move |_| drawer_open.set(!drawer_open()),
                    "Menu Cepat"
                }
            }

            main { class: "max-w-7xl mx-auto px-6 py-8 grid grid-cols-1 lg:grid-cols-3 gap-8",
                section { class: "bg-white/85 backdrop-blur-md border border-cyan-100 rounded-xl p-6 shadow-sm",
                    h2 { class: "text-base font-bold text-slate-900 mb-4", "Catat Peminjaman Baru" }
                    form {
                        class: "space-y-4",
                        onsubmit: move |evt| {
                            evt.prevent_default();
                            loan_feedback.set(None);
                            if let (Ok(user_id), Ok(book_physical_id)) = (
                                Uuid::parse_str(&selected_user_id()),
                                Uuid::parse_str(&selected_book_id()),
                            ) {
                                let days = duration_days();
                                spawn(async move {
                                    let payload = CreateLoanRequest {
                                        user_id,
                                        book_physical_id,
                                        duration_days: days,
                                    };
                                    match Request::post("/api/loans").json(&payload).unwrap().send().await {
                                        Ok(resp) if resp.ok() => {
                                            loan_feedback.set(Some("Peminjaman berhasil dicatat.".to_string()));
                                            refresh_tick.set(refresh_tick() + 1);
                                        }
                                        Ok(_) => {
                                            loan_feedback.set(Some("Gagal mencatat peminjaman (stok habis atau data tidak valid).".to_string()));
                                        }
                                        Err(_) => {
                                            loan_feedback.set(Some("Tidak dapat terhubung ke server.".to_string()));
                                        }
                                    }
                                });
                            } else {
                                loan_feedback.set(Some("Pilih anggota dan buku fisik terlebih dahulu.".to_string()));
                            }
                        },
                        div {
                            label { class: "block text-xs font-medium text-slate-600 mb-1", "Anggota Peminjam" }
                            select {
                                class: "w-full px-3 py-2 text-xs border border-slate-200 rounded-lg",
                                value: "{selected_user_id}",
                                onchange: move |e| selected_user_id.set(e.value()),
                                option { value: "", "Pilih anggota..." }
                                if let Some(Some(users)) = &*users_res.read() {
                                    for user in users {
                                        option { value: "{user.id}", "{user.full_name} ({user.email})" }
                                    }
                                }
                            }
                        }
                        div {
                            label { class: "block text-xs font-medium text-slate-600 mb-1", "Buku Fisik" }
                            select {
                                class: "w-full px-3 py-2 text-xs border border-slate-200 rounded-lg",
                                value: "{selected_book_id}",
                                onchange: move |e| selected_book_id.set(e.value()),
                                option { value: "", "Pilih buku fisik..." }
                                if let Some(Some(books)) = &*physical_res.read() {
                                    for book in books {
                                        option { value: "{book.id}", "{book.title} ({book.available_copies}/{book.total_copies})" }
                                    }
                                }
                            }
                        }
                        div {
                            label { class: "block text-xs font-medium text-slate-600 mb-1", "Durasi (Hari)" }
                            input {
                                r#type: "number",
                                class: "w-full px-3 py-2 text-xs font-mono border border-slate-200 rounded-lg",
                                value: "{duration_days}",
                                oninput: move |e| {
                                    if let Ok(v) = e.value().parse::<i64>() {
                                        duration_days.set(v);
                                    }
                                },
                            }
                        }
                        if let Some(msg) = loan_feedback() {
                            p { class: "text-xs text-slate-700 bg-slate-100 border border-slate-200 rounded-lg p-2.5", "{msg}" }
                        }
                        button {
                            r#type: "submit",
                            class: "w-full py-2.5 px-4 text-xs font-semibold rounded-lg bg-teal-600 text-white hover:bg-teal-700 cursor-pointer",
                            "Simpan Peminjaman"
                        }
                    }
                }

                section { class: "lg:col-span-2 space-y-6",
                    div { class: "bg-white/85 backdrop-blur-md border border-cyan-100 rounded-xl p-6 shadow-sm overflow-x-auto",
                        h2 { class: "text-base font-bold text-slate-900 mb-4", "Daftar Peminjaman" }
                        table { class: "w-full text-left text-xs",
                            thead { class: "border-b border-slate-200 text-slate-500",
                                tr {
                                    th { class: "py-2 pr-4", "Peminjam" }
                                    th { class: "py-2 pr-4", "Judul Buku" }
                                    th { class: "py-2 pr-4", "Jatuh Tempo" }
                                    th { class: "py-2 pr-4", "Status" }
                                    th { class: "py-2 text-right", "Aksi" }
                                }
                            }
                            tbody { class: "divide-y divide-slate-100",
                                if let Some(Some(loans)) = &*loans_res.read() {
                                    for loan in loans {
                                        {
                                            let loan_id = loan.id;
                                            let is_unreturned = loan.returned_at.is_none();
                                            rsx! {
                                                tr { key: "{loan.id}",
                                                    td { class: "py-3 pr-4 font-medium", "{loan.user_name}" }
                                                    td { class: "py-3 pr-4", "{loan.book_title}" }
                                                    td { class: "py-3 pr-4 font-mono tabular-nums", "{loan.due_date}" }
                                                    td { class: "py-3 pr-4", "{loan.status}" }
                                                    td { class: "py-3 text-right",
                                                        if is_unreturned {
                                                            button {
                                                                class: "px-3 py-1 text-xs font-semibold bg-slate-900 text-white rounded-md",
                                                                onclick: move |_| {
                                                                    spawn(async move {
                                                                        let _ = Request::post(&format!("/api/loans/{}/return", loan_id))
                                                                            .send()
                                                                            .await;
                                                                        refresh_tick.set(refresh_tick() + 1);
                                                                    });
                                                                },
                                                                "Kembalikan"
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

                    div { class: "bg-white/85 backdrop-blur-md border border-cyan-100 rounded-xl p-6 shadow-sm",
                        h2 { class: "text-base font-bold text-slate-900 mb-4", "Antrean Reservasi Buku Fisik" }
                        if let Some(Some(reservations)) = &*reservations_res.read() {
                            ul { class: "divide-y divide-slate-100 text-xs",
                                for res in reservations {
                                    li { key: "{res.id}", class: "py-2.5 flex items-center justify-between",
                                        span { class: "font-medium", "{res.book_title} — {res.user_name}" }
                                        span { class: "font-mono text-slate-500", "{res.status}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Drawer slide-in/out pojok kanan atas
            if drawer_open() {
                aside {
                    class: "fixed top-0 right-0 h-full w-80 bg-white/95 backdrop-blur-xl border-l border-cyan-100 shadow-2xl p-6 z-50",
                    div { class: "flex items-center justify-between mb-6",
                        h3 { class: "text-sm font-bold text-slate-900", "Navigasi Cepat" }
                        button {
                            r#type: "button",
                            class: "text-xs text-slate-500 hover:text-slate-900 cursor-pointer",
                            onclick: move |_| drawer_open.set(false),
                            "Tutup"
                        }
                    }
                    nav { class: "space-y-3 text-sm",
                        Link { to: Route::Bookshelf {}, class: "block py-2 px-3 rounded-lg hover:bg-slate-100", "Perpustakaan Digital" }
                        Link { to: Route::Loans {}, class: "block py-2 px-3 rounded-lg bg-teal-50 text-teal-800 font-semibold", "Pencatatan Peminjaman" }
                        Link { to: Route::Admin {}, class: "block py-2 px-3 rounded-lg hover:bg-slate-100", "Dashboard Super Admin" }
                    }
                }
            }
        }
    }
}
