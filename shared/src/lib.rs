use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DigitalBook {
    pub id: Uuid,
    pub title: String,
    pub author: String,
    pub genre: String,
    pub isbn: Option<String>,
    pub synopsis: String,
    pub cover_url: Option<String>,
    pub pdf_url: String,
    pub total_pages: i32,
    pub published_year: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PhysicalBook {
    pub id: Uuid,
    pub title: String,
    pub author: String,
    pub genre: String,
    pub isbn: String,
    pub shelf_code: String,
    pub total_copies: i32,
    pub available_copies: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LoanRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_name: String,
    pub book_physical_id: Uuid,
    pub book_title: String,
    pub borrowed_at: NaiveDate,
    pub due_date: NaiveDate,
    pub returned_at: Option<NaiveDate>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReservationRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_name: String,
    pub book_physical_id: Uuid,
    pub book_title: String,
    pub reserved_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLoanRequest {
    pub user_id: Uuid,
    pub book_physical_id: Uuid,
    pub duration_days: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateReservationRequest {
    pub user_id: Uuid,
    pub book_physical_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapeMetadataRequest {
    pub url: String,
    #[serde(default)]
    pub use_dummy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LmsUserPayload {
    pub external_lms_id: String,
    pub full_name: String,
    pub email: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LmsSyncUsersRequest {
    pub institution_code: String,
    pub users: Vec<LmsUserPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LmsSyncUsersResponse {
    pub synced_count: usize,
    pub institution_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LibraryUser {
    pub id: Uuid,
    pub full_name: String,
    pub email: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateUserRequest {
    pub full_name: String,
    pub email: String,
    pub role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateDigitalBookRequest {
    pub title: String,
    pub author: String,
    pub genre: String,
    pub isbn: Option<String>,
    pub synopsis: Option<String>,
    pub cover_url: Option<String>,
    pub pdf_url: Option<String>,
    pub total_pages: Option<i32>,
    pub published_year: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePhysicalBookRequest {
    pub title: String,
    pub author: String,
    pub genre: String,
    pub isbn: String,
    pub shelf_code: String,
    pub total_copies: i32,
}
