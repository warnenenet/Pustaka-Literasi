# Security Summary

A full end-to-end review of the application (Node/Express server, React client, Rust/Axum production backend, Dioxus WASM frontend, SQL migrations, Docker configuration, and npm dependencies) found **zero malicious injections, hidden trackers, backdoors, or vulnerable npm packages** (`0` vulnerabilities across `274` dependencies). Several access-control, request-safety, and UI issues were identified and resolved directly in the codebase.

## Reviewed Files

- **Node Server & React App**: `server.ts`, `index.html`, `vite.config.ts`, `src/App.tsx`, `src/lib/libraryLogic.ts`, `src/lib/sibiDummyScrape.ts`, `src/components/BookshelfView.tsx`, `src/components/BookCard3D.tsx`, `src/components/LoginView.tsx`, `src/components/LibraryManagementStudio.tsx`, `src/components/PdfReaderModal.tsx`, `src/components/ReadingAssessmentPanel.tsx`
- **Rust Production Backend & Frontend**: `backend/src/main.rs`, `backend/src/handlers/admin.rs`, `backend/src/handlers/scraper.rs`, `backend/src/handlers/crawler.rs`, `shared/src/lib.rs`, `frontend/src/app.rs`, `frontend/src/components/navbar.rs`, `frontend/src/components/bookshelf.rs`, `frontend/src/components/loans.rs`, `frontend/src/components/admin_dashboard.rs`, `frontend/src/components/pdf_viewer.rs`, `frontend/src/components/reading_assessment.rs`
- **Database & Deployment**: `migrations/*.sql`, `Dockerfile`, `docker-compose.yml`, `docker-entrypoint.sh`, `.env.example`

## Issues Resolved

| Area | Issue Found | Fix Applied | Files Updated |
| :--- | :--- | :--- | :--- |
| Member Privacy | `GET /api/users` returned all member names and emails without authentication, and public views called it unconditionally. | Required staff login (`admin` or `librarian`) on `GET /api/users` in both servers, and gated client member fetches on an active staff session token. | `server.ts`, `src/App.tsx`, `backend/src/main.rs`, `frontend/src/components/admin_dashboard.rs`, `frontend/src/components/loans.rs` |
| Circulation & Inventory Write Access (Production Rust Stack) | Public visitors could add physical books, register users, record/return loans, and create reservations without a staff token. | Added JWT staff verification (`admin` or `librarian`) on `POST /api/users`, `POST /api/books/physical`, `POST /api/loans`, `POST /api/loans/:id/return`, and `POST /api/reservations`; attached `Bearer` tokens in the Admin dashboard and converted public `/loans` into a read-only view. | `backend/src/handlers/admin.rs`, `backend/src/main.rs`, `frontend/src/components/admin_dashboard.rs`, `frontend/src/components/loans.rs` |
| External Crawler Redirect Handling (Rust Backend) | The HTTP client used for crawling followed redirects automatically, allowing a public URL to redirect to an internal/private address. | Disabled automatic redirects (`Policy::none()`) on `reqwest::Client` so internal targets cannot be reached via HTTP 3xx responses. | `backend/src/main.rs` |
| LMS API Key Exposure | `GET /api/admin/api-keys` exposed full plaintext LMS API keys in `previewKey`, and LMS user sync accepted `admin` as a synced role. | Masked stored `previewKey` values (`pt-lms-••••...`) while showing the full key once at creation, restricted synced LMS roles to `member` or `librarian`, and protected Super Admin rows from LMS overwrite. | `server.ts`, `backend/src/main.rs` |
| PDF Proxy Stream Guard & Iframe UX | `/api/books/digital/:id/pdf` lacked a streaming byte limit when `Content-Length` was omitted, and two delete handlers used `window.alert()`. | Enforced a 60 MB streamed byte cap with clean stream teardown on `/api/books/digital/:id/pdf`, and replaced `alert()` dialogs with dismissible inline error banners. | `server.ts`, `src/components/LibraryManagementStudio.tsx` |

## Safeguards Verified

| Safeguard | Implementation | Status |
| :--- | :--- | :--- |
| Password Hashing & Session Tokens | Scrypt (`server.ts`) and Argon2 (`backend/src/handlers/admin.rs`) with timing-safe comparison and signed HS256 JWTs stored in memory only | Verified |
| Outbound URL Filtering | Syntax and private/reserved IP/loopback/metadata checks before fetching external book pages or PDFs (`isSafePublicHttpUrlSyntax`, `assertSafePublicUrl`, `crawler::validate_safe_public_url`) | Verified |
| Database Queries | Parameterized SQLx bindings across all PostgreSQL queries and migrations | Verified |
| HTML & PDF Rendering | React/Dioxus auto-escaped bindings, `X-Content-Type-Options: nosniff` on streamed PDFs, zero `innerHTML` or `eval` usage | Verified |
| Dependency Security | `bun audit` across all workspace packages | Verified (`0` vulnerabilities) |

---

## PoC Verification

All checks below were executed against the running local server (`http://localhost:3000`) and TypeScript test suite after applying the fixes.

### 1. Build, Type Check & Unit Tests
- `compile_applet`: **Passed**
- `lint_applet` (`tsc --noEmit`): **Passed**
- `npx tsx --test src/lib/*.test.ts`: **24/24 tests passed** (covering circulation overdue rules, catalog filtering/sorting, HTML metadata extraction, Kemendikdasmen SIBI parsing, URL safety / private-IP blocking, TTS tagging, reading assessment scoring, and double-password validation).

### 2. Unauthenticated Access & PII Protection
- `GET /api/users` without `Authorization` header -> **`401 Unauthorized`** (`{"error":"Autentikasi staf diperlukan. Silakan masuk terlebih dahulu."}`).
- `POST /api/users`, `POST /api/loans`, and `POST /api/books/physical` without `Authorization` header -> **`401 Unauthorized`**.
- `GET /api/books/digital` and `GET /api/loans` without authentication -> **`200 OK`**.

### 3. Masked LMS API Key Preview & Sync Role Restriction
1. Setup temporary initial admin via `POST /api/auth/setup` -> **`201 Created`** with JWT token.
2. Created LMS key via `POST /api/admin/api-keys` -> returned full `apiKey` once (`201 Created`).
3. Queried `GET /api/admin/api-keys` -> returned masked `previewKey: "pt-lms-b7e2••••b673"` (`200 OK`).
4. Sent `POST /api/v1/lms/sync-users` with `"role": "admin"` -> synced user stored as `"role": "member"` (admin elevation blocked).

### 4. Outbound URL Safety & Browser Rendering Verification
- `POST /api/admin/scrape` targeting `http://127.0.0.1:3000/api/books/digital` and `http://169.254.169.254/latest/meta-data/` -> **`400 Bad Request`** (blocked before any outbound connection).
- Loaded `http://localhost:3000/` and `http://localhost:3000/loans` in headless Chromium (`playwright-cli`):
  - **0 console errors, 0 warnings**.
  - Network requests on public load were strictly local (`/api/books/digital`, `/api/books/physical`, `/api/loans`, `/api/reservations`) plus the Google Fonts stylesheet defined in `index.html`.
