use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{Extension, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::Response,
    Json,
};
use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct ScrapeJobStatus {
    pub job_id: Uuid,
    pub target_url: String,
    pub status: String,
    pub added_count: usize,
    pub books_found: usize,
    pub message: String,
    pub books: Vec<shared::DigitalBook>,
    pub updated_at: chrono::DateTime<Utc>,
}

#[derive(Clone)]
pub struct AdminAppState {
    pub pool: PgPool,
    pub jwt_secret: String,
    pub http_client: reqwest::Client,
    pub scrape_jobs: Arc<RwLock<HashMap<Uuid, ScrapeJobStatus>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthClaims {
    pub sub: String,
    pub username: String,
    pub role: String,
    pub exp: usize,
}

#[derive(Debug, Deserialize)]
pub struct SetupAdminRequest {
    pub full_name: String,
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub identifier: Option<String>,
    pub email: Option<String>,
    pub username: Option<String>,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetSystemRequest {
    #[serde(alias = "currentPassword")]
    pub current_password: String,
    #[serde(alias = "confirmPassword")]
    pub confirm_password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthStatusResponse {
    pub needs_initial_setup: bool,
    pub env_admin_configured: bool,
}

#[derive(Debug, Serialize)]
pub struct ResetSystemResponse {
    pub ok: bool,
    pub message: String,
}

pub fn hash_password_argon2(password: &str) -> Result<String, StatusCode> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub fn verify_password_argon2(password: &str, encoded_hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(encoded_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ha = Sha256::digest(a.as_bytes());
    let hb = Sha256::digest(b.as_bytes());
    let mut diff = 0u8;
    for (x, y) in ha.iter().zip(hb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn issue_jwt(user_id: Uuid, username: &str, role: &str, secret: &str) -> Result<String, StatusCode> {
    let exp = (Utc::now() + chrono::Duration::hours(12)).timestamp() as usize;
    let claims = AuthClaims {
        sub: user_id.to_string(),
        username: username.to_string(),
        role: role.to_string(),
        exp,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Ensures database starts completely clean with ZERO dummy data.
/// Creates ONLY 1 Super Admin account from ADMIN_USERNAME & ADMIN_PASSWORD if `users` is empty.
pub async fn ensure_super_admin_exists(pool: &PgPool) -> Result<(), sqlx::Error> {
    let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;

    if user_count > 0 {
        return Ok(());
    }

    let admin_username = std::env::var("ADMIN_USERNAME")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let admin_password = std::env::var("ADMIN_PASSWORD")
        .unwrap_or_default()
        .trim()
        .to_string();

    if admin_username.is_empty() || admin_password.is_empty() {
        tracing::warn!(
            "Tabel users kosong dan ADMIN_USERNAME/ADMIN_PASSWORD belum diset. Menunggu setup awal via /api/auth/setup."
        );
        return Ok(());
    }

    let email = if admin_username.contains('@') {
        admin_username.clone()
    } else {
        format!("{}@pustaka.local", admin_username)
    };

    let password_hash = hash_password_argon2(&admin_password)
        .map_err(|_| sqlx::Error::Protocol("Gagal melakukan hashing password Super Admin".into()))?;

    sqlx::query(
        "INSERT INTO users (username, full_name, email, role, password_hash, is_super_admin, is_active)
         VALUES ($1, 'Super Admin', $2, 'admin', $3, TRUE, TRUE)
         ON CONFLICT (email) DO NOTHING",
    )
    .bind(&admin_username)
    .bind(&email)
    .bind(&password_hash)
    .execute(pool)
    .await?;

    tracing::info!("Akun Super Admin '{}' diinisialisasi ke database bersih.", admin_username);
    Ok(())
}

pub async fn auth_status(
    State(state): State<Arc<AdminAppState>>,
) -> Result<Json<AuthStatusResponse>, StatusCode> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'admin'")
        .fetch_one(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let env_configured = std::env::var("ADMIN_USERNAME")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
        && std::env::var("ADMIN_PASSWORD")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);

    Ok(Json(AuthStatusResponse {
        needs_initial_setup: count == 0 && !env_configured,
        env_admin_configured: env_configured,
    }))
}

pub async fn auth_setup(
    State(state): State<Arc<AdminAppState>>,
    Json(payload): Json<SetupAdminRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let existing_admins: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'admin'")
        .fetch_one(&state.pool)
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Kesalahan basis data." })),
            )
        })?;

    if existing_admins > 0 {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Super Admin sudah terdaftar." })),
        ));
    }

    let clean_username = payload.username.trim().to_lowercase();
    let clean_email = payload.email.trim().to_lowercase();
    let clean_name = payload.full_name.trim().to_string();

    if clean_username.is_empty() || clean_email.is_empty() || payload.password.len() < 8 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Username, email, dan password minimal 8 karakter wajib diisi." })),
        ));
    }

    let password_hash = hash_password_argon2(&payload.password).map_err(|s| {
        (
            s,
            Json(serde_json::json!({ "error": "Gagal memproses kata sandi." })),
        )
    })?;

    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, full_name, email, role, password_hash, is_super_admin, is_active)
         VALUES ($1, $2, $3, 'admin', $4, TRUE, TRUE)
         RETURNING id",
    )
    .bind(&clean_username)
    .bind(&clean_name)
    .bind(&clean_email)
    .bind(&password_hash)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| {
        (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "Username atau email sudah digunakan." })),
        )
    })?;

    let token = issue_jwt(user_id, &clean_username, "admin", &state.jwt_secret).map_err(|s| {
        (
            s,
            Json(serde_json::json!({ "error": "Gagal menerbitkan token." })),
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "token": token,
            "user": {
                "id": user_id,
                "username": clean_username,
                "full_name": clean_name,
                "email": clean_email,
                "role": "admin"
            }
        })),
    ))
}

pub async fn auth_login(
    State(state): State<Arc<AdminAppState>>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let identifier = payload
        .identifier
        .or(payload.username)
        .or(payload.email)
        .unwrap_or_default()
        .trim()
        .to_lowercase();

    if identifier.is_empty() || payload.password.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Username/email dan password wajib diisi." })),
        ));
    }

    let row = sqlx::query(
        "SELECT id, COALESCE(username, email) AS username, full_name, email, role, password_hash, is_active
         FROM users
         WHERE LOWER(email) = $1 OR LOWER(username) = $1
         LIMIT 1",
    )
    .bind(&identifier)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Kesalahan basis data." })),
        )
    })?;

    let Some(user) = row else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Kredensial tidak valid." })),
        ));
    };

    let is_active: bool = user.get("is_active");
    let stored_hash: Option<String> = user.get("password_hash");
    let Some(hash_str) = stored_hash else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Akun belum memiliki kata sandi." })),
        ));
    };

    if !is_active || !verify_password_argon2(&payload.password, &hash_str) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Username/email atau password salah." })),
        ));
    }

    let user_id: Uuid = user.get("id");
    let username: String = user.get("username");
    let full_name: String = user.get("full_name");
    let email: String = user.get("email");
    let role: String = user.get("role");

    let token = issue_jwt(user_id, &username, &role, &state.jwt_secret).map_err(|s| {
        (
            s,
            Json(serde_json::json!({ "error": "Gagal menerbitkan token sesi." })),
        )
    })?;

    Ok(Json(serde_json::json!({
        "token": token,
        "user": {
            "id": user_id,
            "username": username,
            "full_name": full_name,
            "email": email,
            "role": role
        }
    })))
}

pub fn verify_jwt_with_roles(
    headers: &HeaderMap,
    jwt_secret: &str,
    allowed_roles: &[&str],
) -> Result<AuthClaims, StatusCode> {
    let auth_header = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let token = auth_header
        .strip_prefix("Bearer ")
        .or_else(|| auth_header.strip_prefix("bearer "))
        .map(str::trim)
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let decoded = decode::<AuthClaims>(
        token,
        &DecodingKey::from_secret(jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| StatusCode::UNAUTHORIZED)?;

    if !allowed_roles.contains(&decoded.claims.role.as_str()) {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(decoded.claims)
}

pub fn verify_staff_headers(headers: &HeaderMap, jwt_secret: &str) -> Result<AuthClaims, StatusCode> {
    verify_jwt_with_roles(headers, jwt_secret, &["admin", "librarian"])
}

pub async fn require_admin_middleware(
    State(state): State<Arc<AdminAppState>>,
    headers: HeaderMap,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let claims = verify_jwt_with_roles(&headers, &state.jwt_secret, &["admin"])?;
    request.extensions_mut().insert(claims);
    Ok(next.run(request).await)
}

pub async fn require_staff_middleware(
    State(state): State<Arc<AdminAppState>>,
    headers: HeaderMap,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let claims = verify_staff_headers(&headers, &state.jwt_secret)?;
    request.extensions_mut().insert(claims);
    Ok(next.run(request).await)
}

/// POST /api/admin/reset-system
/// Validates double password inputs against the authenticated Admin's Argon2 hash,
/// truncates all operational tables with CASCADE, and preserves ONLY the Super Admin.
pub async fn reset_system_handler(
    State(state): State<Arc<AdminAppState>>,
    Extension(claims): Extension<AuthClaims>,
    Json(payload): Json<ResetSystemRequest>,
) -> Result<Json<ResetSystemResponse>, (StatusCode, Json<serde_json::Value>)> {
    let p1 = payload.current_password.trim();
    let p2 = payload.confirm_password.trim();

    if p1.is_empty() || p2.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Kedua input password admin wajib diisi." })),
        ));
    }

    if !constant_time_str_eq(p1, p2) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Password pertama dan konfirmasi password tidak cocok." })),
        ));
    }

    let admin_id = Uuid::parse_str(&claims.sub).map_err(|_| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Token admin tidak valid." })),
        )
    })?;

    let row = sqlx::query(
        "SELECT id, password_hash FROM users WHERE id = $1 AND role = 'admin' AND is_active = TRUE",
    )
    .bind(admin_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Gagal memverifikasi akun admin." })),
        )
    })?;

    let Some(admin_row) = row else {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Akun admin tidak ditemukan atau tidak aktif." })),
        ));
    };

    let stored_hash: Option<String> = admin_row.get("password_hash");
    let valid = stored_hash
        .as_deref()
        .map(|h| verify_password_argon2(p1, h))
        .unwrap_or(false);

    if !valid {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Password Admin salah. Reset sistem dibatalkan." })),
        ));
    }

    let mut tx = state.pool.begin().await.map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Gagal memulai transaksi reset." })),
        )
    })?;

    // Truncate all operational/transactional tables cleanly
    sqlx::query(
        "TRUNCATE TABLE activity_logs, reservations, loans, books_physical, books_digital, api_keys RESTART IDENTITY CASCADE",
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Gagal mengosongkan tabel transaksi." })),
        )
    })?;

    // Keep ONLY the Super Admin (fallback to current admin if is_super_admin wasn't flagged)
    let super_admin_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM users WHERE role = 'admin' ORDER BY is_super_admin DESC, created_at ASC LIMIT 1",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap_or(admin_id);

    sqlx::query("DELETE FROM users WHERE id <> $1")
        .bind(super_admin_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Gagal membersihkan daftar pengguna non-super-admin." })),
            )
        })?;

    sqlx::query(
        "INSERT INTO activity_logs (actor_id, action, details)
         VALUES ($1, 'system_reset', $2)",
    )
    .bind(super_admin_id)
    .bind(serde_json::json!({ "preserved_super_admin_id": super_admin_id }))
    .execute(&mut *tx)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Gagal mencatat log audit reset." })),
        )
    })?;

    tx.commit().await.map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Gagal menyelesaikan transaksi reset sistem." })),
        )
    })?;

    Ok(Json(ResetSystemResponse {
        ok: true,
        message: "Seluruh data katalog, buku fisik, peminjaman, dan log berhasil direset. Hanya akun Super Admin yang tersisa.".to_string(),
    }))
}
