use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use quran_model::{AyahData, Divisions, Meta, PageData, SearchHit, Surah, SurahView};
use quran_server::{db_path, root, Db};
use serde::Deserialize;
use std::sync::Arc;
use tower::Layer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

struct AppState {
    db: Db,
}

#[derive(Debug)]
struct ApiError(String);

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError(e.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        eprintln!("api error: {}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, self.0).into_response()
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

async fn surahs(State(s): State<Arc<AppState>>) -> ApiResult<Vec<Surah>> {
    Ok(Json(s.db.surahs()?))
}

async fn meta(State(s): State<Arc<AppState>>) -> ApiResult<Meta> {
    Ok(Json(Meta {
        total_pages: s.db.total_pages,
        total_ayahs: s.db.total_ayahs,
    }))
}

async fn page(State(s): State<Arc<AppState>>, Path(page): Path<u16>) -> ApiResult<PageData> {
    s.db.page(page)?
        .map(Json)
        .ok_or_else(|| ApiError(format!("page {page} not found")))
}

async fn ayah(
    State(s): State<Arc<AppState>>,
    Path((surah, ayah)): Path<(u8, u16)>,
) -> ApiResult<AyahData> {
    s.db.ayah(surah, ayah)?
        .map(Json)
        .ok_or_else(|| ApiError(format!("ayah {surah}:{ayah} not found")))
}

async fn divisions(State(s): State<Arc<AppState>>) -> ApiResult<Divisions> {
    Ok(Json(s.db.divisions()?))
}

async fn surah(State(s): State<Arc<AppState>>, Path(id): Path<u8>) -> ApiResult<SurahView> {
    s.db.surah(id)?
        .map(Json)
        .ok_or_else(|| ApiError(format!("surah {id} not found")))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default = "default_limit")]
    limit: u32,
}

fn default_limit() -> u32 {
    24
}

async fn search(
    State(s): State<Arc<AppState>>,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Vec<SearchHit>> {
    Ok(Json(s.db.search(&q.q, q.limit.min(50))?))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let base = root();
    let db_file = db_path();
    let db = Db::open(&db_file).map_err(|e| {
        anyhow::anyhow!(
            "не удалось открыть {}: {e}\nСначала соберите данные: cargo run --release --bin quran-seed",
            db_file.display()
        )
    })?;

    let state = Arc::new(AppState { db });
    let dist = base.join("web/dist");
    let index = dist.join("index.html");
    let fonts = base.join("data/fonts");
    let pages = base.join("data/pages");

    // Revalidate the app shell (index.html, wasm, css) so a rebuilt web bundle
    // is picked up without a hard refresh; the page images stay cacheable.
    let dist_service = ServeDir::new(&dist).not_found_service(ServeFile::new(index));
    let dist_service = SetResponseHeaderLayer::overriding(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    )
    .layer(dist_service);

    let app = Router::new()
        .route("/api/surahs", get(surahs))
        .route("/api/meta", get(meta))
        .route("/api/page/{page}", get(page))
        .route("/api/ayah/{surah}/{ayah}", get(ayah))
        .route("/api/surah/{surah}", get(surah))
        .route("/api/search", get(search))
        .route("/api/divisions", get(divisions))
        .nest_service("/fonts", ServeDir::new(fonts))
        .nest_service("/pages", ServeDir::new(pages))
        .fallback_service(dist_service)
        .with_state(state);

    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("Quran reader: http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
