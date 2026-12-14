use crate::handlers::admin::AdminAppState;
use axum::{extract::State, http::StatusCode, Json};
use rand::Rng;
use robotstxt::DefaultMatcher;
use scraper::{Html as ScraperHtml, Selector};
use serde::Serialize;
use shared::{DigitalBook, ScrapeMetadataRequest};
use sqlx::Row;
use std::{
    collections::{HashSet, VecDeque},
    net::IpAddr,
    sync::Arc,
    time::Duration,
};
use url::Url;

const BOT_USER_AGENT: &str = "PustakaTerpaduBot";
const MAX_CRAWL_DEPTH: usize = 3;
const MAX_CRAWLED_PAGES: usize = 20;

#[derive(Debug, Serialize)]
pub struct ScrapeCrawlResponse {
    pub added_count: usize,
    pub books: Vec<DigitalBook>,
    pub message: String,
}

fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1]))
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || ((v6.segments()[0] & 0xfe00) == 0xfc00) // ULA fc00::/7
                || ((v6.segments()[0] & 0xffc0) == 0xfe80) // Link-local fe80::/10
        }
    }
}

async fn validate_safe_public_url(raw_url: &str) -> Result<Url, (StatusCode, Json<serde_json::Value>)> {
    let parsed = Url::parse(raw_url.trim()).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Format URL tidak valid." })),
        )
    })?;

    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Hanya skema http:// atau https:// yang diizinkan." })),
        ));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "URL tidak boleh menyertakan kredensial." })),
        ));
    }

    let host = parsed.host_str().unwrap_or("").to_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Host internal atau localhost tidak diizinkan." })),
        ));
    }

    let port = parsed.port_or_known_default().unwrap_or(80);
    let addrs = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| {
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": "Gagal melakukan resolusi DNS host target." })),
            )
        })?;

    let resolved: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
    if resolved.is_empty() || resolved.into_iter().any(is_disallowed_ip) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Akses ke jaringan privat atau loopback diblokir." })),
        ));
    }

    Ok(parsed)
}

/// Fetches and parses `/robots.txt` using the `robotstxt` crate.
/// Returns `Ok(true)` if allowed, `Ok(false)` if explicitly disallowed.
async fn check_robots_allowed(client: &reqwest::Client, target: &Url) -> bool {
    let mut robots_url = target.clone();
    robots_url.set_path("/robots.txt");
    robots_url.set_query(None);
    robots_url.set_fragment(None);

    let Ok(resp) = client
        .get(robots_url.as_str())
        .timeout(Duration::from_secs(6))
        .send()
        .await
    else {
        return true;
    };

    if !resp.status().is_success() {
        return true;
    }

    let Ok(robots_body) = resp.text().await else {
        return true;
    };

    let mut matcher = DefaultMatcher::default();
    matcher.one_agent_allowed_by_robots(&robots_body, BOT_USER_AGENT, target.as_str())
}

/// Polite random crawl delay between 1000ms and 2500ms between consecutive HTTP requests.
async fn apply_download_delay() {
    let delay_ms = {
        let mut rng = rand::thread_rng();
        rng.gen_range(1000..=2500)
    };
    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
}

struct ExtractedLinks {
    pdf_urls: Vec<Url>,
    subfolder_urls: Vec<Url>,
    title: String,
    author: String,
    genre: String,
    synopsis: String,
    cover_url: Option<String>,
}

fn parse_html_metadata_and_links(html_body: &str, base_url: &Url) -> ExtractedLinks {
    let document = ScraperHtml::parse_document(html_body);

    let select_meta = |name: &str| -> Option<String> {
        let sel = Selector::parse(&format!(
            "meta[name='{}'], meta[property='{}']",
            name, name
        ))
        .ok()?;
        document
            .select(&sel)
            .next()
            .and_then(|el| el.value().attr("content"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };

    let title = select_meta("og:title")
        .or_else(|| {
            let sel = Selector::parse("title").ok()?;
            document
                .select(&sel)
                .next()
                .map(|el| el.text().collect::<String>().trim().to_string())
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Dokumen Digital Terindeks".to_string());

    let author = select_meta("author")
        .or_else(|| select_meta("citation_author"))
        .unwrap_or_else(|| "Kontributor Akademik".to_string());

    let genre = select_meta("keywords")
        .and_then(|k| k.split(',').next().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Referensi".to_string());

    let synopsis = select_meta("og:description")
        .or_else(|| select_meta("description"))
        .unwrap_or_else(|| format!("Metadata diekstrak dari {}", base_url));

    let cover_url = select_meta("og:image")
        .and_then(|raw| base_url.join(&raw).ok())
        .map(|u| u.to_string());

    let mut pdf_urls = Vec::new();
    let mut subfolder_urls = Vec::new();
    let mut seen_pdfs = HashSet::new();
    let mut seen_folders = HashSet::new();

    if let Some(citation_pdf) = select_meta("citation_pdf_url") {
        if let Ok(resolved) = base_url.join(&citation_pdf) {
            if seen_pdfs.insert(resolved.to_string()) {
                pdf_urls.push(resolved);
            }
        }
    }

    let base_dir = if base_url.path().ends_with('/') {
        base_url.path().to_string()
    } else {
        match base_url.path().rsplit_once('/') {
            Some((prefix, _)) => format!("{}/", prefix),
            None => "/".to_string(),
        }
    };

    if let Ok(link_sel) = Selector::parse("a[href], iframe[src], embed[src], source[src]") {
        for el in document.select(&link_sel) {
            let raw_ref = el
                .value()
                .attr("href")
                .or_else(|| el.value().attr("src"))
                .map(str::trim)
                .unwrap_or("");

            if raw_ref.is_empty()
                || raw_ref.starts_with('#')
                || raw_ref.starts_with("mailto:")
                || raw_ref.starts_with("tel:")
                || raw_ref.starts_with("javascript:")
            {
                continue;
            }

            // `Url::join` resolves relative paths inside nested sub-folders:
            // e.g. `/buku/kelas10/matematika/bab1.pdf`, `kelas10/bab1.pdf`, `../arsip/bab2.pdf`
            let Ok(resolved) = base_url.join(raw_ref) else {
                continue;
            };

            if resolved.scheme() != "http" && resolved.scheme() != "https" {
                continue;
            }

            let path_lower = resolved.path().to_lowercase();
            if path_lower.ends_with(".pdf") {
                if seen_pdfs.insert(resolved.to_string()) {
                    pdf_urls.push(resolved);
                }
                continue;
            }

            if resolved.host_str() == base_url.host_str() && resolved.path() != base_url.path() {
                let skip_ext = [
                    ".css", ".js", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".ico",
                    ".woff", ".woff2", ".json", ".xml",
                ]
                .iter()
                .any(|ext| path_lower.ends_with(ext));

                if skip_ext {
                    continue;
                }

                let is_nested_subfolder =
                    (path_lower.ends_with('/') && path_lower.starts_with(&base_dir.to_lowercase()))
                        || path_lower.contains("/buku/")
                        || path_lower.contains("/katalog/")
                        || path_lower.contains("/kelas")
                        || path_lower.contains("/materi/")
                        || path_lower.contains("/modul/")
                        || path_lower.contains("/arsip/");

                if is_nested_subfolder && seen_folders.insert(resolved.to_string()) {
                    subfolder_urls.push(resolved);
                }
            }
        }
    }

    ExtractedLinks {
        pdf_urls,
        subfolder_urls,
        title,
        author,
        genre,
        synopsis,
        cover_url,
    }
}

fn title_from_pdf_url(pdf_url: &Url) -> String {
    pdf_url
        .path_segments()
        .and_then(|segs| segs.last())
        .map(|s| s.trim_end_matches(".pdf").trim_end_matches(".PDF"))
        .map(|s| s.replace(['-', '_'], " "))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Dokumen PDF Terindeks".to_string())
}

pub async fn admin_scrape_metadata(
    State(state): State<Arc<AdminAppState>>,
    Json(payload): Json<ScrapeMetadataRequest>,
) -> Result<(StatusCode, Json<ScrapeCrawlResponse>), (StatusCode, Json<serde_json::Value>)> {
    let start_url = validate_safe_public_url(&payload.url).await?;

    // Check robots.txt BEFORE crawling
    if !check_robots_allowed(&state.http_client, &start_url).await {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "Scraping dibatalkan: URL dilarang oleh kebijakan robots.txt target (Disallow)."
            })),
        ));
    }

    // Handle direct PDF URL cleanly
    if start_url.path().to_lowercase().ends_with(".pdf") {
        let title = title_from_pdf_url(&start_url);
        let row = sqlx::query(
            "INSERT INTO books_digital (title, author, genre, synopsis, cover_url, pdf_url, source_url)
             VALUES ($1, $2, 'Referensi', $3, NULL, $4, $4)
             RETURNING id, title, author, genre, isbn, synopsis, cover_url, pdf_url, total_pages, published_year, created_at",
        )
        .bind(&title)
        .bind(start_url.host_str().unwrap_or("Sumber Publik"))
        .bind(format!("Dokumen PDF langsung dari {}", start_url))
        .bind(start_url.as_str())
        .fetch_one(&state.pool)
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Gagal menyimpan dokumen PDF ke database." })),
            )
        })?;

        let book = DigitalBook {
            id: row.get("id"),
            title: row.get("title"),
            author: row.get("author"),
            genre: row.get("genre"),
            isbn: row.get("isbn"),
            synopsis: row.get("synopsis"),
            cover_url: row.get("cover_url"),
            pdf_url: row.get("pdf_url"),
            total_pages: row.get("total_pages"),
            published_year: row.get("published_year"),
            created_at: row.get("created_at"),
        };

        return Ok((
            StatusCode::CREATED,
            Json(ScrapeCrawlResponse {
                added_count: 1,
                books: vec![book],
                message: format!("Berhasil mengindeks PDF '{}'.", title),
            }),
        ));
    }

    // BFS sub-folder traversal with ethical 1000-2500ms delay & robots.txt verification
    let mut visited: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(Url, usize)> = VecDeque::new();
    let mut discovered_records: Vec<(String, String, String, String, Option<String>, String, String)> =
        Vec::new();
    let mut seen_pdfs: HashSet<String> = HashSet::new();

    queue.push_back((start_url.clone(), 0));

    while let Some((current_url, depth)) = queue.pop_front() {
        if visited.len() >= MAX_CRAWLED_PAGES || depth > MAX_CRAWL_DEPTH {
            continue;
        }
        if !visited.insert(current_url.to_string()) {
            continue;
        }

        if validate_safe_public_url(current_url.as_str()).await.is_err() {
            continue;
        }

        if !check_robots_allowed(&state.http_client, &current_url).await {
            tracing::info!("Dilewati sesuai robots.txt (Disallow): {}", current_url);
            continue;
        }

        // Enforce 1000ms-2500ms random DOWNLOAD_DELAY between requests
        if visited.len() > 1 {
            apply_download_delay().await;
        }

        let Ok(resp) = state
            .http_client
            .get(current_url.as_str())
            .timeout(Duration::from_secs(10))
            .send()
            .await
        else {
            continue;
        };

        if !resp.status().is_success() {
            continue;
        }

        let Ok(html_body) = resp.text().await else {
            continue;
        };

        let extracted = parse_html_metadata_and_links(&html_body, &current_url);

        for pdf_url in extracted.pdf_urls {
            let pdf_str = pdf_url.to_string();
            if !seen_pdfs.insert(pdf_str.clone()) {
                continue;
            }
            if !check_robots_allowed(&state.http_client, &pdf_url).await {
                continue;
            }

            let book_title = if discovered_records.is_empty() && depth == 0 {
                extracted.title.clone()
            } else {
                title_from_pdf_url(&pdf_url)
            };

            discovered_records.push((
                book_title,
                extracted.author.clone(),
                extracted.genre.clone(),
                extracted.synopsis.clone(),
                extracted.cover_url.clone(),
                pdf_str,
                current_url.to_string(),
            ));
        }

        if depth < MAX_CRAWL_DEPTH {
            for subfolder in extracted.subfolder_urls {
                if !visited.contains(subfolder.as_str()) {
                    queue.push_back((subfolder, depth + 1));
                }
            }
        }
    }

    if discovered_records.is_empty() {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({
                "error": "Tidak ditemukan berkas PDF pada URL atau sub-folder target."
            })),
        ));
    }

    let mut inserted_books = Vec::with_capacity(discovered_records.len());
    for (title, author, genre, synopsis, cover_url, pdf_url, source_url) in discovered_records {
        let existing: Option<uuid::Uuid> =
            sqlx::query_scalar("SELECT id FROM books_digital WHERE pdf_url = $1 LIMIT 1")
                .bind(&pdf_url)
                .fetch_optional(&state.pool)
                .await
                .unwrap_or(None);

        if existing.is_some() {
            continue;
        }

        let row = sqlx::query(
            "INSERT INTO books_digital (title, author, genre, synopsis, cover_url, pdf_url, source_url)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             RETURNING id, title, author, genre, isbn, synopsis, cover_url, pdf_url, total_pages, published_year, created_at",
        )
        .bind(&title)
        .bind(&author)
        .bind(&genre)
        .bind(&synopsis)
        .bind(&cover_url)
        .bind(&pdf_url)
        .bind(&source_url)
        .fetch_one(&state.pool)
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Gagal menyimpan hasil crawling ke PostgreSQL." })),
            )
        })?;

        inserted_books.push(DigitalBook {
            id: row.get("id"),
            title: row.get("title"),
            author: row.get("author"),
            genre: row.get("genre"),
            isbn: row.get("isbn"),
            synopsis: row.get("synopsis"),
            cover_url: row.get("cover_url"),
            pdf_url: row.get("pdf_url"),
            total_pages: row.get("total_pages"),
            published_year: row.get("published_year"),
            created_at: row.get("created_at"),
        });
    }

    let count = inserted_books.len();
    Ok((
        StatusCode::CREATED,
        Json(ScrapeCrawlResponse {
            added_count: count,
            books: inserted_books,
            message: format!(
                "Berhasil merayapi sub-folder dan menambahkan {} dokumen PDF baru.",
                count
            ),
        }),
    ))
}
