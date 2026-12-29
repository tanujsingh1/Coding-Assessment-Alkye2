use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Task {
    id: i64,
    title: String,
    description: String,
    status: String,
    priority: String,
    assigned_to: Option<String>,
}

pub struct TaskList {
    email: String,
    role: String,
    tasks: Vec<Task>,
}

#[derive(Deserialize)]
pub struct NewTask {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_status")]
    status: String,
    #[serde(default = "default_priority")]
    priority: String,
}

fn default_status() -> String {
    "todo".into()
}
fn default_priority() -> String {
    "medium".into()
}

#[derive(Deserialize)]
pub struct Assignment {
    task_ids: Vec<i64>,
}

pub async fn create(
    s: Data<State>,
    req: HttpRequest,
    input: Json<NewTask>,
) -> Result<actix_web::HttpResponse> {
    auth::user(&s, &req, true)?;
    let title = input.title.trim();
    if title.is_empty() {
        return Err(ErrorBadRequest("Title required"));
    }
    if !matches!(input.status.as_str(), "todo" | "in_progress" | "done") {
        return Err(ErrorBadRequest("Invalid task status"));
    }
    if !matches!(input.priority.as_str(), "high" | "medium" | "low") {
        return Err(ErrorBadRequest("Invalid task priority"));
    }
    let task: Task = sqlx::query_as("INSERT INTO tasks(title,description,status,priority) VALUES(?,?,?,?) RETURNING id,title,description,status,priority,NULL AS assigned_to")
        .bind(title)
        .bind(&input.description)
        .bind(&input.status)
        .bind(&input.priority)
        .fetch_one(&s.db)
        .await
        .map_err(internal)?;
    Ok(actix_web::HttpResponse::Created().json(task))
}

pub async fn assign(
    s: Data<State>,
    req: HttpRequest,
    input: Json<Assignment>,
) -> Result<Json<Value>> {
    auth::user(&s, &req, true)?;
    let mut ids = input.into_inner().task_ids;
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Err(ErrorBadRequest("Task IDs required"));
    }
    let uid: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email=?")
        .bind(BOND)
        .fetch_optional(&s.db)
        .await
        .map_err(internal)?
        .ok_or_else(|| ErrorNotFound("James Bond not found"))?;
    let mut cache = s.cache.lock().await;
    let mut tx = s.db.begin().await.map_err(internal)?;
    let mut affected = std::collections::HashSet::from([uid]);
    for id in &ids {
        let previous: Option<i64> = sqlx::query_scalar("SELECT assigned_to FROM tasks WHERE id=?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(internal)?
            .ok_or_else(|| ErrorNotFound("Task not found"))?;
        affected.extend(previous);
        sqlx::query("UPDATE tasks SET assigned_to=? WHERE id=?")
            .bind(uid)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    }
    // Hold the cache lock through commit so readers cannot refill from stale rows.
    for user_id in affected {
        cache.remove(&user_id);
    }
    tx.commit().await.map_err(internal)?;
    Ok(Json(json!({"assigned_to":BOND,"task_ids":ids})))
}

pub async fn mine(s: Data<State>, req: HttpRequest) -> Result<Json<Value>> {
    let uid = auth::user(&s, &req, false)?;
    let mut cache = s.cache.lock().await;
    let hit = cache.contains_key(&uid);
    if !hit {
        let (email, admin): (String, bool) =
            sqlx::query_as("SELECT email,admin FROM users WHERE id=?")
                .bind(uid)
                .fetch_one(&s.db)
                .await
                .map_err(internal)?;
        let role = if admin { "admin" } else { "staff" };
        let tasks = sqlx::query_as::<_, Task>(
            "SELECT id,title,description,status,priority,? AS assigned_to
             FROM tasks WHERE assigned_to=? ORDER BY id",
        )
        .bind(&email)
        .bind(uid)
        .fetch_all(&s.db)
        .await
        .map_err(internal)?;
        cache.insert(
            uid,
            TaskList {
                email,
                role: role.into(),
                tasks,
            },
        );
    }
    let list = &cache[&uid];
    Ok(Json(json!({
        "user": {"email": list.email, "role": list.role},
        "tasks": list.tasks,
        "summary": {"total_assigned_tasks": list.tasks.len()},
        "cache": {"hit": hit}
    })))
}
