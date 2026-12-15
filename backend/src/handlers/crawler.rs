use rand::Rng;
use robotstxt::DefaultMatcher;
use scraper::{Html as ScraperHtml, Selector};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::IpAddr,
    time::Duration,
};
use url::Url;

const BOT_USER_AGENT: &str = "PustakaTerpaduBot";
const SIBI_API_ORIGIN: &str = "https://api.buku.cloudapp.web.id";
const MAX_CRAWLED_PAGES: usize = 60;
const MAX_RESULTS: usize = 80;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookMetadata {
    pub title: String,
    pub author: String,
    pub cover_url: Option<String>,
    pub pdf_url: Option<String>,
    pub source_url: String,
    pub language: String,
    pub genre: String,
    pub synopsis: String,
    pub published_year: i32,
}

#[derive(Debug, Clone)]
pub struct CrawlState {
    pub queue: VecDeque<String>,
    pub visited: HashSet<String>,
    pub base_domain: String,
    pub results: Vec<BookMetadata>,
    depths: HashMap<String, u32>,
    seen_pdfs: HashSet<String>,
}

impl CrawlState {
    pub fn new(start_url: &str) -> Result<Self, String> {
        let parsed = Url::parse(start_url.trim()).map_err(|_| "Format URL awal tidak valid.".to_string())?;
        let base_domain = parsed
            .host_str()
            .map(|h| h.to_lowercase())
            .ok_or_else(|| "URL tidak memiliki domain.".to_string())?;

        let normalized = normalize_url(&parsed);
        let mut queue = VecDeque::new();
        let mut depths = HashMap::new();
        queue.push_back(normalized.clone());
        depths.insert(normalized, 0);

        Ok(Self {
            queue,
            visited: HashSet::new(),
            base_domain,
            results: Vec::new(),
            depths,
            seen_pdfs: HashSet::new(),
        })
    }

    pub fn depth_of(&self, url: &str) -> u32 {
        self.depths.get(url).copied().unwrap_or(0)
    }

    pub fn enqueue_if_relevant(&mut self, candidate_url: &Url, next_depth: u32, max_depth: u32) -> bool {
        if next_depth > max_depth {
            return false;
        }
        if !is_same_domain(candidate_url, &self.base_domain) {
            return false;
        }
        if !is_relevant_crawl_url(candidate_url) {
            return false;
        }
        let norm = normalize_url(candidate_url);
        if self.visited.contains(&norm) || self.depths.contains_key(&norm) {
            return false;
        }
        self.depths.insert(norm.clone(), next_depth);
        self.queue.push_back(norm);
        true
    }

    pub fn push_result(&mut self, meta: BookMetadata) {
        if self.results.len() >= MAX_RESULTS {
            return;
        }
        if let Some(ref pdf) = meta.pdf_url {
            if !self.seen_pdfs.insert(pdf.clone()) {
                return;
            }
        }
        self.results.push(meta);
    }
}

fn normalize_url(url: &Url) -> String {
    let mut cloned = url.clone();
    cloned.set_fragment(None);
    cloned.to_string()
}

fn is_same_domain(url: &Url, base_domain: &str) -> bool {
    url.host_str()
        .map(|h| h.eq_ignore_ascii_case(base_domain))
        .unwrap_or(false)
}

pub fn is_pdf_url(url: &Url) -> bool {
    let path_lower = url.path().to_lowercase();
    path_lower.ends_with(".pdf")
}

pub fn is_detail_book_url(url: &Url) -> bool {
    let path_lower = url.path().to_lowercase();
    path_lower.contains("/buku/") || path_lower.contains("/detail/") || path_lower.contains("/book/")
}

pub fn is_relevant_crawl_url(url: &Url) -> bool {
    if url.scheme() != "http" && url.scheme() != "https" {
        return false;
    }
    let path_lower = url.path().to_lowercase();
    let skip_ext = [
        ".css", ".js", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".ico", ".woff",
        ".woff2", ".ttf", ".json", ".xml", ".zip", ".mp4", ".mp3",
    ];
    if skip_ext.iter().any(|ext| path_lower.ends_with(ext)) {
        return false;
    }
    if path_lower.ends_with(".pdf") {
        return true;
    }
    path_lower.contains("katalog")
        || path_lower.contains("catalog")
        || path_lower.contains("/buku")
        || path_lower.contains("/detail")
        || path_lower.contains("/koleksi")
        || path_lower.contains("/materi")
        || path_lower.contains("/modul")
        || path_lower.contains("/arsip")
        || path_lower.contains("/pustaka")
        || path_lower.contains("/ebook")
        || path_lower.contains("/e-book")
        || path_lower.contains("/repository")
        || path_lower.contains("/dokumen")
        || path_lower.contains("/book")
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
                || ((v6.segments()[0] & 0xfe00) == 0xfc00)
                || ((v6.segments()[0] & 0xffc0) == 0xfe80)
        }
    }
}

pub async fn validate_safe_public_url(raw_url: &str) -> Result<Url, String> {
    let parsed = Url::parse(raw_url.trim()).map_err(|_| "Format URL tidak valid.".to_string())?;

    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("Hanya skema http:// atau https:// yang diizinkan.".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL tidak boleh menyertakan kredensial.".to_string());
    }

    let host = parsed.host_str().unwrap_or("").to_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err("Host internal atau localhost tidak diizinkan.".to_string());
    }

    let port = parsed.port_or_known_default().unwrap_or(80);
    let addrs = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| "Gagal melakukan resolusi DNS host target.".to_string())?;

    let resolved: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
    if resolved.is_empty() || resolved.into_iter().any(is_disallowed_ip) {
        return Err("Akses ke jaringan privat atau loopback diblokir.".to_string());
    }

    Ok(parsed)
}

async fn check_robots_allowed(
    client: &reqwest::Client,
    target: &Url,
    robots_cache: &mut HashMap<String, Option<String>>,
) -> bool {
    let origin = format!(
        "{}://{}",
        target.scheme(),
        target.host_str().unwrap_or_default()
    );

    let body_opt = if let Some(cached) = robots_cache.get(&origin) {
        cached.clone()
    } else {
        let mut robots_url = target.clone();
        robots_url.set_path("/robots.txt");
        robots_url.set_query(None);
        robots_url.set_fragment(None);

        let fetched = match client
            .get(robots_url.as_str())
            .timeout(Duration::from_secs(6))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => resp.text().await.ok(),
            _ => None,
        };
        robots_cache.insert(origin, fetched.clone());
        fetched
    };

    let Some(robots_body) = body_opt else {
        return true;
    };

    let mut matcher = DefaultMatcher::default();
    matcher.one_agent_allowed_by_robots(&robots_body, BOT_USER_AGENT, target.as_str())
}

async fn apply_download_delay() {
    let delay_ms: u64 = {
        let mut rng = rand::thread_rng();
        rng.gen_range(1000..=2000)
    };
    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
}

pub fn title_from_pdf_url(pdf_url: &Url) -> String {
    pdf_url
        .path_segments()
        .and_then(|mut segs| segs.next_back())
        .map(|s| s.trim_end_matches(".pdf").trim_end_matches(".PDF"))
        .map(|s| s.replace(['-', '_'], " "))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Dokumen PDF Terindeks".to_string())
}

#[derive(Debug, Clone)]
pub struct ParsedHtmlPage {
    pub title: String,
    pub author: String,
    pub cover_url: Option<String>,
    pub synopsis: String,
    pub genre: String,
    pub language: String,
    pub pdf_links: Vec<Url>,
    pub nav_links: Vec<Url>,
}

/// Strictly synchronous HTML parser so non-Send `scraper::Html` never crosses `.await`.
pub fn parse_html_page(html_body: &str, base_url: &Url) -> ParsedHtmlPage {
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

    let h1_title = Selector::parse("h1").ok().and_then(|sel| {
        document
            .select(&sel)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .filter(|s| !s.is_empty())
    });

    let tag_title = Selector::parse("title").ok().and_then(|sel| {
        document
            .select(&sel)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .filter(|s| !s.is_empty())
    });

    let title = select_meta("og:title")
        .or(h1_title)
        .or(tag_title)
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
        .unwrap_or_else(|| format!("Diekstrak dari {}", base_url));

    let cover_url = select_meta("og:image")
        .and_then(|raw| base_url.join(&raw).ok())
        .map(|u| u.to_string());

    let language = Selector::parse("html")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .next()
                .and_then(|el| el.value().attr("lang"))
                .map(|s| s.split('-').next().unwrap_or("id").to_lowercase())
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "id".to_string());

    let mut pdf_links = Vec::new();
    let mut nav_links = Vec::new();
    let mut seen_pdfs = HashSet::new();
    let mut seen_nav = HashSet::new();

    if let Some(citation_pdf) = select_meta("citation_pdf_url") {
        if let Ok(resolved) = base_url.join(&citation_pdf) {
            if seen_pdfs.insert(resolved.to_string()) {
                pdf_links.push(resolved);
            }
        }
    }

    if let Ok(sel) = Selector::parse("a[href], iframe[src], embed[src], source[src]") {
        for el in document.select(&sel) {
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

            let Ok(resolved) = base_url.join(raw_ref) else {
                continue;
            };
            if resolved.scheme() != "http" && resolved.scheme() != "https" {
                continue;
            }

            if is_pdf_url(&resolved) {
                if seen_pdfs.insert(resolved.to_string()) {
                    pdf_links.push(resolved);
                }
            } else if el.value().name() == "a" && seen_nav.insert(resolved.to_string()) {
                nav_links.push(resolved);
            }
        }
    }

    ParsedHtmlPage {
        title,
        author,
        cover_url,
        synopsis,
        genre,
        language,
        pdf_links,
        nav_links,
    }
}

fn is_sibi_domain(host: &str) -> bool {
    let lower = host.to_lowercase();
    lower == "buku.kemendikdasmen.go.id"
        || lower == "buku.kemendikbud.go.id"
        || (lower.ends_with(".kemendikdasmen.go.id") && lower.contains("buku"))
}

fn sibi_catalog_slug_set(segment: &str) -> bool {
    matches!(
        segment.to_lowercase().as_str(),
        "katalog"
            | "daftar-katalog"
            | "buku-kurikulum-merdeka"
            | "buku-teks-k13"
            | "buku-teks"
            | "buku-nonteks"
            | "buku-sekolah-penggerak"
            | "pendidikan-khusus"
            | "paud"
    )
}

pub fn parse_sibi_record_json(record: &Value, web_origin: &str) -> Option<BookMetadata> {
    let obj = record.as_object()?;
    let title = obj
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let slug = obj
        .get("slug")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?;

    let attachment = obj
        .get("attachment")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)?;

    let writer = obj
        .get("writer")
        .or_else(|| obj.get("editor"))
        .or_else(|| obj.get("publisher"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Pusat Perbukuan Kemendikdasmen")
        .to_string();

    let cover_url = obj
        .get("image")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    let genre = obj
        .get("subject")
        .and_then(|v| v.as_str())
        .map(|s| s.replace(['_', '-'], " ").trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Pendidikan".to_string());

    let synopsis = obj
        .get("description")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Buku elektronik resmi Katalog SIBI Kemendikdasmen.")
        .to_string();

    let published_year = obj
        .get("published_year")
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        })
        .map(|y| y as i32)
        .unwrap_or(2024);

    Some(BookMetadata {
        title,
        author: writer,
        cover_url,
        pdf_url: Some(attachment),
        source_url: format!("{}/katalog/{}", web_origin.trim_end_matches('/'), slug),
        language: "id".to_string(),
        genre,
        synopsis,
        published_year,
    })
}

async fn try_sibi_api_crawl(
    client: &reqwest::Client,
    start_url: &Url,
    state: &mut CrawlState,
) -> bool {
    let web_origin = format!(
        "{}://{}",
        start_url.scheme(),
        start_url.host_str().unwrap_or("buku.kemendikdasmen.go.id")
    );

    let segments: Vec<&str> = start_url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    if let Some(last) = segments.last() {
        if !sibi_catalog_slug_set(last) {
            let detail_url = format!("{}/api/catalogue/getDetails?slug={}", SIBI_API_ORIGIN, last);
            if let Ok(resp) = client
                .get(&detail_url)
                .header("Accept", "application/json")
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<Value>().await {
                        if let Some(record) = json.get("results") {
                            if let Some(meta) = parse_sibi_record_json(record, &web_origin) {
                                state.push_result(meta);
                                return true;
                            }
                        }
                    }
                }
            }
        }
    }

    let endpoints = [
        "/api/catalogue/getTextBooks?limit=25&offset=0",
        "/api/catalogue/getNonTextBooks?limit=15&offset=0",
        "/api/catalogue/getBooks?limit=40&offset=0",
    ];

    let mut found_any = false;
    for ep in endpoints {
        let api_url = format!("{}{}", SIBI_API_ORIGIN, ep);
        if let Ok(resp) = client
            .get(&api_url)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(10))
            .send()
            .await
        {
            if !resp.status().is_success() {
                continue;
            }
            if let Ok(json) = resp.json::<Value>().await {
                if let Some(items) = json.get("results").and_then(|v| v.as_array()) {
                    for item in items {
                        if let Some(meta) = parse_sibi_record_json(item, &web_origin) {
                            state.push_result(meta);
                            found_any = true;
                        }
                    }
                }
            }
        }
        if !state.results.is_empty() && ep.contains("getNonTextBooks") {
            break;
        }
    }

    found_any
}

async fn try_generic_json_api(
    client: &reqwest::Client,
    start_url: &Url,
    state: &mut CrawlState,
) -> bool {
    let origin = format!(
        "{}://{}",
        start_url.scheme(),
        start_url.host_str().unwrap_or_default()
    );
    let candidates = [format!("{}/api/books", origin), format!("{}/api/catalog", origin)];

    let mut found_any = false;
    for api_url in candidates {
        if validate_safe_public_url(&api_url).await.is_err() {
            continue;
        }
        let Ok(resp) = client
            .get(&api_url)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(6))
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let is_json = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_lowercase().contains("application/json"))
            .unwrap_or(false);
        if !is_json {
            continue;
        }
        let Ok(json) = resp.json::<Value>().await else {
            continue;
        };

        let array_opt = json
            .as_array()
            .or_else(|| json.get("results").and_then(|v| v.as_array()))
            .or_else(|| json.get("data").and_then(|v| v.as_array()))
            .or_else(|| json.get("items").and_then(|v| v.as_array()));

        let Some(items) = array_opt else {
            continue;
        };

        for item in items {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let Some(title) = obj
                .get("title")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let pdf_str = obj
                .get("pdf_url")
                .or_else(|| obj.get("attachment"))
                .or_else(|| obj.get("pdf"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());

            if let Some(pdf) = pdf_str {
                let author = obj
                    .get("author")
                    .or_else(|| obj.get("writer"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Kontributor Akademik")
                    .to_string();
                let cover = obj
                    .get("cover_url")
                    .or_else(|| obj.get("image"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
                let genre = obj
                    .get("genre")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Referensi")
                    .to_string();
                let synopsis = obj
                    .get("synopsis")
                    .or_else(|| obj.get("description"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let published_year = obj
                    .get("published_year")
                    .or_else(|| obj.get("year"))
                    .and_then(|v| {
                        v.as_i64()
                            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
                    })
                    .map(|y| y as i32)
                    .unwrap_or(2025);

                state.push_result(BookMetadata {
                    title: title.to_string(),
                    author,
                    cover_url: cover,
                    pdf_url: Some(pdf.to_string()),
                    source_url: api_url.clone(),
                    language: "id".to_string(),
                    genre,
                    synopsis,
                    published_year,
                });
                found_any = true;
            } else if let Some(detail_href) = obj.get("url").and_then(|v| v.as_str()) {
                if let Ok(resolved) = start_url.join(detail_href) {
                    state.enqueue_if_relevant(&resolved, 1, 3);
                }
            }
        }
        if found_any {
            break;
        }
    }
    found_any
}

/// Priority 1: Direct JSON API (SIBI Kemendikdasmen & generic `/api/books`, `/api/catalog`).
/// Priority 2: Recursive Domain BFS Crawler (`robots.txt` compliant, 1-2s delay, max_depth).
pub async fn crawl(
    client: &reqwest::Client,
    start_url: &str,
    max_depth: u32,
) -> Result<Vec<BookMetadata>, String> {
    let parsed_start = validate_safe_public_url(start_url).await?;
    let mut state = CrawlState::new(parsed_start.as_str())?;
    let mut robots_cache: HashMap<String, Option<String>> = HashMap::new();

    if !check_robots_allowed(client, &parsed_start, &mut robots_cache).await {
        return Err("Scraping dibatalkan: URL dilarang oleh kebijakan robots.txt target (Disallow).".to_string());
    }

    // Priority 1: Direct JSON API for dynamic catalog sites (e.g. buku.kemendikdasmen.go.id)
    if is_sibi_domain(&state.base_domain) && try_sibi_api_crawl(client, &parsed_start, &mut state).await {
        return Ok(state.results);
    }

    if !is_pdf_url(&parsed_start) && try_generic_json_api(client, &parsed_start, &mut state).await {
        return Ok(state.results);
    }

    // Priority 2: Recursive BFS HTML + PDF crawl across same domain
    while let Some(current_str) = state.queue.pop_front() {
        if state.visited.len() >= MAX_CRAWLED_PAGES || state.results.len() >= MAX_RESULTS {
            break;
        }
        if !state.visited.insert(current_str.clone()) {
            continue;
        }

        let depth = state.depth_of(&current_str);
        if depth > max_depth {
            continue;
        }

        let Ok(current_url) = validate_safe_public_url(&current_str).await else {
            continue;
        };

        if !check_robots_allowed(client, &current_url, &mut robots_cache).await {
            tracing::info!("Dilewati sesuai robots.txt (Disallow): {}", current_url);
            continue;
        }

        if state.visited.len() > 1 {
            apply_download_delay().await;
        }

        let Ok(resp) = client
            .get(current_url.as_str())
            .timeout(Duration::from_secs(12))
            .send()
            .await
        else {
            continue;
        };

        if resp.status() != reqwest::StatusCode::OK {
            continue;
        }

        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();

        if is_pdf_url(&current_url) || content_type.contains("application/pdf") {
            let title = title_from_pdf_url(&current_url);
            let author = current_url
                .host_str()
                .unwrap_or("Sumber Publik")
                .to_string();
            state.push_result(BookMetadata {
                title,
                author,
                cover_url: None,
                pdf_url: Some(current_url.to_string()),
                source_url: current_url.to_string(),
                language: "id".to_string(),
                genre: "Referensi".to_string(),
                synopsis: format!("Dokumen PDF langsung dari {}", current_url),
                published_year: 2025,
            });
            continue;
        }

        let Ok(html_body) = resp.text().await else {
            continue;
        };

        let parsed_page = parse_html_page(&html_body, &current_url);
        let is_detail = is_detail_book_url(&current_url);

        for pdf_url in &parsed_page.pdf_links {
            if !check_robots_allowed(client, pdf_url, &mut robots_cache).await {
                continue;
            }
            let title = if is_detail || parsed_page.pdf_links.len() == 1 {
                parsed_page.title.clone()
            } else {
                title_from_pdf_url(pdf_url)
            };
            state.push_result(BookMetadata {
                title,
                author: parsed_page.author.clone(),
                cover_url: parsed_page.cover_url.clone(),
                pdf_url: Some(pdf_url.to_string()),
                source_url: current_url.to_string(),
                language: parsed_page.language.clone(),
                genre: parsed_page.genre.clone(),
                synopsis: parsed_page.synopsis.clone(),
                published_year: 2025,
            });
        }

        if depth < max_depth {
            for nav_url in parsed_page.nav_links {
                state.enqueue_if_relevant(&nav_url, depth + 1, max_depth);
            }
        }
    }

    Ok(state.results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crawl_state_filters_same_domain_and_relevant_patterns() {
        let mut state = CrawlState::new("https://buku.kemendikdasmen.go.id/katalog/").unwrap();
        assert_eq!(state.base_domain, "buku.kemendikdasmen.go.id");
        assert_eq!(state.queue.len(), 1);

        let same_detail = Url::parse("https://buku.kemendikdasmen.go.id/buku/matematika-x").unwrap();
        assert!(state.enqueue_if_relevant(&same_detail, 1, 3));

        let external = Url::parse("https://example.com/buku/matematika-x").unwrap();
        assert!(!state.enqueue_if_relevant(&external, 1, 3));

        let asset = Url::parse("https://buku.kemendikdasmen.go.id/buku/cover.png").unwrap();
        assert!(!state.enqueue_if_relevant(&asset, 1, 3));

        let too_deep = Url::parse("https://buku.kemendikdasmen.go.id/detail/ipa").unwrap();
        assert!(!state.enqueue_if_relevant(&too_deep, 4, 3));
    }

    #[test]
    fn parse_html_page_extracts_detail_metadata_and_pdf_embeds() {
        let html = r#"
        <html lang="id">
          <head>
            <title>Fallback Title</title>
            <meta property="og:title" content="Algoritma &amp; Pemrograman" />
            <meta name="author" content="Rinaldi Munir" />
            <meta property="og:image" content="/covers/algo.jpg" />
          </head>
          <body>
            <h1>Algoritma &amp; Pemrograman</h1>
            <a href="/katalog/struktur-data">Katalog Lain</a>
            <a href="/files/algoritma.pdf">Unduh PDF</a>
            <iframe src="https://cdn.example.org/viewer/bab2.pdf"></iframe>
          </body>
        </html>
        "#;
        let base = Url::parse("https://pustaka.example.id/buku/algoritma").unwrap();
        let parsed = parse_html_page(html, &base);
        assert_eq!(parsed.title, "Algoritma & Pemrograman");
        assert_eq!(parsed.author, "Rinaldi Munir");
        assert_eq!(
            parsed.cover_url.as_deref(),
            Some("https://pustaka.example.id/covers/algo.jpg")
        );
        assert_eq!(parsed.pdf_links.len(), 2);
        assert_eq!(parsed.nav_links.len(), 1);
    }

    #[test]
    fn parse_sibi_record_json_builds_book_metadata() {
        let sample = serde_json::json!({
            "title": "Informatika Kelas X",
            "slug": "informatika-kelas-x",
            "writer": "Mushthofa",
            "subject": "informatika",
            "image": "https://static.buku.cloudapp.web.id/cover.png",
            "attachment": "https://static.buku.cloudapp.web.id/informatika-x.pdf",
            "published_year": 2023
        });
        let meta = parse_sibi_record_json(&sample, "https://buku.kemendikdasmen.go.id").unwrap();
        assert_eq!(meta.title, "Informatika Kelas X");
        assert_eq!(meta.author, "Mushthofa");
        assert_eq!(
            meta.pdf_url.as_deref(),
            Some("https://static.buku.cloudapp.web.id/informatika-x.pdf")
        );
    }
}
