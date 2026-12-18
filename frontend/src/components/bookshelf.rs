use crate::app::Route;
use crate::components::navbar::PublicNavbar;
use dioxus::prelude::*;
use gloo_net::http::Request;
use serde::Deserialize;
use shared::DigitalBook;
use uuid::Uuid;

#[derive(Clone, PartialEq)]
enum CatalogLoadState {
    Loading,
    Loaded(Vec<DigitalBook>),
    Error(String),
}

#[derive(Deserialize)]
struct PaginatedBooksPayload {
    items: Vec<DigitalBook>,
}

fn scroll_to_element(id: &str) {
    if let Some(win) = web_sys::window() {
        if let Some(doc) = win.document() {
            if let Some(el) = doc.get_element_by_id(id) {
                el.scroll_into_view();
            }
        }
    }
}

fn scroll_to_top() {
    if let Some(win) = web_sys::window() {
        win.scroll_to_with_x_and_y(0.0, 0.0);
    }
}

#[component]
fn BookCard3DItem(
    book: DigitalBook,
    is_open: bool,
    #[props(default = false)] is_spotlight: bool,
    on_hover_enter: EventHandler<Uuid>,
    on_hover_leave: EventHandler<()>,
) -> Element {
    let book_id = book.id;
    let width_cls = if is_spotlight {
        "relative w-[124px] sm:w-[140px] md:w-[148px] mx-auto select-none"
    } else {
        "relative w-[88%] max-w-[160px] mx-auto select-none"
    };

    rsx! {
        div {
            class: "{width_cls}",
            onmouseenter: move |_| on_hover_enter.call(book_id),
            onmouseleave: move |_| on_hover_leave.call(()),
            Link {
                to: Route::ReadBook { id: book.id },
                class: "block w-full focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-200 rounded-r-md cursor-pointer",
                style: "perspective: 1000px;",
                div {
                    class: format!(
                        "relative aspect-[3/4] w-full transition-transform duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)] [transform-style:preserve-3d] {}",
                        if is_open { "translate-x-[18%] -translate-y-1.5 scale-[0.98] z-30" } else { "translate-x-0 translate-y-0 scale-100 z-10" }
                    ),

                    // Lapisan Dasar: Halaman Kanan & Isi Dalam Buku
                    div {
                        class: "absolute inset-0 rounded-r-md rounded-l-[3px] bg-[#FAF5E8] book-contact-shadow border-r-[3px] border-stone-300 p-3 flex flex-col justify-between overflow-hidden [transform:translateZ(0px)]",
                        div {
                            class: format!(
                                "w-full h-full flex flex-col justify-between transition-opacity duration-500 {}",
                                if is_open { "opacity-100" } else { "opacity-0" }
                            ),
                            div { class: "pointer-events-none absolute inset-y-0 left-0 w-4 bg-gradient-to-r from-stone-800/20 via-stone-500/5 to-transparent" }
                            div { class: "pointer-events-none absolute inset-y-1 right-0 w-1.5 bg-gradient-to-l from-stone-400/30 to-transparent" }

                            div { class: "relative z-10 pl-2 flex items-center justify-between text-[9px] font-mono text-stone-500",
                                span { class: "font-semibold text-[#8C4A19] truncate", "{book.genre}" }
                                span { class: "tabular-nums", "{book.published_year}" }
                            }

                            div { class: "relative z-10 pl-2 my-auto space-y-1",
                                h4 { class: "font-serif text-xs font-bold text-stone-900 leading-snug line-clamp-2", "{book.title}" }
                                p { class: "text-[10px] font-medium text-stone-600 truncate", "{book.author}" }
                                div { class: "pt-1 border-t border-stone-200/80",
                                    p { class: "text-[9.5px] leading-relaxed text-stone-700 line-clamp-3", "{book.synopsis}" }
                                }
                            }

                            div { class: "relative z-10 pl-2 pt-1 border-t border-stone-200/80 flex items-center justify-between text-[9.5px] font-semibold text-[#8C4A19]",
                                span { "Baca" }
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
                                img {
                                    src: "{cover}",
                                    alt: "{book.title}",
                                    referrerpolicy: "no-referrer",
                                    class: "w-full h-full object-cover",
                                }
                            } else {
                                div { class: "w-full h-full p-3 flex flex-col justify-between bg-gradient-to-br from-[#1E3A5F] to-[#0A1424] text-white",
                                    span { class: "text-[10px] uppercase font-mono tracking-wider text-amber-200 truncate", "{book.genre}" }
                                    div { class: "space-y-1 my-auto",
                                        h3 { class: "font-serif text-xs sm:text-sm font-bold text-white line-clamp-3 leading-snug", "{book.title}" }
                                        p { class: "text-[11px] text-stone-300 truncate", "{book.author}" }
                                    }
                                    span { class: "text-[9px] font-mono text-stone-400 tabular-nums", "{book.published_year}" }
                                }
                            }
                        }

                        div {
                            class: "absolute inset-0 rounded-l-md rounded-r-[3px] bg-[#EFE5D1] border border-stone-400/50 p-3 flex flex-col justify-between [backface-visibility:hidden] [transform:rotateY(180deg)_translateZ(1px)] shadow-inner",
                            div { class: "h-full border border-[#C8B89E]/70 rounded-xs p-2 flex flex-col justify-between",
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

#[component]
pub fn BookshelfView() -> Element {
    let mut selected_genre = use_signal(|| "Semua".to_string());
    let mut selected_letter = use_signal(String::new);
    let mut search_query = use_signal(String::new);
    let mut sort_order = use_signal(|| "az".to_string());
    let mut page = use_signal(|| 1_i64);
    let mut reload_tick = use_signal(|| 0_u32);
    let mut show_filter_bar = use_signal(|| false);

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
            let mut url = format!("/api/books/digital?page={}&per_page=50", current_page);
            if genre != "Semua" {
                let encoded_g: String = js_sys::encode_uri_component(&genre).into();
                url.push_str(&format!("&genre={}", encoded_g));
            }
            if !query.trim().is_empty() {
                let encoded_q: String = js_sys::encode_uri_component(query.trim()).into();
                url.push_str(&format!("&q={}", encoded_q));
            }
            if sort == "za" || sort == "az" {
                url.push_str(&format!("&sort={}", sort));
            }

            let resp = match Request::get(&url).send().await {
                Ok(r) => r,
                Err(_) => return CatalogLoadState::Error("Tidak dapat terhubung ke katalog perpustakaan.".to_string()),
            };
            if !resp.ok() {
                return CatalogLoadState::Error(format!(
                    "Gagal memuat daftar koleksi dari server (HTTP {}).",
                    resp.status()
                ));
            }
            let json_val = match resp.json::<serde_json::Value>().await {
                Ok(v) => v,
                Err(_) => return CatalogLoadState::Error("Format data katalog tidak valid.".to_string()),
            };

            if json_val.is_array() {
                match serde_json::from_value::<Vec<DigitalBook>>(json_val) {
                    Ok(list) => CatalogLoadState::Loaded(list),
                    Err(_) => CatalogLoadState::Error("Gagal membaca daftar buku dari server.".to_string()),
                }
            } else if json_val.get("items").is_some() {
                match serde_json::from_value::<PaginatedBooksPayload>(json_val) {
                    Ok(payload) => CatalogLoadState::Loaded(payload.items),
                    Err(_) => CatalogLoadState::Error("Gagal membaca halaman katalog buku.".to_string()),
                }
            } else {
                CatalogLoadState::Error("Respons API katalog tidak dikenali.".to_string())
            }
        }
    });

    // Auto-Showcase Interval 5 Detik
    let _showcase_task = use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(5000).await;
            if !is_manual_hover() {
                let next_id = {
                    let guard = books_resource.read_unchecked();
                    if let Some(CatalogLoadState::Loaded(books)) = &*guard {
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

    let genres = [
        "Semua",
        "Fiksi",
        "Sains",
        "Sejarah",
        "Teknologi",
        "Sastra",
        "Arsitektur",
    ];
    let alphabet = [
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q",
        "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
    ];

    let has_active_filter = selected_genre() != "Semua"
        || !selected_letter().is_empty()
        || !search_query().trim().is_empty();
    let filter_bar_visible = show_filter_bar() || has_active_filter;

    let catalog_state = books_resource
        .read()
        .as_ref()
        .cloned()
        .unwrap_or(CatalogLoadState::Loading);

    let filtered_books: Vec<DigitalBook> = match &catalog_state {
        CatalogLoadState::Loaded(raw_books) => {
            let letter_filter = selected_letter();
            let mut list: Vec<DigitalBook> = raw_books
                .iter()
                .filter(|b| {
                    if letter_filter.is_empty() {
                        true
                    } else {
                        b.title
                            .trim()
                            .chars()
                            .next()
                            .map(|c| c.to_uppercase().to_string() == letter_filter)
                            .unwrap_or(false)
                    }
                })
                .cloned()
                .collect();
            if sort_order() == "year" {
                list.sort_by(|a, b| b.published_year.cmp(&a.published_year));
            }
            list
        }
        _ => Vec::new(),
    };

    let featured_book = filtered_books.first().cloned();
    let is_default_showcase = page() == 1 && !has_active_filter && filtered_books.len() > 1;
    let recommended_end = filtered_books.len().min(7);
    let recommended_row: Vec<DigitalBook> = if is_default_showcase && recommended_end > 1 {
        filtered_books[1..recommended_end].to_vec()
    } else {
        Vec::new()
    };
    let collection_books: Vec<DigitalBook> = if is_default_showcase && filtered_books.len() > 7 {
        filtered_books[7..].to_vec()
    } else {
        filtered_books.clone()
    };

    let hover_enter_cb = move |book_id: Uuid| {
        is_manual_hover.set(true);
        hovered_book_id.set(Some(book_id));
    };
    let hover_leave_cb = move |_| {
        is_manual_hover.set(false);
        hovered_book_id.set(None);
    };

    rsx! {
        div { class: "min-h-[100dvh] w-full max-w-none mx-0 px-0 overflow-x-hidden wood-cabinet-wall text-stone-900 font-sans flex flex-col",
            PublicNavbar {
                active_tab: "beranda".to_string(),
                wood_theme: true,
                show_search: true,
                filter_open: show_filter_bar(),
                search_value: search_query(),
                on_search: move |q: String| {
                    search_query.set(q);
                    page.set(1);
                },
                on_beranda: move |_| {
                    show_filter_bar.set(false);
                    selected_genre.set("Semua".to_string());
                    selected_letter.set(String::new());
                    search_query.set(String::new());
                    page.set(1);
                    scroll_to_top();
                },
                on_koleksi: move |_| {
                    scroll_to_element("rak-koleksi");
                },
                on_kategori: move |_| {
                    show_filter_bar.set(!show_filter_bar());
                },
                on_rekomendasi: move |_| {
                    scroll_to_element("rak-rekomendasi");
                },
            }

            main { class: "flex-1 w-full max-w-none mx-0 px-0 py-0 flex flex-col",
                // Pencarian Mobile (< sm)
                div { class: "sm:hidden w-full px-2 pt-3 pb-2",
                    div { class: "relative w-full",
                        svg {
                            class: "w-3.5 h-3.5 text-stone-500 absolute left-3.5 top-1/2 -translate-y-1/2 pointer-events-none",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "2",
                            view_box: "0 0 24 24",
                            "aria-hidden": "true",
                            circle { cx: "11", cy: "11", r: "8" }
                            path { d: "m21 21-4.3-4.3" }
                        }
                        input {
                            r#type: "search",
                            aria_label: "Cari buku mobile",
                            placeholder: "Cari judul atau penulis...",
                            value: "{search_query}",
                            oninput: move |evt| {
                                search_query.set(evt.value());
                                page.set(1);
                            },
                            class: "w-full pl-9 pr-4 py-2.5 text-xs bg-white/95 border border-white/70 rounded-full shadow-xs text-stone-900 placeholder:text-stone-500 focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300",
                        }
                    }
                }

                // Hero Spotlight Full-Bleed (Identik Playground & Produksi)
                if let Some(featured) = featured_book {
                    if !has_active_filter {
                        section {
                            "data-testid": "hero-spotlight-card",
                            class: "wood-glass-spotlight w-full max-w-none mx-0 rounded-none border-y border-white/50 px-3 sm:px-6 py-4 sm:py-5",
                            div { class: "w-full grid grid-cols-1 md:grid-cols-[1.5fr_auto] gap-4 md:gap-8 items-center",
                                div { class: "min-w-0 space-y-1.5",
                                    p { class: "text-xs font-semibold tracking-wide text-[#2D4A32]",
                                        "Buku Unggulan"
                                    }
                                    h1 { class: "font-serif text-[clamp(1.35rem,2.4vw,2.1rem)] font-bold text-[#1F1206] leading-tight text-balance",
                                        "{featured.title}"
                                    }
                                    p { class: "text-sm sm:text-base font-medium text-[#4A2F17]",
                                        "{featured.author}"
                                    }
                                    p { class: "text-xs sm:text-sm text-[#3A2411]/90 leading-relaxed max-w-2xl line-clamp-2",
                                        "{featured.synopsis}"
                                    }
                                    div { class: "pt-1 flex flex-wrap items-center gap-3 text-xs text-[#3D2814]",
                                        span { class: "font-medium", "{featured.genre}" }
                                        span { "aria-hidden": "true", "·" }
                                        span { class: "tabular-nums", "{featured.total_pages} halaman" }
                                        span { "aria-hidden": "true", "·" }
                                        span { class: "font-semibold text-[#1E5631]", "Tersedia" }
                                    }
                                    div { class: "pt-2 flex flex-wrap items-center gap-2.5",
                                        Link {
                                            to: Route::ReadBook { id: featured.id },
                                            class: "inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-[#2A1809] text-amber-50 hover:bg-[#1B0F05] text-xs font-semibold shadow-sm transition-colors cursor-pointer whitespace-nowrap",
                                            "Baca Sekarang"
                                        }
                                        Link {
                                            to: Route::Loans {},
                                            class: "inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-white/90 hover:bg-white text-[#2A1809] border border-white text-xs font-semibold shadow-xs transition-colors whitespace-nowrap",
                                            "Peminjaman & Reservasi"
                                        }
                                    }
                                }

                                div { class: "flex flex-col items-center justify-center shrink-0 md:pl-6",
                                    {
                                        let is_open = hovered_book_id() == Some(featured.id);
                                        rsx! {
                                            BookCard3DItem {
                                                book: featured.clone(),
                                                is_open,
                                                is_spotlight: true,
                                                on_hover_enter: hover_enter_cb,
                                                on_hover_leave: hover_leave_cb,
                                            }
                                        }
                                    }
                                    span { class: "mt-2 text-[11px] font-semibold text-[#1E5631]",
                                        "Tersedia"
                                    }
                                }
                            }
                        }
                    }
                }

                // Filter Bar Kategori (Full-Bleed)
                if filter_bar_visible {
                    div {
                        id: "katalog-filter-bar",
                        class: "w-full max-w-none mx-0 rounded-none bg-[#FAF2E4]/92 backdrop-blur-md border-b border-white/65 px-3 sm:px-5 py-3 shadow-sm space-y-2.5",
                        div { class: "flex flex-wrap items-center justify-between gap-3",
                            div {
                                class: "flex items-center gap-1.5 overflow-x-auto no-scrollbar py-0.5",
                                role: "tablist",
                                "aria-label": "Filter Genre",
                                for genre in genres {
                                    button {
                                        r#type: "button",
                                        role: "tab",
                                        "aria-selected": if selected_genre() == genre { "true" } else { "false" },
                                        class: if selected_genre() == genre {
                                            "px-3.5 py-1.5 text-xs font-semibold rounded-lg bg-[#2A1809] text-amber-50 shadow-xs whitespace-nowrap shrink-0 cursor-pointer"
                                        } else {
                                            "px-3.5 py-1.5 text-xs font-medium bg-white/80 text-[#3D2714] hover:bg-white rounded-lg whitespace-nowrap shrink-0 cursor-pointer transition-colors"
                                        },
                                        onclick: move |_| {
                                            selected_genre.set(genre.to_string());
                                            page.set(1);
                                        },
                                        "{genre}"
                                    }
                                }
                            }

                            div { class: "flex flex-wrap items-center gap-2 shrink-0",
                                span { class: "text-xs font-medium text-[#4A2F17] tabular-nums mr-1",
                                    "{filtered_books.len()} judul"
                                }
                                select {
                                    "aria-label": "Urutkan buku",
                                    class: "px-3 py-1.5 text-xs font-medium bg-white/95 border border-stone-300/70 rounded-lg text-stone-900 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#8C4A19]",
                                    value: "{sort_order}",
                                    onchange: move |evt| sort_order.set(evt.value()),
                                    option { value: "az", "Urutan A - Z" }
                                    option { value: "za", "Urutan Z - A" }
                                    option { value: "year", "Tahun Terbaru" }
                                }
                                if has_active_filter {
                                    button {
                                        r#type: "button",
                                        onclick: move |_| {
                                            selected_genre.set("Semua".to_string());
                                            selected_letter.set(String::new());
                                            search_query.set(String::new());
                                            sort_order.set("az".to_string());
                                            page.set(1);
                                        },
                                        class: "px-3 py-1.5 text-xs font-semibold rounded-lg bg-amber-100 text-[#4A2F17] hover:bg-amber-200 cursor-pointer",
                                        "Reset"
                                    }
                                }
                                button {
                                    r#type: "button",
                                    "aria-label": "Tutup panel kategori",
                                    onclick: move |_| show_filter_bar.set(false),
                                    class: "px-2.5 py-1.5 text-xs font-semibold rounded-lg bg-white/80 text-[#3D2714] hover:bg-white cursor-pointer",
                                    "Tutup"
                                }
                            }
                        }

                        div { class: "pt-2 border-t border-stone-300/50 flex items-center gap-1 overflow-x-auto no-scrollbar",
                            button {
                                r#type: "button",
                                onclick: move |_| selected_letter.set(String::new()),
                                class: if selected_letter().is_empty() {
                                    "px-2.5 py-1 text-xs font-semibold rounded bg-[#2A1809] text-amber-50 shrink-0 cursor-pointer"
                                } else {
                                    "px-2.5 py-1 text-xs font-semibold rounded text-[#4A2F17] hover:bg-white/75 shrink-0 cursor-pointer"
                                },
                                "Semua"
                            }
                            for letter in alphabet {
                                button {
                                    r#type: "button",
                                    onclick: move |_| {
                                        if selected_letter() == letter {
                                            selected_letter.set(String::new());
                                        } else {
                                            selected_letter.set(letter.to_string());
                                        }
                                    },
                                    class: if selected_letter() == letter {
                                        "w-7 h-7 flex items-center justify-center text-xs font-semibold rounded bg-[#2A1809] text-amber-50 shrink-0 cursor-pointer"
                                    } else {
                                        "w-7 h-7 flex items-center justify-center text-xs font-semibold rounded text-[#3D2714] hover:bg-white/75 shrink-0 cursor-pointer"
                                    },
                                    "{letter}"
                                }
                            }
                        }
                    }
                }

                // Rak Buku Kayu 3D Full-Bleed
                div {
                    class: "w-full max-w-none mx-0 px-0 py-4 space-y-6 flex-1",
                    "data-testid": "wooden-bookshelf",
                    match catalog_state {
                        CatalogLoadState::Loading => rsx! {
                            div { class: "w-full space-y-5",
                                div { class: "w-full max-w-none px-0 grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-0 sm:gap-1",
                                    for idx in 0..6 {
                                        div {
                                            key: "{idx}",
                                            class: "w-[88%] max-w-[160px] mx-auto aspect-[3/4] rounded-r-md rounded-l-[3px] skeleton-shimmer border border-white/40 p-3 flex flex-col justify-between",
                                            div { class: "h-3 w-10 rounded bg-white/60" }
                                            div { class: "space-y-2",
                                                div { class: "h-3.5 w-4/5 rounded bg-white/60" }
                                                div { class: "h-2.5 w-3/5 rounded bg-white/50" }
                                            }
                                        }
                                    }
                                }
                                div { class: "wood-shelf-plank h-4 w-full rounded-none" }
                                div { class: "wood-shelf-ledge w-full rounded-none" }
                            }
                        },
                        CatalogLoadState::Error(err_msg) => rsx! {
                            div { class: "wood-glass-spotlight w-full rounded-none px-4 py-10 text-center space-y-3",
                                p { class: "text-sm font-semibold text-rose-900", "{err_msg}" }
                                button {
                                    r#type: "button",
                                    onclick: move |_| reload_tick.set(reload_tick() + 1),
                                    class: "px-4 py-2 text-xs font-semibold bg-[#2A1809] text-amber-50 rounded-lg cursor-pointer",
                                    "Muat Ulang Katalog"
                                }
                            }
                        },
                        CatalogLoadState::Loaded(_) if filtered_books.is_empty() => rsx! {
                            div {
                                "data-testid": "empty-bookshelf-state",
                                class: "wood-glass-spotlight w-full rounded-none px-4 py-12 text-center space-y-2.5",
                                h3 { class: "font-serif text-lg font-bold text-[#1F1206]",
                                    if has_active_filter {
                                        "Tidak ada buku pada filter ini"
                                    } else {
                                        "Rak Perpustakaan Masih Kosong"
                                    }
                                }
                                p { class: "text-xs text-[#4A2F17] max-w-md mx-auto",
                                    if has_active_filter {
                                        "Coba pilih kategori lain atau hapus kata kunci untuk melihat koleksi lengkap."
                                    } else {
                                        "Database bersih tanpa data contoh. Masuk ke Panel Pengelola untuk menambahkan e-book atau mengimpor katalog digital."
                                    }
                                }
                                if has_active_filter {
                                    button {
                                        r#type: "button",
                                        onclick: move |_| {
                                            selected_genre.set("Semua".to_string());
                                            selected_letter.set(String::new());
                                            search_query.set(String::new());
                                            page.set(1);
                                        },
                                        class: "mt-2 px-4 py-2 text-xs font-semibold bg-[#2A1809] text-amber-50 rounded-lg hover:bg-[#1B0F05] cursor-pointer",
                                        "Tampilkan Semua Buku"
                                    }
                                } else {
                                    Link {
                                        to: Route::Admin {},
                                        class: "inline-flex items-center mt-2 px-5 py-2.5 text-xs font-semibold bg-[#2A1809] text-amber-50 rounded-lg hover:bg-[#1B0F05] shadow-xs",
                                        "Buka Panel Pengelola"
                                    }
                                }
                            }
                        },
                        CatalogLoadState::Loaded(_) => rsx! {
                            if !recommended_row.is_empty() {
                                section { id: "rak-rekomendasi", class: "w-full max-w-none mx-0 px-0 space-y-2",
                                    div { class: "px-3 sm:px-5 flex items-baseline justify-between",
                                        h2 { class: "font-sans text-base sm:text-lg font-semibold text-white drop-shadow-[0_1px_3px_rgba(44,22,4,0.6)]",
                                            "Rekomendasi"
                                        }
                                        span { class: "text-xs font-mono text-amber-100/90 tabular-nums",
                                            "{recommended_row.len()} pilihan"
                                        }
                                    }
                                    div { class: "w-full max-w-none mx-0 px-0 grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-0 sm:gap-1 items-end pb-2",
                                        for book in recommended_row {
                                            {
                                                let book_id = book.id;
                                                let is_open = hovered_book_id() == Some(book_id)
                                                    || (!is_manual_hover() && auto_showcase_id() == Some(book_id));
                                                rsx! {
                                                    BookCard3DItem {
                                                        key: "rec-{book.id}",
                                                        book,
                                                        is_open,
                                                        on_hover_enter: hover_enter_cb,
                                                        on_hover_leave: hover_leave_cb,
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div { class: "wood-shelf-plank h-4 w-full rounded-none" }
                                    div { class: "wood-shelf-ledge w-full rounded-none" }
                                }
                            }

                            section { id: "rak-koleksi", class: "w-full max-w-none mx-0 px-0 space-y-2",
                                div { class: "px-3 sm:px-5 flex items-baseline justify-between",
                                    h2 { class: "font-sans text-base sm:text-lg font-semibold text-white drop-shadow-[0_1px_3px_rgba(44,22,4,0.6)]",
                                        if is_default_showcase {
                                            "Koleksi Terbaru"
                                        } else {
                                            "Koleksi Perpustakaan ({filtered_books.len()})"
                                        }
                                    }
                                    span { class: "text-xs font-mono text-amber-100/90 tabular-nums",
                                        "{filtered_books.len()} judul"
                                    }
                                }
                                div { class: "w-full max-w-none mx-0 px-0 grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-0 sm:gap-1 items-end pb-2",
                                    for book in collection_books {
                                        {
                                            let book_id = book.id;
                                            let is_open = hovered_book_id() == Some(book_id)
                                                || (!is_manual_hover() && auto_showcase_id() == Some(book_id));
                                            rsx! {
                                                BookCard3DItem {
                                                    key: "col-{book.id}",
                                                    book,
                                                    is_open,
                                                    on_hover_enter: hover_enter_cb,
                                                    on_hover_leave: hover_leave_cb,
                                                }
                                            }
                                        }
                                    }
                                }
                                div { class: "wood-shelf-plank h-4 w-full rounded-none" }
                                div { class: "wood-shelf-ledge w-full rounded-none" }
                            }

                            if page() > 1 || filtered_books.len() >= 50 {
                                div { class: "w-full px-3 sm:px-5 pt-2 flex items-center justify-between",
                                    button {
                                        r#type: "button",
                                        class: "px-4 py-2 text-xs font-semibold bg-white/95 hover:bg-white text-[#2A1809] border border-white rounded-xl disabled:opacity-40 cursor-pointer shadow-xs transition-colors",
                                        disabled: page() <= 1,
                                        onclick: move |_| page.set((page() - 1).max(1)),
                                        "Halaman Sebelumnya"
                                    }
                                    span { class: "text-xs font-mono font-semibold text-white bg-[#2A1809]/45 px-3 py-1.5 rounded-lg border border-white/15 tabular-nums",
                                        "Halaman {page}"
                                    }
                                    button {
                                        r#type: "button",
                                        class: "px-4 py-2 text-xs font-semibold bg-white/95 hover:bg-white text-[#2A1809] border border-white rounded-xl disabled:opacity-40 cursor-pointer shadow-xs transition-colors",
                                        disabled: filtered_books.len() < 50,
                                        onclick: move |_| page.set(page() + 1),
                                        "Halaman Berikutnya"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Footer Full-Bleed
            footer { class: "w-full max-w-none mx-0 px-0 pt-2 mt-auto",
                div { class: "w-full rounded-none bg-[#FAF6EE]/95 backdrop-blur-sm border-t border-white/80 px-3 sm:px-6 py-3.5 flex flex-wrap items-center justify-between gap-3 text-xs text-stone-700 shadow-md",
                    span { "© 2026 Pustaka Literasi. Semua Hak Dilindungi." }
                    div { class: "flex flex-wrap items-center gap-4 sm:gap-5 font-medium",
                        button {
                            r#type: "button",
                            onclick: move |_| scroll_to_element("rak-koleksi"),
                            class: "hover:text-stone-950 cursor-pointer",
                            "Koleksi"
                        }
                        button {
                            r#type: "button",
                            onclick: move |_| show_filter_bar.set(true),
                            class: "hover:text-stone-950 cursor-pointer",
                            "Kategori"
                        }
                        button {
                            r#type: "button",
                            onclick: move |_| scroll_to_element("rak-rekomendasi"),
                            class: "hover:text-stone-950 cursor-pointer",
                            "Rekomendasi"
                        }
                        Link { to: Route::Loans {}, class: "hover:text-stone-950", "Peminjaman & Reservasi" }
                        Link { to: Route::Admin {}, class: "hover:text-stone-950", "Masuk" }
                    }
                }
            }
        }
    }
}
