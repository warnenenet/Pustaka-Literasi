mod handlers;

use axum::{
    body::Body,
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{Duration, NaiveDate, Utc};
use handlers::{
    admin::{
        auth_login, auth_setup, auth_status, ensure_super_admin_exists, require_admin_middleware,
        require_staff_middleware, reset_system_handler, verify_staff_headers, AdminAppState,
    },
    scraper::{admin_scrape_metadata, get_scrape_status},
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use shared::{
    CreateDigitalBookRequest, CreateLoanRequest, CreatePhysicalBookRequest,
    CreateReservationRequest, CreateUserRequest, DigitalBook, LibraryUser, LmsSyncUsersRequest,
    LmsSyncUsersResponse, LoanRecord, PhysicalBook, ReservationRecord,
};
use sqlx::{postgres::PgPoolOptions, Row};
use std::{collections::HashMap, net::SocketAddr, sync::Arc};
use tokio::sync::RwLock;
use tower_http::{
    cors::{Any, CorsLayer},
    services::ServeDir,
};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct BookFilterQuery {
    genre: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct EmbedQuery {
    token: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct EmbedClaims {
    sub: String,
    book_id: Option<String>,
    exp: usize,
}

fn generate_ephemeral_jwt_secret() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn resolve_database_url() -> Option<String> {
    if let Ok(url) = std::env::var("DATABASE_URL") {
        let trimmed = url.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }

    let host = std::env::var("POSTGRES_HOST")
        .or_else(|_| std::env::var("PGHOST"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;

    let user = std::env::var("POSTGRES_USER")
        .or_else(|_| std::env::var("PGUSER"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "pustaka".to_string());

    let password = std::env::var("POSTGRES_PASSWORD")
        .or_else(|_| std::env::var("PGPASSWORD"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;

    let port = std::env::var("POSTGRES_PORT")
        .or_else(|_| std::env::var("PGPORT"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "5432".to_string());

    let db = std::env::var("POSTGRES_DB")
        .or_else(|_| std::env::var("PGDATABASE"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "pustaka_db".to_string());

    Some(format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db
    ))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let Some(database_url) = resolve_database_url() else {
        tracing::error!(
            "DATABASE_URL belum diset. Jalankan lewat `docker compose up -d --build` (sudah termasuk container PostgreSQL) atau set env `DATABASE_URL=postgres://user:pass@host:5432/db`."
        );
        return Err("DATABASE_URL wajib diset sebelum menjalankan server".into());
    };

    let jwt_secret = std::env::var("JWT_SECRET")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(generate_ephemeral_jwt_secret);

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("../migrations").run(&pool).await?;

    // Database bersih saat pertama dijalankan (zero dummy data);
    // Hanya membuat 1 Super Admin dari ADMIN_USERNAME & ADMIN_PASSWORD jika tabel users kosong.
    ensure_super_admin_exists(&pool).await?;

    let state = Arc::new(AdminAppState {
        pool,
        jwt_secret,
        http_client: reqwest::Client::builder()
            .user_agent("PustakaTerpaduBot/1.0")
            .redirect(reqwest::redirect::Policy::none())
            .build()?,
        scrape_jobs: Arc::new(RwLock::new(HashMap::new())),
    });

    let admin_routes = Router::new()
        .route("/books", post(create_digital_book))
        .route("/books/:id", delete(delete_digital_book))
        .route("/scrape", post(admin_scrape_metadata))
        .route("/scrape/status/:job_id", get(get_scrape_status))
        .route("/reset-system", post(reset_system_handler))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_admin_middleware,
        ));

    let staff_routes = Router::new()
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/loans/:id/return", post(return_loan))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_staff_middleware,
        ));

    let lms_routes = Router::new()
        .route("/sync-users", post(lms_sync_users))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_api_key_middleware,
        ));

    let spa_service = ServeDir::new("dist").fallback(get(spa_fallback_handler));

    let app = Router::new()
        .route("/pdfium.js", get(serve_pdfium_js))
        .route("/pdfium.wasm", get(serve_pdfium_wasm))
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/setup", post(auth_setup))
        .route("/api/auth/login", post(auth_login))
        .route("/api/books/digital", get(list_digital_books))
        .route("/api/books/digital/:id", get(get_digital_book))
        .route(
            "/api/books/physical",
            get(list_physical_books).post(create_physical_book),
        )
        .route("/api/loans", get(list_loans).post(create_loan))
        .route(
            "/api/reservations",
            get(list_reservations).post(create_reservation),
        )
        .merge(staff_routes)
        .nest("/api/admin", admin_routes)
        .nest("/api/v1/lms", lms_routes)
        .route("/embed/book/:id", get(embed_book_iframe))
        .fallback_service(spa_service)
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Server Production Pustaka Literasi berjalan di http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn serve_pdfium_js(method: Method) -> Response {
    serve_dist_binary(method, "pdfium.js", "application/javascript; charset=utf-8").await
}

async fn serve_pdfium_wasm(method: Method) -> Response {
    serve_dist_binary(method, "pdfium.wasm", "application/wasm").await
}

async fn serve_dist_binary(
    method: Method,
    rel_path: &str,
    content_type: &'static str,
) -> Response {
    let candidates = [
        format!("dist/{}", rel_path),
        format!("frontend/dist/{}", rel_path),
    ];

    for candidate in candidates {
        if method == Method::HEAD {
            if let Ok(meta) = tokio::fs::metadata(&candidate).await {
                if meta.is_file() {
                    return Response::builder()
                        .status(StatusCode::OK)
                        .header(header::CONTENT_TYPE, content_type)
                        .header(header::CACHE_CONTROL, "public, max-age=3600")
                        .header(header::CONTENT_LENGTH, meta.len().to_string())
                        .body(Body::empty())
                        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
                }
            }
        } else if let Ok(bytes) = tokio::fs::read(&candidate).await {
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type)
                .header(header::CACHE_CONTROL, "public, max-age=3600")
                .header(header::CONTENT_LENGTH, bytes.len().to_string())
                .body(Body::from(bytes))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
    }

    (
        StatusCode::NOT_FOUND,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        format!("{} tidak ditemukan di server.", rel_path),
    )
        .into_response()
}

fn is_static_asset_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if lower.starts_with("/api/")
        || lower.starts_with("/assets/")
        || lower.starts_with("/wasm/")
        || lower == "/pdfium.js"
        || lower == "/pdfium.wasm"
    {
        return true;
    }

    [
        ".js", ".mjs", ".wasm", ".css", ".map", ".png", ".jpg", ".jpeg", ".webp", ".svg", ".ico",
        ".json", ".woff", ".woff2", ".ttf",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

async fn spa_fallback_handler(uri: Uri) -> Response {
    if is_static_asset_path(uri.path()) {
        return (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "Asset tidak ditemukan.",
        )
            .into_response();
    }

    match tokio::fs::read_to_string("dist/index.html").await {
        Ok(html) => (StatusCode::OK, Html(html)).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "dist/index.html tidak ditemukan.",
        )
            .into_response(),
    }
}

async fn require_api_key_middleware(
    State(state): State<Arc<AdminAppState>>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let raw_key = headers
        .get("X-API-Key")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let mut hasher = Sha256::new();
    hasher.update(raw_key.as_bytes());
    let key_hash = hex::encode(hasher.finalize());

    let valid = sqlx::query(
        "UPDATE api_keys SET last_used_at = NOW() WHERE key_hash = $1 AND is_revoked = FALSE RETURNING id",
    )
    .bind(&key_hash)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if valid.is_none() {
        return Err(StatusCode::UNAUTHORIZED);
    }

    Ok(next.run(request).await)
}

async fn list_digital_books(
    State(state): State<Arc<AdminAppState>>,
    Query(params): Query<BookFilterQuery>,
) -> Result<Json<Vec<DigitalBook>>, StatusCode> {
    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(12).clamp(1, 50);
    let offset = (page - 1) * per_page;

    let order_clause = match params.sort.as_deref() {
        Some("za") => "ORDER BY title DESC",
        _ => "ORDER BY title ASC",
    };

    let sql = format!(
        "SELECT id, title, author, genre, isbn, synopsis, cover_url, COALESCE(pdf_url, '') AS pdf_url, total_pages, published_year, created_at
         FROM books_digital
         WHERE ($1::text IS NULL OR genre = $1)
           AND ($2::text IS NULL OR title ILIKE '%' || $2 || '%' OR author ILIKE '%' || $2 || '%')
         {} LIMIT $3 OFFSET $4",
        order_clause
    );

    let genre_filter = params.genre.filter(|g| !g.is_empty() && g != "Semua");
    let query_filter = params
        .q
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let rows = sqlx::query(&sql)
        .bind(genre_filter)
        .bind(query_filter)
        .bind(per_page)
        .bind(offset)
        .fetch_all(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let books = rows
        .into_iter()
        .map(|row| DigitalBook {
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
        })
        .collect();

    Ok(Json(books))
}

async fn get_digital_book(
    State(state): State<Arc<AdminAppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<DigitalBook>, StatusCode> {
    let row = sqlx::query(
        "SELECT id, title, author, genre, isbn, synopsis, cover_url, COALESCE(pdf_url, '') AS pdf_url, total_pages, published_year, created_at
         FROM books_digital WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(DigitalBook {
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
    }))
}

async fn list_physical_books(
    State(state): State<Arc<AdminAppState>>,
) -> Result<Json<Vec<PhysicalBook>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT id, title, author, genre, isbn, shelf_code, total_copies, available_copies
         FROM books_physical ORDER BY title ASC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(
        rows.into_iter()
            .map(|r| PhysicalBook {
                id: r.get("id"),
                title: r.get("title"),
                author: r.get("author"),
                genre: r.get("genre"),
                isbn: r.get("isbn"),
                shelf_code: r.get("shelf_code"),
                total_copies: r.get("total_copies"),
                available_copies: r.get("available_copies"),
            })
            .collect(),
    ))
}

async fn create_digital_book(
    State(state): State<Arc<AdminAppState>>,
    Json(payload): Json<CreateDigitalBookRequest>,
) -> Result<(StatusCode, Json<DigitalBook>), (StatusCode, Json<serde_json::Value>)> {
    let title = payload.title.trim().to_string();
    let author = payload.author.trim().to_string();
    let genre = if payload.genre.trim().is_empty() {
        "Referensi".to_string()
    } else {
        payload.genre.trim().to_string()
    };
    if title.is_empty() || author.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Judul dan penulis buku wajib diisi." })),
        ));
    }
    let pdf_url = payload
        .pdf_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let cover_url = payload
        .cover_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let synopsis = payload.synopsis.unwrap_or_default().trim().to_string();
    let total_pages = payload.total_pages.unwrap_or(1).max(1);
    let published_year = payload.published_year.unwrap_or(2025).clamp(1900, 2100);

    let row = sqlx::query(
        "INSERT INTO books_digital (title, author, genre, isbn, synopsis, cover_url, pdf_url, total_pages, published_year)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id, title, author, genre, isbn, synopsis, cover_url, COALESCE(pdf_url, '') AS pdf_url, total_pages, published_year, created_at",
    )
    .bind(&title)
    .bind(&author)
    .bind(&genre)
    .bind(payload.isbn.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
    .bind(&synopsis)
    .bind(cover_url)
    .bind(pdf_url)
    .bind(total_pages)
    .bind(published_year)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Gagal menambahkan buku digital ke basis data." })),
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(DigitalBook {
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
        }),
    ))
}

async fn delete_digital_book(
    State(state): State<Arc<AdminAppState>>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    let result = sqlx::query("DELETE FROM books_digital WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn create_physical_book(
    State(state): State<Arc<AdminAppState>>,
    headers: HeaderMap,
    Json(payload): Json<CreatePhysicalBookRequest>,
) -> Result<(StatusCode, Json<PhysicalBook>), (StatusCode, Json<serde_json::Value>)> {
    verify_staff_headers(&headers, &state.jwt_secret).map_err(|status| {
        (
            status,
            Json(serde_json::json!({ "error": "Autentikasi staf diperlukan." })),
        )
    })?;
    let title = payload.title.trim().to_string();
    let author = payload.author.trim().to_string();
    let isbn = payload.isbn.trim().to_string();
    let shelf_code = payload.shelf_code.trim().to_string();
    let genre = if payload.genre.trim().is_empty() {
        "Referensi".to_string()
    } else {
        payload.genre.trim().to_string()
    };
    if title.is_empty() || author.is_empty() || isbn.is_empty() || shelf_code.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Judul, penulis, ISBN, dan kode rak wajib diisi." })),
        ));
    }
    let copies = payload.total_copies.max(1);
    let r = sqlx::query(
        "INSERT INTO books_physical (title, author, genre, isbn, shelf_code, total_copies, available_copies)
         VALUES ($1, $2, $3, $4, $5, $6, $6)
         RETURNING id, title, author, genre, isbn, shelf_code, total_copies, available_copies",
    )
    .bind(&title)
    .bind(&author)
    .bind(&genre)
    .bind(&isbn)
    .bind(&shelf_code)
    .bind(copies)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| {
        (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "ISBN buku fisik sudah terdaftar." })),
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(PhysicalBook {
            id: r.get("id"),
            title: r.get("title"),
            author: r.get("author"),
            genre: r.get("genre"),
            isbn: r.get("isbn"),
            shelf_code: r.get("shelf_code"),
            total_copies: r.get("total_copies"),
            available_copies: r.get("available_copies"),
        }),
    ))
}

async fn list_users(State(state): State<Arc<AdminAppState>>) -> Result<Json<Vec<LibraryUser>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT id, full_name, email, role FROM users WHERE is_active = TRUE ORDER BY full_name ASC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(
        rows.into_iter()
            .map(|r| LibraryUser {
                id: r.get("id"),
                full_name: r.get("full_name"),
                email: r.get("email"),
                role: r.get("role"),
            })
            .collect(),
    ))
}

async fn create_user(
    State(state): State<Arc<AdminAppState>>,
    Json(payload): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<LibraryUser>), (StatusCode, Json<serde_json::Value>)> {
    let full_name = payload.full_name.trim().to_string();
    let email = payload.email.trim().to_lowercase();
    let role = match payload.role.as_deref() {
        Some("librarian") => "librarian",
        _ => "member",
    };
    if full_name.is_empty() || email.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Nama lengkap dan email anggota wajib diisi." })),
        ));
    }

    let r = sqlx::query(
        "INSERT INTO users (full_name, email, role) VALUES ($1, $2, $3)
         RETURNING id, full_name, email, role",
    )
    .bind(&full_name)
    .bind(&email)
    .bind(role)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| {
        (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "Email anggota sudah terdaftar." })),
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(LibraryUser {
            id: r.get("id"),
            full_name: r.get("full_name"),
            email: r.get("email"),
            role: r.get("role"),
        }),
    ))
}

async fn list_loans(State(state): State<Arc<AdminAppState>>) -> Result<Json<Vec<LoanRecord>>, StatusCode> {
    let today = Utc::now().date_naive();
    let rows = sqlx::query(
        "SELECT l.id, l.user_id, u.full_name AS user_name, l.book_physical_id, bp.title AS book_title,
                l.borrowed_at, l.due_date, l.returned_at, l.status
         FROM loans l
         JOIN users u ON u.id = l.user_id
         JOIN books_physical bp ON bp.id = l.book_physical_id
         ORDER BY l.borrowed_at DESC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let loans = rows
        .into_iter()
        .map(|r| {
            let due_date: NaiveDate = r.get("due_date");
            let returned_at: Option<NaiveDate> = r.get("returned_at");
            let status: String = r.get("status");

            let computed_status = if returned_at.is_none() && today > due_date {
                "overdue".to_string()
            } else {
                status
            };

            LoanRecord {
                id: r.get("id"),
                user_id: r.get("user_id"),
                user_name: r.get("user_name"),
                book_physical_id: r.get("book_physical_id"),
                book_title: r.get("book_title"),
                borrowed_at: r.get("borrowed_at"),
                due_date,
                returned_at,
                status: computed_status,
            }
        })
        .collect();

    Ok(Json(loans))
}

async fn create_loan(
    State(state): State<Arc<AdminAppState>>,
    headers: HeaderMap,
    Json(payload): Json<CreateLoanRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    verify_staff_headers(&headers, &state.jwt_secret)?;
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let updated = sqlx::query(
        "UPDATE books_physical SET available_copies = available_copies - 1
         WHERE id = $1 AND available_copies > 0 RETURNING id",
    )
    .bind(payload.book_physical_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if updated.is_none() {
        return Err(StatusCode::CONFLICT);
    }

    let due_date = Utc::now().date_naive() + Duration::days(payload.duration_days.clamp(1, 30));
    let loan_id: Uuid = sqlx::query_scalar(
        "INSERT INTO loans (user_id, book_physical_id, due_date, status)
         VALUES ($1, $2, $3, 'active') RETURNING id",
    )
    .bind(payload.user_id)
    .bind(payload.book_physical_id)
    .bind(due_date)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "id": loan_id, "due_date": due_date })),
    ))
}

async fn return_loan(
    State(state): State<Arc<AdminAppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let row = sqlx::query(
        "SELECT book_physical_id, due_date, returned_at FROM loans WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let already_returned: Option<NaiveDate> = row.get("returned_at");
    if already_returned.is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let book_physical_id: Uuid = row.get("book_physical_id");
    let today = Utc::now().date_naive();

    sqlx::query("UPDATE loans SET returned_at = $1, status = 'returned' WHERE id = $2")
        .bind(today)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query(
        "UPDATE books_physical SET available_copies = available_copies + 1 WHERE id = $1",
    )
    .bind(book_physical_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({
        "id": id,
        "returned_at": today
    })))
}

async fn list_reservations(
    State(state): State<Arc<AdminAppState>>,
) -> Result<Json<Vec<ReservationRecord>>, StatusCode> {
    let rows = sqlx::query(
        "SELECT r.id, r.user_id, u.full_name AS user_name, r.book_physical_id, bp.title AS book_title,
                r.reserved_at, r.expires_at, r.status
         FROM reservations r
         JOIN users u ON u.id = r.user_id
         JOIN books_physical bp ON bp.id = r.book_physical_id
         ORDER BY r.reserved_at DESC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(
        rows.into_iter()
            .map(|r| ReservationRecord {
                id: r.get("id"),
                user_id: r.get("user_id"),
                user_name: r.get("user_name"),
                book_physical_id: r.get("book_physical_id"),
                book_title: r.get("book_title"),
                reserved_at: r.get("reserved_at"),
                expires_at: r.get("expires_at"),
                status: r.get("status"),
            })
            .collect(),
    ))
}

async fn create_reservation(
    State(state): State<Arc<AdminAppState>>,
    headers: HeaderMap,
    Json(payload): Json<CreateReservationRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    verify_staff_headers(&headers, &state.jwt_secret)?;
    let res_id: Uuid = sqlx::query_scalar(
        "INSERT INTO reservations (user_id, book_physical_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(payload.user_id)
    .bind(payload.book_physical_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "id": res_id, "status": "pending" })),
    ))
}

async fn lms_sync_users(
    State(state): State<Arc<AdminAppState>>,
    Json(payload): Json<LmsSyncUsersRequest>,
) -> Result<Json<LmsSyncUsersResponse>, StatusCode> {
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut synced_count = 0usize;
    for user in &payload.users {
        let role = match user.role.as_str() {
            "librarian" | "member" => user.role.as_str(),
            _ => "member",
        };
        sqlx::query(
            "INSERT INTO users (external_lms_id, full_name, email, role)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (external_lms_id) DO UPDATE
             SET full_name = EXCLUDED.full_name,
                 email = EXCLUDED.email,
                 role = EXCLUDED.role,
                 updated_at = NOW()
             WHERE users.is_super_admin = FALSE",
        )
        .bind(&user.external_lms_id)
        .bind(&user.full_name)
        .bind(&user.email)
        .bind(role)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        synced_count += 1;
    }

    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(LmsSyncUsersResponse {
        synced_count,
        institution_code: payload.institution_code,
    }))
}

async fn embed_book_iframe(
    State(state): State<Arc<AdminAppState>>,
    Path(id): Path<Uuid>,
    Query(query): Query<EmbedQuery>,
) -> impl IntoResponse {
    let validation = Validation::default();
    let decoded = decode::<EmbedClaims>(
        &query.token,
        &DecodingKey::from_secret(state.jwt_secret.as_bytes()),
        &validation,
    );

    if decoded.is_err() {
        return (
            StatusCode::UNAUTHORIZED,
            Html("<!doctype html><html><body><p>Token JWT tidak valid atau kedaluwarsa.</p></body></html>".to_string()),
        );
    }

    let row = sqlx::query("SELECT id FROM books_digital WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten();

    match row {
        Some(_) => {
            let redirect_html = format!(
                r#"<!doctype html><html lang="id"><head><meta charset="utf-8" /><meta http-equiv="refresh" content="0;url=/embed/{}" /></head><body></body></html>"#,
                id
            );
            (StatusCode::OK, Html(redirect_html))
        }
        None => (
            StatusCode::NOT_FOUND,
            Html("<!doctype html><html><body><p>Buku tidak ditemukan.</p></body></html>".to_string()),
        ),
    }
}
