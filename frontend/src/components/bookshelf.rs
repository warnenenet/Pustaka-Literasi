use crate::app::Route;
use dioxus::prelude::*;
use gloo_net::http::Request;
use shared::DigitalBook;
use uuid::Uuid;

#[component]
pub fn BookshelfView() -> Element {
    let mut selected_genre = use_signal(|| "Semua".to_string());
    let mut sort_order = use_signal(|| "az".to_string());
    let mut page = use_signal(|| 1_i64);
    let mut scrape_url = use_signal(String::new);
    let mut drawer_open = use_signal(|| false);

    // Auto-Showcase & Manual Hover State
    let mut auto_showcase_id = use_signal(|| None::<Uuid>);
    let mut hovered_book_id = use_signal(|| None::<Uuid>);
    let mut is_manual_hover = use_signal(|| false);

    let books_resource = use_resource(move || {
        let genre = selected_genre();
        let sort = sort_order();
        let current_page = page();
        async move {
            let url = format!(
                "/api/books/digital?genre={}&sort={}&page={}&per_page=8",
                genre, sort, current_page
            );
            Request::get(&url)
                .send()
                .await
                .ok()?
                .json::<Vec<DigitalBook>>()
                .await
                .ok()
        }
    });

    // Auto-Showcase Interval 5 Detik:
    // Memicu satu buku terbuka secara otomatis setiap 5 detik bergantian.
    // Jika pengguna melakukan hover manual, timer otomatis dihentikan sementara.
    let _showcase_task = use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(5000).await;
            if !is_manual_hover() {
                let next_id = {
                    let guard = books_resource.read_unchecked();
                    if let Some(Some(books)) = &*guard {
                        if !books.is_empty() {
                            let next_idx = match auto_showcase_id() {
                                Some(curr_id) => {
                                    let curr_idx =
                                        books.iter().position(|b| b.id == curr_id).unwrap_or(0);
                                    (curr_idx + 1) % books.len()
                                }
                                None => 0,
                            };
                            Some(books[next_idx].id)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(id) = next_id {
                    auto_showcase_id.set(Some(id));
                }
            }
        }
    });

    let genres = ["Semua", "Teknologi", "Sejarah", "Sains", "Arsitektur", "Sastra"];

    rsx! {
        div { class: "min-h-screen bg-[#F6F5F1] text-stone-900 font-sans",
            header { class: "border-b border-stone-200 bg-white/90 backdrop-blur px-6 py-4 flex items-center justify-between gap-8 sticky top-0 z-40 shadow-xs",
                Link { to: Route::Bookshelf {}, class: "text-lg font-bold tracking-tight text-stone-900 whitespace-nowrap shrink-0",
                    "Pustaka Literasi"
                }
                nav { class: "hidden md:flex items-center gap-6 text-sm font-medium text-stone-600",
                    Link { to: Route::Bookshelf {}, class: "text-stone-900 whitespace-nowrap shrink-0 font-semibold", "Rak Digital" }
                    Link { to: Route::Loans {}, class: "hover:text-stone-900 whitespace-nowrap shrink-0", "Peminjaman & Reservasi" }
                }
                button {
                    class: "px-4 py-2 text-xs font-semibold rounded-lg bg-stone-900 text-white hover:bg-stone-800 whitespace-nowrap shrink-0 cursor-pointer shadow-xs",
                    onclick: move |_| drawer_open.set(!drawer_open()),
                    "Menu & LMS"
                }
            }

            main { class: "max-w-7xl mx-auto px-6 py-8",
                div { class: "flex flex-wrap items-center justify-between gap-4 mb-8",
                    div { class: "flex flex-wrap items-center gap-1 p-1 bg-stone-200/70 rounded-lg",
                        for genre in genres {
                            button {
                                class: if selected_genre() == genre { "px-3 py-1.5 text-xs font-semibold rounded-md bg-white text-stone-900 shadow-sm" } else { "px-3 py-1.5 text-xs font-medium text-stone-600 hover:text-stone-900" },
                                onclick: move |_| {
                                    selected_genre.set(genre.to_string());
                                    page.set(1);
                                },
                                "{genre}"
                            }
                        }
                    }

                    div { class: "flex items-center gap-3",
                        select {
                            class: "px-3 py-2 text-xs font-medium bg-white border border-stone-200 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-400",
                            value: "{sort_order}",
                            onchange: move |evt| sort_order.set(evt.value()),
                            option { value: "az", "Urutan A - Z" }
                            option { value: "za", "Urutan Z - A" }
                        }
                    }
                }

                // Rak buku kayu dengan animasi 3D buku terbuka elegan (duration-1000 + cubic-bezier)
                div { class: "rounded-2xl bg-gradient-to-b from-[#6E472B] via-[#54351F] to-[#3B2313] p-6 sm:p-8 shadow-2xl border border-[#3B2313]/80",
                    match &*books_resource.read() {
                        Some(Some(books)) if !books.is_empty() => rsx! {
                            div { class: "grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-8 pb-8 border-b-[14px] border-[#2E1A0F] shadow-[inset_0_-8px_16px_rgba(0,0,0,0.45)]",
                                for book in books {
                                    {
                                        let book_id = book.id;
                                        let is_open = hovered_book_id() == Some(book_id) || (!is_manual_hover() && auto_showcase_id() == Some(book_id));

                                        rsx! {
                                            div {
                                                key: "{book.id}",
                                                class: "relative w-full max-w-[210px] mx-auto select-none",
                                                onmouseenter: move |_| {
                                                    is_manual_hover.set(true);
                                                    hovered_book_id.set(Some(book_id));
                                                },
                                                onmouseleave: move |_| {
                                                    is_manual_hover.set(false);
                                                    hovered_book_id.set(None);
                                                },
                                                Link {
                                                    to: Route::BookDetail { id: book.id },
                                                    class: "block w-full focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-200 rounded-r-md cursor-pointer",
                                                    style: "perspective: 1000px;",
                                                    div {
                                                        class: format!(
                                                            "relative aspect-[3/4] w-full transition-transform duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)] [transform-style:preserve-3d] {}",
                                                            if is_open { "translate-x-[22%] -translate-y-1.5 scale-[0.98] z-30" } else { "translate-x-0 translate-y-0 scale-100 z-10" }
                                                        ),

                                                        // Lapisan Dasar: Halaman Kanan & Isi Dalam Buku
                                                        div {
                                                            class: "absolute inset-0 rounded-r-md rounded-l-[3px] bg-[#FAF5E8] shadow-[8px_14px_22px_-4px_rgba(44,22,6,0.46)] border-r-[3px] border-stone-300 p-3.5 flex flex-col justify-between overflow-hidden [transform:translateZ(0px)]",
                                                            div {
                                                                class: format!(
                                                                    "w-full h-full flex flex-col justify-between transition-opacity duration-500 {}",
                                                                    if is_open { "opacity-100" } else { "opacity-0" }
                                                                ),
                                                                // Lipatan bayangan engsel spine
                                                                div { class: "pointer-events-none absolute inset-y-0 left-0 w-4 bg-gradient-to-r from-stone-800/20 via-stone-500/5 to-transparent" }
                                                                div { class: "pointer-events-none absolute inset-y-1 right-0 w-1.5 bg-gradient-to-l from-stone-400/30 to-transparent" }

                                                                div { class: "relative z-10 pl-2 flex items-center justify-between text-[9px] font-mono text-stone-500",
                                                                    span { class: "font-semibold text-[#8C4A19] truncate", "{book.genre}" }
                                                                    span { "{book.published_year}" }
                                                                }

                                                                div { class: "relative z-10 pl-2 my-auto space-y-1.5",
                                                                    h4 { class: "font-serif text-xs font-bold text-stone-900 leading-snug line-clamp-2", "{book.title}" }
                                                                    p { class: "text-[10px] font-medium text-stone-600 truncate", "{book.author}" }
                                                                    div { class: "pt-1 border-t border-stone-200/80",
                                                                        p { class: "text-[9.5px] leading-relaxed text-stone-700 line-clamp-4", "{book.synopsis}" }
                                                                    }
                                                                }

                                                                div { class: "relative z-10 pl-2 pt-1 border-t border-stone-200/80 flex items-center justify-between text-[9.5px] font-semibold text-[#8C4A19]",
                                                                    span { "Buka Buku" }
                                                                    span { class: "tabular-nums text-stone-500", "{book.total_pages} hlm" }
                                                                }
                                                            }
                                                        }

                                                        // Middle Fanning Leaf: Efek halaman kertas yang mengembang saat buku dibuka
                                                        div {
                                                            class: format!(
                                                                "pointer-events-none absolute inset-y-[2px] left-[2px] right-[2px] rounded-r-xs bg-gradient-to-r from-[#EFE8D6] via-[#FAF6EB] to-[#F3ECDA] border border-stone-300/60 transition-all duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)] origin-left [backface-visibility:hidden] {}",
                                                                if is_open { "opacity-100 [transform:translateZ(1px)_rotateY(-94deg)]" } else { "opacity-0 [transform:translateZ(0px)_rotateY(0deg)]" }
                                                            ),
                                                        }

                                                        // Hinged Front Cover: Sampul Depan Berotasi 3D (rotateY -120deg)
                                                        div {
                                                            class: format!(
                                                                "absolute inset-0 origin-left transition-transform duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)] [transform-style:preserve-3d] z-20 {}",
                                                                if is_open { "[transform:translateZ(4px)_rotateY(-120deg)]" } else { "[transform:translateZ(3px)_rotateY(0deg)]" }
                                                            ),
                                                            // Muka luar sampul buku
                                                            div {
                                                                class: "absolute inset-0 rounded-r-md rounded-l-[3px] overflow-hidden bg-stone-900 border border-black/20 shadow-md [backface-visibility:hidden] [transform:translateZ(1px)]",
                                                                // Kilauan lipatan spine buku
                                                                div { class: "pointer-events-none absolute inset-y-0 left-0 w-3 z-20 bg-gradient-to-r from-black/40 via-white/18 to-transparent" }
                                                                div { class: "pointer-events-none absolute inset-0 z-20 bg-gradient-to-tr from-transparent via-white/5 to-white/20" }

                                                                if let Some(cover) = book.cover_url.clone() {
                                                                    img { src: "{cover}", alt: "{book.title}", class: "w-full h-full object-cover" }
                                                                } else {
                                                                    div { class: "w-full h-full p-4 flex flex-col justify-between bg-gradient-to-br from-[#1E3A5F] to-[#0A1424] text-white",
                                                                        span { class: "text-[10px] uppercase font-mono tracking-wider text-amber-200", "{book.genre}" }
                                                                        div { class: "space-y-1 my-auto",
                                                                            h3 { class: "font-serif text-sm font-bold text-white line-clamp-3 leading-snug", "{book.title}" }
                                                                            p { class: "text-xs text-stone-300 truncate", "{book.author}" }
                                                                        }
                                                                        span { class: "text-[9px] font-mono text-stone-400 tabular-nums", "{book.published_year}" }
                                                                    }
                                                                }
                                                            }

                                                            // Sisi dalam sampul (Ex Libris reverse page)
                                                            div {
                                                                class: "absolute inset-0 rounded-l-md rounded-r-[3px] bg-[#EFE5D1] border border-stone-400/50 p-3 flex flex-col justify-between [backface-visibility:hidden] [transform:rotateY(180deg)_translateZ(1px)] shadow-inner",
                                                                div { class: "h-full border border-[#C8B89E]/70 rounded-xs p-2.5 flex flex-col justify-between",
                                                                    span { class: "text-[8.5px] font-mono uppercase tracking-wider text-stone-500", "Ex Libris" }
                                                                    div { class: "text-center",
                                                                        p { class: "font-serif text-[10px] font-semibold text-stone-700 line-clamp-2", "{book.title}" }
                                                                    }
                                                                    span { class: "text-[8.5px] font-mono text-stone-500 text-right tabular-nums", "{book.published_year}" }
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
                        },
                        Some(Some(_)) => rsx! {
                            div { class: "py-16 text-center text-amber-100 text-sm", "Belum ada buku digital pada filter ini." }
                        },
                        _ => rsx! {
                            div { class: "py-16 text-center text-amber-100 text-sm", "Memuat koleksi rak digital..." }
                        }
                    }
                }

                // Pagination
                div { class: "mt-6 flex items-center justify-between",
                    button {
                        class: "px-4 py-2 text-xs font-medium bg-white border border-stone-200 rounded-lg disabled:opacity-40 cursor-pointer shadow-xs",
                        disabled: page() <= 1,
                        onclick: move |_| page.set((page() - 1).max(1)),
                        "Halaman Sebelumnya"
                    }
                    span { class: "text-xs font-mono text-stone-600", "Halaman {page}" }
                    button {
                        class: "px-4 py-2 text-xs font-medium bg-white border border-stone-200 rounded-lg cursor-pointer shadow-xs",
                        onclick: move |_| page.set(page() + 1),
                        "Halaman Berikutnya"
                    }
                }
            }

            // Drawer slide-in/out dari kanan
            div {
                class: format!(
                    "fixed top-0 right-0 h-full w-80 bg-white border-l border-stone-200 shadow-2xl p-6 transition-transform duration-300 z-50 {}",
                    if drawer_open() { "translate-x-0" } else { "translate-x-full" }
                ),
                div { class: "flex items-center justify-between mb-6",
                    h2 { class: "text-base font-bold", "Admin Scraper & LMS" }
                    button {
                        class: "text-xs font-medium text-stone-500 hover:text-stone-900",
                        onclick: move |_| drawer_open.set(false),
                        "Tutup"
                    }
                }
                form {
                    onsubmit: move |evt| {
                        evt.prevent_default();
                        let url_val = scrape_url();
                        spawn(async move {
                            let _ = Request::post("/api/admin/scrape")
                                .json(&serde_json::json!({ "url": url_val }))
                                .unwrap()
                                .send()
                                .await;
                        });
                    },
                    label { class: "block text-xs font-semibold text-stone-700 mb-2", "Ekstrak Metadata Buku (URL)" }
                    input {
                        class: "w-full px-3 py-2 text-xs border border-stone-300 rounded-lg mb-3",
                        placeholder: "https://contoh-repo.ac.id/buku",
                        value: "{scrape_url}",
                        oninput: move |e| scrape_url.set(e.value()),
                    }
                    button {
                        r#type: "submit",
                        class: "w-full py-2 px-4 text-xs font-semibold bg-teal-700 text-white rounded-lg hover:bg-teal-800",
                        "Scrape & Simpan"
                    }
                }
            }
        }
    }
}
