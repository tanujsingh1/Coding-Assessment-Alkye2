use std::{collections::HashMap, sync::Mutex};

use actix_web::{
    App, HttpRequest, HttpServer, Result,
    error::*,
    web::{self, Data, Json},
};
use sqlx::SqlitePool;

mod auth;
mod tasks;
#[cfg(test)]
mod test;
const BOND: &str = "jamesbond@example.com";

struct State {
    dev: bool,
    db: SqlitePool,
    key: [u8; 32],
    inbox: Mutex<HashMap<i64, auth::Challenge>>,
    cache: tokio::sync::Mutex<HashMap<i64, tasks::TaskList>>,
}

fn internal(e: impl std::fmt::Display) -> Error {
    eprint!("Internal error: {}", e);
    ErrorInternalServerError("Server error")
}

fn now() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Time went backwards")
        .as_secs()
}

fn routes(cfg: &mut web::ServiceConfig) {
    cfg.route("/auth/login", web::post().to(auth::login))
        .route("/auth/verify-2fa", web::post().to(auth::verify))
        .route("/tasks", web::post().to(tasks::create))
        .route("/tasks/assign", web::post().to(tasks::assign))
        .route("/tasks/view-my-tasks", web::get().to(tasks::mine));
}

fn dev_routes(cfg: &mut web::ServiceConfig) {
    cfg.route("/seed/users", web::post().to(auth::seed))
        .route("/dev/email-logs/latest", web::get().to(auth::latest));
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenvy::dotenv().ok();
    let dev = std::env::var("DEV_MODE").as_deref() == Ok("true");
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://tasks.db?mode=rwc".into());
    let state = build_state(&url, dev).await?;
    HttpServer::new(move || App::new().configure(configure(state.clone())))
        .bind(("127.0.0.1", 8080))?
        .run()
        .await
}

fn configure(state: Data<State>) -> impl FnOnce(&mut web::ServiceConfig) {
    move |cfg| {
        if state.dev {
            dev_routes(cfg);
        }
        cfg.app_data(state);
        routes(cfg);
    }
}

async fn build_state(url: &str, dev: bool) -> std::io::Result<Data<State>> {
    let db = SqlitePool::connect(url)
        .await
        .map_err(std::io::Error::other)?;
    sqlx::migrate!()
        .run(&db)
        .await
        .map_err(std::io::Error::other)?;
    Ok(Data::new(State {
        db,
        dev,
        key: rand::random(),
        inbox: Mutex::default(),
        cache: Default::default(),
    }))
}
