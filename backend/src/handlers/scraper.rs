use crate::handlers::{
    admin::{AdminAppState, ScrapeJobStatus},
    crawler::{self, BookMetadata},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use serde::Serialize;
use shared::{DigitalBook, ScrapeMetadataRequest};
use sqlx::{PgPool, Row};
use std::sync::Arc;
use uuid::Uuid;

const MAX_CRAWL_DEPTH: u32 = 3;
const MAX_STORED_JOBS: usize = 100;

#[derive(Debug, Serialize)]
pub struct ScrapeAcceptedResponse {
    pub job_id: Uuid,
    pub status: String,
    pub status_url: String,
    pub message: String,
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let trimmed = input.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        trimmed.chars().take(max_chars).collect()
    }
}

async fn persist_crawled_books(
    pool: &PgPool,
    books: Vec<BookMetadata>,
) -> Result<Vec<DigitalBook>, sqlx::Error> {
    let mut inserted_books = Vec::new();

    for meta in books {
        let clean_title = truncate_chars(&meta.title, 500);
        if clean_title.is_empty() {
            continue;
        }
        let clean_author = {
            let a = truncate_chars(&meta.author, 255);
            if a.is_empty() {
                "Kontributor Akademik".to_string()
            } else {
                a
            }
        };
        let clean_genre = {
            let g = truncate_chars(&meta.genre, 128);
            if g.is_empty() {
                "Referensi".to_string()
            } else {
                g
            }
        };
        let clean_lang = {
            let l = truncate_chars(&meta.language, 10).to_lowercase();
            if l.is_empty() {
                "id".to_string()
            } else {
                l
            }
        };
        let clean_synopsis = meta.synopsis.trim().to_string();
        let clean_year = meta.published_year.clamp(1900, 2100);
        let clean_pdf = meta
            .pdf_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let clean_cover = meta
            .cover_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let clean_source = meta.source_url.trim().to_string();

        let already_exists: Option<Uuid> = if let Some(ref pdf) = clean_pdf {
            sqlx::query_scalar("SELECT id FROM books_digital WHERE pdf_url = $1 LIMIT 1")
                .bind(pdf)
                .fetch_optional(pool)
                .await?
        } else {
            sqlx::query_scalar(
                "SELECT id FROM books_digital WHERE source_url = $1 AND title = $2 LIMIT 1",
            )
            .bind(&clean_source)
            .bind(&clean_title)
            .fetch_optional(pool)
            .await?
        };

        if already_exists.is_some() {
            continue;
        }

        let row = sqlx::query(
            "INSERT INTO books_digital (
                title, author, genre, synopsis, cover_url, pdf_url,
                source_url, language, published_year, scraped_at
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
             RETURNING id, title, author, genre, isbn, synopsis, cover_url, COALESCE(pdf_url, '') AS pdf_url, total_pages, published_year, created_at",
        )
        .bind(&clean_title)
        .bind(&clean_author)
        .bind(&clean_genre)
        .bind(&clean_synopsis)
        .bind(&clean_cover)
        .bind(&clean_pdf)
        .bind(&clean_source)
        .bind(&clean_lang)
        .bind(clean_year)
        .fetch_one(pool)
        .await?;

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

    Ok(inserted_books)
}

async fn update_job_status(
    state: &AdminAppState,
    job_id: Uuid,
    status: &str,
    books_found: usize,
    inserted_books: Vec<DigitalBook>,
    message: String,
) {
    let mut jobs = state.scrape_jobs.write().await;
    if let Some(entry) = jobs.get_mut(&job_id) {
        entry.status = status.to_string();
        entry.books_found = books_found;
        entry.added_count = inserted_books.len();
        entry.books = inserted_books;
        entry.message = message;
        entry.updated_at = Utc::now();
    }
}

const DUMMY_SIBI_JSON: &str = include_str!("../../../shared/kemendikdasmen_dummy_scrape.json");

fn load_dummy_sibi_books() -> Vec<BookMetadata> {
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(DUMMY_SIBI_JSON) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("results").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| crawler::parse_sibi_record_json(item, "https://buku.kemendikdasmen.go.id"))
        .collect()
}

/// POST /api/admin/scrape
/// Validates target URL, spawns a background Recursive Domain Crawler job,
/// and returns `202 Accepted` immediately with `job_id` + polling URL.
pub async fn admin_scrape_metadata(
    State(state): State<Arc<AdminAppState>>,
    Json(payload): Json<ScrapeMetadataRequest>,
) -> Result<(StatusCode, Json<ScrapeAcceptedResponse>), (StatusCode, Json<serde_json::Value>)> {
    let target_url = if payload.use_dummy {
        "https://buku.kemendikdasmen.go.id/katalog/".to_string()
    } else {
        let start_url = crawler::validate_safe_public_url(&payload.url)
            .await
            .map_err(|err| {
                let status = if err.contains("diblokir") {
                    StatusCode::FORBIDDEN
                } else {
                    StatusCode::BAD_REQUEST
                };
                (status, Json(serde_json::json!({ "error": err })))
            })?;
        start_url.to_string()
    };

    let job_id = Uuid::new_v4();
    let use_dummy = payload.use_dummy;

    {
        let mut jobs = state.scrape_jobs.write().await;
        if jobs.len() >= MAX_STORED_JOBS {
            let removable: Vec<Uuid> = jobs
                .iter()
                .filter(|(_, job)| job.status != "running")
                .map(|(id, _)| *id)
                .take(25)
                .collect();
            for id in removable {
                jobs.remove(&id);
            }
        }
        jobs.insert(
            job_id,
            ScrapeJobStatus {
                job_id,
                target_url: target_url.clone(),
                status: "running".to_string(),
                added_count: 0,
                books_found: 0,
                message: if use_dummy {
                    "Memuat dataset dummy scrape Kemendikdasmen...".to_string()
                } else {
                    format!("Sedang merayapi domain {}...", target_url)
                },
                books: Vec::new(),
                updated_at: Utc::now(),
            },
        );
    }

    let bg_state = state.clone();
    let bg_target = target_url.clone();
    tokio::spawn(async move {
        let crawl_result = if use_dummy {
            Ok(load_dummy_sibi_books())
        } else {
            crawler::crawl(&bg_state.http_client, &bg_target, MAX_CRAWL_DEPTH).await
        };
        match crawl_result {
            Ok(found_books) => {
                let books_found = found_books.len();
                if books_found == 0 {
                    update_job_status(
                        &bg_state,
                        job_id,
                        "completed",
                        0,
                        Vec::new(),
                        "Crawling selesai, namun tidak ditemukan tautan PDF atau katalog buku pada domain target.".to_string(),
                    )
                    .await;
                    return;
                }

                match persist_crawled_books(&bg_state.pool, found_books).await {
                    Ok(inserted) => {
                        let added_count = inserted.len();
                        let msg = if added_count == 0 {
                            format!(
                                "Crawling selesai: {} buku ditemukan, semuanya sudah ada di katalog.",
                                books_found
                            )
                        } else {
                            format!(
                                "Crawling selesai: {} buku ditemukan dan {} buku baru ditambahkan ke katalog.",
                                books_found, added_count
                            )
                        };
                        update_job_status(&bg_state, job_id, "completed", books_found, inserted, msg)
                            .await;
                    }
                    Err(e) => {
                        tracing::error!("Gagal menyimpan hasil crawl job {}: {}", job_id, e);
                        update_job_status(
                            &bg_state,
                            job_id,
                            "failed",
                            books_found,
                            Vec::new(),
                            "Crawling selesai, namun gagal menyimpan hasil ke PostgreSQL.".to_string(),
                        )
                        .await;
                    }
                }
            }
            Err(err) => {
                update_job_status(&bg_state, job_id, "failed", 0, Vec::new(), err).await;
            }
        }
    });

    Ok((
        StatusCode::ACCEPTED,
        Json(ScrapeAcceptedResponse {
            job_id,
            status: "running".to_string(),
            status_url: format!("/api/admin/scrape/status/{}", job_id),
            message: format!(
                "Crawler dimulai di latar belakang untuk {}. Memeriksa progres...",
                target_url
            ),
        }),
    ))
}

/// GET /api/admin/scrape/status/:job_id
pub async fn get_scrape_status(
    State(state): State<Arc<AdminAppState>>,
    Path(job_id): Path<Uuid>,
) -> Result<Json<ScrapeJobStatus>, (StatusCode, Json<serde_json::Value>)> {
    let jobs = state.scrape_jobs.read().await;
    let Some(job) = jobs.get(&job_id) else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Job crawling tidak ditemukan." })),
        ));
    };
    Ok(Json(job.clone()))
}
