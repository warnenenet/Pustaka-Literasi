use crate::app::Route;
use crate::components::navbar::PublicNavbar;
use dioxus::prelude::*;
use gloo_net::http::Request;
use shared::{LoanRecord, PhysicalBook, ReservationRecord};

#[component]
pub fn LoansDashboard() -> Element {
    let loans_res = use_resource(move || async move {
        Request::get("/api/loans")
            .send()
            .await
            .ok()?
            .json::<Vec<LoanRecord>>()
            .await
            .ok()
    });

    let physical_res = use_resource(move || async move {
        Request::get("/api/books/physical")
            .send()
            .await
            .ok()?
            .json::<Vec<PhysicalBook>>()
            .await
            .ok()
    });

    let reservations_res = use_resource(move || async move {
        Request::get("/api/reservations")
            .send()
            .await
            .ok()?
            .json::<Vec<ReservationRecord>>()
            .await
            .ok()
    });

    let physical_books = physical_res.read().clone().flatten().unwrap_or_default();
    let loans = loans_res.read().clone().flatten().unwrap_or_default();
    let reservations = reservations_res.read().clone().flatten().unwrap_or_default();

    rsx! {
        div { class: "min-h-screen w-full max-w-none mx-0 px-0 overflow-x-hidden bg-gradient-to-br from-slate-50 via-cyan-50/40 to-teal-50/30 text-slate-900 flex flex-col",
            PublicNavbar {
                active_tab: "loans".to_string(),
                wood_theme: false,
                show_search: false,
            }

            main { class: "w-full max-w-none mx-0 px-2 sm:px-4 py-6 space-y-6 flex-1",
                section { class: "bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs flex flex-wrap items-center justify-between gap-3",
                    div {
                        h1 { class: "text-base sm:text-lg font-bold text-slate-900",
                            "Peminjaman & Reservasi Buku Fisik"
                        }
                        p { class: "text-xs text-slate-600 mt-0.5",
                            "Pantau ketersediaan eksemplar fisik, daftar peminjaman aktif, dan antrean reservasi perpustakaan."
                        }
                    }
                    Link {
                        to: Route::Admin {},
                        class: "px-4 py-2 text-xs font-semibold rounded-lg bg-[#2A1809] text-amber-50 hover:bg-[#1B0F05] cursor-pointer",
                        "Masuk Petugas untuk Catat Peminjaman"
                    }
                }

                div { class: "grid grid-cols-1 lg:grid-cols-3 gap-4 sm:gap-6",
                    section { class: "bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs",
                        h2 { class: "text-sm font-bold text-slate-900 mb-3",
                            "Ketersediaan Buku Fisik ({physical_books.len()})"
                        }
                        if physical_books.is_empty() {
                            p { class: "text-xs text-slate-500", "Belum ada inventaris buku fisik tercatat." }
                        } else {
                            ul { class: "divide-y divide-slate-100 text-xs",
                                for book in physical_books {
                                    li { key: "{book.id}", class: "py-2.5 flex items-center justify-between gap-2",
                                        div { class: "min-w-0",
                                            p { class: "font-semibold text-slate-900 truncate", "{book.title}" }
                                            p { class: "text-slate-500 truncate", "{book.author} · Rak {book.shelf_code}" }
                                        }
                                        span { class: "font-mono font-semibold text-teal-800 shrink-0 tabular-nums",
                                            "{book.available_copies}/{book.total_copies}"
                                        }
                                    }
                                }
                            }
                        }
                    }

                    section { class: "lg:col-span-2 space-y-6",
                        div { class: "bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs overflow-x-auto",
                            h2 { class: "text-sm font-bold text-slate-900 mb-3",
                                "Daftar Peminjaman ({loans.len()})"
                            }
                            if loans.is_empty() {
                                p { class: "text-xs text-slate-500", "Belum ada transaksi peminjaman aktif." }
                            } else {
                                table { class: "w-full text-left text-xs",
                                    thead { class: "border-b border-slate-200 text-slate-500",
                                        tr {
                                            th { class: "py-2 pr-4", "Peminjam" }
                                            th { class: "py-2 pr-4", "Judul Buku" }
                                            th { class: "py-2 pr-4", "Jatuh Tempo" }
                                            th { class: "py-2", "Status" }
                                        }
                                    }
                                    tbody { class: "divide-y divide-slate-100",
                                        for loan in loans {
                                            tr { key: "{loan.id}",
                                                td { class: "py-2.5 pr-4 font-medium", "{loan.user_name}" }
                                                td { class: "py-2.5 pr-4", "{loan.book_title}" }
                                                td { class: "py-2.5 pr-4 font-mono tabular-nums", "{loan.due_date}" }
                                                td { class: "py-2.5 font-mono", "{loan.status}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs",
                            h2 { class: "text-sm font-bold text-slate-900 mb-3",
                                "Antrean Reservasi Buku Fisik ({reservations.len()})"
                            }
                            if reservations.is_empty() {
                                p { class: "text-xs text-slate-500", "Tidak ada antrean reservasi saat ini." }
                            } else {
                                ul { class: "divide-y divide-slate-100 text-xs",
                                    for res in reservations {
                                        li { key: "{res.id}", class: "py-2.5 flex items-center justify-between gap-2",
                                            span { class: "font-medium text-slate-800", "{res.book_title} — {res.user_name}" }
                                            span { class: "font-mono text-slate-500", "{res.status}" }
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
