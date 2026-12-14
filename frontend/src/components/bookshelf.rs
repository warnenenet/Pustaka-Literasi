use crate::app::Route;
use crate::components::logo::PustakaLogo;
use dioxus::prelude::*;
use gloo_net::http::Request;
use shared::DigitalBook;
use uuid::Uuid;

#[component]
pub fn BookshelfView() -> Element {
    let mut selected_genre = use_signal(|| "Semua".to_string());
    let mut search_query = use_signal(String::new);
    let mut sort_order = use_signal(|| "az".to_string());
    let mut page = use_signal(|| 1_i64);
    let mut reload_tick = use_signal(|| 0_u32);
    let mut drawer_open = use_signal(|| false);

    // Auto-Showcase & Manual Hover State
    let mut auto_showcase_id = use_signal(|| None::<Uuid>);
    let mut hovered_book_id = use_signal(|| None::<Uuid>);
    let mut is_manual_hover = use_signal(|| false);

    let books_resource = use_resource(move || {
        let genre = selected_genre();
        let query = search_query();
        let sort = sort_order();
        let current_page = page();
        let _ = reload_tick();
        async move {
            let encoded_q: String = js_sys::encode_uri_component(&query).into();
            let url = format!(
                "/api/books/digital?genre={}&q={}&sort={}&page={}&per_page=8",
                genre, encoded_q, sort, current_page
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

    // Auto-Showcase Interval 5 Detik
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
        div { class: "min-h-screen wood-cabinet-wall text-stone-900 font-sans flex flex-col",
            // Clean 3-Zone Sticky Wood-Glass Navigation Bar
            header { class: "sticky top-0 z-30 w-full bg-gradient-to-b from-[#452408]/65 via-[#5E330D]/40 to-[#5E330D]/20 backdrop-blur-md border-b border-white/20 text-white",
                div { class: "max-w-7xl mx-auto px-4 sm:px-6 h-16 flex items-center justify-between gap-4",
                    Link {
                        to: Route::Bookshelf {},
                        class: "inline-flex items-center gap-2.5 text-lg font-bold tracking-tight text-white whitespace-nowrap shrink-0",
                        PustakaLogo { light_mode: false }
                        span { "Pustaka Literasi" }
                    }

                    nav { class: "hidden md:flex items-center gap-6 text-sm font-medium",
                        Link {
                            to: Route::Bookshelf {},
                            class: "text-white border-b-2 border-amber-200 pb-0.5 whitespace-nowrap shrink-0 font-semibold",
                            "Rak Digital"
                        }
                        Link {
                            to: Route::Loans {},
                            class: "text-amber-50/85 hover:text-white whitespace-nowrap shrink-0 transition-colors",
                            "Peminjaman & Reservasi"
                        }
                    }

                    div { class: "flex items-center gap-2.5 shrink-0",
                        input {
                            r#type: "search",
                            placeholder: "Cari buku...",
                            aria_label: "Cari judul atau penulis",
                            class: "hidden sm:block w-44 lg:w-56 px-3.5 py-1.5 text-xs rounded-full bg-white/95 text-stone-900 border border-white/80 placeholder:text-stone-500 shadow-xs focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300",
                            value: "{search_query}",
                            oninput: move |evt| {
                                search_query.set(evt.value());
                                page.set(1);
                            },
                        }
                        Link {
                            to: Route::Admin {},
                            class: "inline-flex items-center px-3.5 py-1.5 text-xs font-semibold rounded-full bg-white/95 text-[#2A1809] hover:bg-white shadow-xs whitespace-nowrap transition-colors",
                            "Masuk Admin"
                        }
                        button {
                            r#type: "button",
                            class: "md:hidden px-3 py-1.5 text-xs font-semibold rounded-full bg-stone-900/70 border border-white/25 text-white hover:bg-stone-900 whitespace-nowrap cursor-pointer",
                            onclick: move |_| drawer_open.set(!drawer_open()),
                            "Menu"
                        }
                    }
                }
            }

            main { class: "flex-1 max-w-7xl w-full mx-auto px-4 sm:px-6 py-6 sm:py-8 space-y-6",
                // Frosted Wood Glass Spotlight Banner
                section { class: "wood-glass-spotlight rounded-2xl border border-white/50 p-5 sm:p-7 flex flex-col lg:flex-row lg:items-center justify-between gap-5",
                    div { class: "space-y-1.5 max-w-2xl",
                        p { class: "text-[11px] font-mono uppercase tracking-wider font-semibold text-[#7A3F11]",
                            "Perpustakaan Digital & Sirkulasi Terpadu"
                        }
                        h1 { class: "font-serif text-2xl sm:text-3xl font-bold text-[#2A1809] tracking-tight",
                            "Selamat Datang di Pustaka Literasi"
                        }
                        p { class: "text-xs sm:text-sm text-[#4A2C13]/90 leading-relaxed",
                            "Jelajahi koleksi buku digital interaktif, pembaca PDF bawaan, serta pencatatan peminjaman dan reservasi koleksi fisik."
                        }
                    }

                    div { class: "flex flex-wrap items-center gap-2.5 shrink-0",
                        Link {
                            to: Route::Loans {},
                            class: "px-4 py-2 text-xs font-semibold rounded-xl bg-white/90 hover:bg-white text-[#2A1809] border border-white shadow-xs transition-colors",
                            "Sirkulasi & Peminjaman"
                        }
                        Link {
                            to: Route::Admin {},
                            class: "px-4 py-2 text-xs font-semibold rounded-xl bg-[#2A1809] hover:bg-[#3E240E] text-amber-50 shadow-xs transition-colors",
                            "Kelola Katalog"
                        }
                    }
                }

                // Filter Genre & Sort Bar
                div { class: "flex flex-wrap items-center justify-between gap-4",
                    div { class: "flex flex-wrap items-center gap-1.5 p-1.5 bg-[#3D220D]/35 backdrop-blur-sm border border-white/20 rounded-xl",
                        for genre in genres {
                            button {
                                r#type: "button",
                                class: if selected_genre() == genre {
                                    "px-3 py-1.5 text-xs font-semibold rounded-lg bg-white text-[#2A1809] shadow-xs cursor-pointer"
                                } else {
                                    "px-3 py-1.5 text-xs font-medium text-amber-50/90 hover:text-white hover:bg-white/10 rounded-lg cursor-pointer transition-colors"
                                },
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
                            class: "px-3 py-2 text-xs font-semibold text-[#2A1809] bg-white/95 border border-white rounded-xl shadow-xs focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300",
                            value: "{sort_order}",
                            onchange: move |evt| sort_order.set(evt.value()),
                            option { value: "az", "Urutan A - Z" }
                            option { value: "za", "Urutan Z - A" }
                        }
                    }
                }

                // Rak buku kayu 3D
                div { class: "rounded-2xl bg-gradient-to-b from-[#6E472B]/90 via-[#54351F]/95 to-[#3B2313] p-6 sm:p-8 shadow-2xl border border-amber-200/20",
                    match &*books_resource.read() {
                        Some(Some(books)) if !books.is_empty() => rsx! {
                            div {
                                div { class: "grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-8 pb-6",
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
                                                                class: "absolute inset-0 rounded-r-md rounded-l-[3px] bg-[#FAF5E8] book-contact-shadow border-r-[3px] border-stone-300 p-3.5 flex flex-col justify-between overflow-hidden [transform:translateZ(0px)]",
                                                                div {
                                                                    class: format!(
                                                                        "w-full h-full flex flex-col justify-between transition-opacity duration-500 {}",
                                                                        if is_open { "opacity-100" } else { "opacity-0" }
                                                                    ),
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

                                                            // Middle Fanning Leaf
                                                            div {
                                                                class: format!(
                                                                    "pointer-events-none absolute inset-y-[2px] left-[2px] right-[2px] rounded-r-xs bg-gradient-to-r from-[#EFE8D6] via-[#FAF6EB] to-[#F3ECDA] border border-stone-300/60 transition-all duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)] origin-left [backface-visibility:hidden] {}",
                                                                    if is_open { "opacity-100 [transform:translateZ(1px)_rotateY(-94deg)]" } else { "opacity-0 [transform:translateZ(0px)_rotateY(0deg)]" }
                                                                ),
                                                            }

                                                            // Hinged Front Cover
                                                            div {
                                                                class: format!(
                                                                    "absolute inset-0 origin-left transition-transform duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)] [transform-style:preserve-3d] z-20 {}",
                                                                    if is_open { "[transform:translateZ(4px)_rotateY(-120deg)]" } else { "[transform:translateZ(3px)_rotateY(0deg)]" }
                                                                ),
                                                                div {
                                                                    class: "absolute inset-0 rounded-r-md rounded-l-[3px] overflow-hidden bg-stone-900 border border-black/20 shadow-md [backface-visibility:hidden] [transform:translateZ(1px)]",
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
                                div { class: "wood-shelf-plank h-4 rounded-sm" }
                                div { class: "wood-shelf-ledge rounded-b-sm" }
                            }
                        },
                        Some(Some(_)) => rsx! {
                            div { class: "py-14 px-4 text-center space-y-3",
                                p { class: "text-amber-100 text-sm font-medium",
                                    "Belum ada koleksi buku digital pada filter ini."
                                }
                                p { class: "text-amber-200/75 text-xs max-w-md mx-auto",
                                    "Masuk sebagai Admin untuk mengimpor katalog PDF atau menambahkan koleksi baru ke perpustakaan."
                                }
                                div { class: "pt-1",
                                    Link {
                                        to: Route::Admin {},
                                        class: "inline-flex items-center px-4 py-2 text-xs font-semibold rounded-xl bg-amber-300 hover:bg-amber-200 text-[#2A1809] shadow-xs transition-colors",
                                        "Buka Dashboard Admin"
                                    }
                                }
                            }
                        },
                        Some(None) => rsx! {
                            div { class: "py-14 px-4 text-center space-y-3",
                                p { class: "text-rose-200 text-sm font-medium",
                                    "Gagal memuat daftar koleksi dari server."
                                }
                                button {
                                    r#type: "button",
                                    class: "px-4 py-2 text-xs font-semibold rounded-xl bg-amber-300 hover:bg-amber-200 text-[#2A1809] shadow-xs cursor-pointer",
                                    onclick: move |_| reload_tick.set(reload_tick() + 1),
                                    "Muat Ulang Katalog"
                                }
                            }
                        },
                        None => rsx! {
                            div { class: "py-16 text-center text-amber-100 text-sm", "Memuat koleksi rak digital..." }
                        }
                    }
                }

                // Pagination
                div { class: "flex items-center justify-between",
                    button {
                        r#type: "button",
                        class: "px-4 py-2 text-xs font-semibold bg-white/95 hover:bg-white text-[#2A1809] border border-white rounded-xl disabled:opacity-40 cursor-pointer shadow-xs transition-colors",
                        disabled: page() <= 1,
                        onclick: move |_| page.set((page() - 1).max(1)),
                        "Halaman Sebelumnya"
                    }
                    span { class: "text-xs font-mono font-semibold text-white bg-[#2A1809]/45 px-3 py-1.5 rounded-lg border border-white/15", "Halaman {page}" }
                    button {
                        r#type: "button",
                        class: "px-4 py-2 text-xs font-semibold bg-white/95 hover:bg-white text-[#2A1809] border border-white rounded-xl cursor-pointer shadow-xs transition-colors",
                        onclick: move |_| page.set(page() + 1),
                        "Halaman Berikutnya"
                    }
                }
            }

            // Bottom Alabaster Rounded Footer
            footer { class: "w-full px-4 sm:px-6 pt-2",
                div { class: "max-w-7xl mx-auto rounded-t-3xl bg-[#FAF6EE]/95 backdrop-blur-sm border border-b-0 border-white/80 px-5 sm:px-8 py-3.5 flex flex-wrap items-center justify-between gap-3 text-xs text-stone-700 shadow-md",
                    span { "© 2026 Pustaka Literasi. Semua Hak Dilindungi." }
                    div { class: "flex flex-wrap items-center gap-5 font-medium",
                        Link { to: Route::Bookshelf {}, class: "hover:text-stone-950", "Rak Digital" }
                        Link { to: Route::Loans {}, class: "hover:text-stone-950", "Peminjaman" }
                        Link { to: Route::Admin {}, class: "hover:text-stone-950", "Portal Admin" }
                    }
                }
            }

            // Drawer Navigasi Mobile (hanya dirender saat dibuka)
            if drawer_open() {
                div {
                    class: "fixed inset-0 z-50 flex justify-end bg-black/45 backdrop-blur-xs",
                    onclick: move |_| drawer_open.set(false),
                    aside {
                        class: "h-full w-72 bg-white border-l border-stone-200 shadow-2xl p-6 flex flex-col gap-4",
                        onclick: move |evt| evt.stop_propagation(),
                        div { class: "flex items-center justify-between pb-3 border-b border-stone-200",
                            h2 { class: "text-sm font-bold text-stone-900", "Navigasi Pustaka Literasi" }
                            button {
                                r#type: "button",
                                class: "text-xs font-semibold text-stone-500 hover:text-stone-900 cursor-pointer",
                                onclick: move |_| drawer_open.set(false),
                                "Tutup"
                            }
                        }
                        nav { class: "flex flex-col gap-2 text-sm font-medium",
                            Link {
                                to: Route::Bookshelf {},
                                class: "px-3 py-2 rounded-lg bg-amber-50 text-[#6E3B10] font-semibold",
                                "Rak Digital"
                            }
                            Link {
                                to: Route::Loans {},
                                class: "px-3 py-2 rounded-lg text-stone-700 hover:bg-stone-100",
                                "Peminjaman & Reservasi"
                            }
                            Link {
                                to: Route::Admin {},
                                class: "px-3 py-2 rounded-lg bg-stone-900 text-white font-semibold",
                                "Dashboard Super Admin"
                            }
                        }
                    }
                }
            }
        }
    }
}
