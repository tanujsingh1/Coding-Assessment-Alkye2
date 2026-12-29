use super::*;
use actix_web::test::{TestRequest, call_service, init_service, read_body_json};
use serde_json::{Value, json};

const MINE: &str = "/tasks/view-my-tasks";
const LOG: &str = "/dev/email-logs/latest";
const VERIFY: &str = "/auth/verify-2fa";

struct Api(Data<State>);

impl Api {
    async fn new(dev: bool) -> Self {
        Self(build_state("sqlite::memory:", dev).await.unwrap())
    }

    async fn request(&self, path: &str, body: Value, token: &str, expected: u16) -> Value {
        let app = init_service(App::new().configure(configure(self.0.clone()))).await;
        let mut req = if body.is_null() {
            TestRequest::get()
        } else {
            TestRequest::post().set_json(body)
        }
        .uri(path);
        if !token.is_empty() {
            req = req.insert_header(("Authorization", format!("Bearer {token}")));
        }
        let res = call_service(&app, req.to_request()).await;
        assert_eq!(res.status().as_u16(), expected, "{path}");
        if res.status().is_success() {
            read_body_json(res).await
        } else {
            Value::Null
        }
    }

    async fn seed(&self) -> Value {
        let result = self.request("/seed/users", json!({}), "", 200).await;
        let users = &result["users"];
        assert_eq!(users[0]["email"], "admin@example.com");
        assert_eq!(users[1]["email"], BOND);
        users.clone()
    }

    async fn challenge(&self, user: &Value) -> Value {
        let login = self.request("/auth/login", user.clone(), "", 200).await;
        assert!(login["challenge_id"].is_string());
        assert_eq!(
            login,
            json!({"challenge_id":login["challenge_id"],"expires_in":300})
        );
        let mail = self.request(LOG, Value::Null, "", 200).await;
        assert_eq!(mail["email"], user["email"]);
        assert_eq!(mail["challenge_id"], login["challenge_id"]);
        let code = mail["code"].as_str().unwrap();
        assert_eq!(code.len(), 6);
        assert!(code.bytes().all(|b| b.is_ascii_digit()));
        json!({"challenge_id":mail["challenge_id"], "code":code})
    }

    async fn token(&self, user: &Value) -> String {
        let challenge = self.challenge(user).await;
        let result = self.request(VERIFY, challenge, "", 200).await;
        result["access_token"].as_str().unwrap().to_owned()
    }

    async fn mine(&self, token: &str, hit: bool) -> Value {
        let result = self.request(MINE, Value::Null, token, 200).await;
        assert_eq!(result["cache"]["hit"], hit);
        result["tasks"].clone()
    }
}

#[actix_web::test]
async fn development_routes_are_hidden_in_production() {
    let api = Api::new(false).await;
    api.request("/seed/users", json!({}), "", 404).await;
    api.request(LOG, Value::Null, "", 404).await;
}

#[actix_web::test]
async fn login_requires_credentials_and_a_single_use_code() {
    let api = Api::new(true).await;
    let users = api.seed().await;
    let mut invalid = users[0].clone();
    invalid["password"] = json!("incorrect");
    api.request("/auth/login", invalid, "", 401).await;
    api.request(LOG, Value::Null, "", 404).await;

    let challenge = api.challenge(&users[0]).await;
    let mut wrong = challenge.clone();
    wrong["code"] = json!(if challenge["code"] == "000000" {
        "111111"
    } else {
        "000000"
    });
    api.request(VERIFY, wrong, "", 401).await;
    let result = api.request(VERIFY, challenge.clone(), "", 200).await;
    assert_eq!(result["token_type"], "Bearer");
    api.mine(result["access_token"].as_str().unwrap(), false)
        .await;
    api.request(VERIFY, challenge, "", 401).await;
    api.request(LOG, Value::Null, "", 404).await;
}

#[actix_web::test]
async fn replaced_and_expired_challenges_are_rejected() {
    let api = Api::new(true).await;
    let users = api.seed().await;
    let old = api.challenge(&users[1]).await;
    let current = api.challenge(&users[1]).await;
    api.request(VERIFY, old, "", 401).await;
    // Advance the challenge age without waiting five minutes.
    api.0
        .inbox
        .lock()
        .unwrap()
        .values_mut()
        .next()
        .unwrap()
        .expire();
    api.request(VERIFY, current, "", 401).await;
    api.request(LOG, Value::Null, "", 404).await;
}

#[actix_web::test]
async fn five_failed_attempts_disable_the_correct_code() {
    let api = Api::new(true).await;
    let users = api.seed().await;
    let challenge = api.challenge(&users[1]).await;
    for _ in 0..5 {
        api.request(
            VERIFY,
            json!({"challenge_id":challenge["challenge_id"],"code":"wrong"}),
            "",
            401,
        )
        .await;
    }
    api.request(VERIFY, challenge, "", 401).await;
}

#[actix_web::test]
async fn task_permissions_and_per_user_cache_invalidation() {
    let api = Api::new(true).await;
    api.request(MINE, Value::Null, "", 401).await;
    api.request(MINE, Value::Null, "invalid", 401).await;
    let users = api.seed().await;
    let admin = api.token(&users[0]).await;
    let bond = api.token(&users[1]).await;
    let task = json!({"title":"Mission","description":"Briefing"});
    api.request("/tasks", task.clone(), &bond, 403).await;
    api.request("/tasks", json!({"title":" "}), &admin, 400)
        .await;
    for invalid in [
        json!({"title":"X","priority":"urgent"}),
        json!({"title":"X","status":"bad"}),
    ] {
        api.request("/tasks", invalid, &admin, 400).await;
    }
    let created = api.request("/tasks", task, &admin, 201).await;
    assert_eq!(created["priority"], "medium");
    assert_eq!(created["status"], "todo");
    let id = &created["id"];
    let assignment = json!({"task_ids":[id]});
    api.request("/tasks/assign", assignment.clone(), &bond, 403)
        .await;
    for token in [&admin, &bond] {
        assert_eq!(api.mine(token, false).await, json!([]));
        assert_eq!(api.mine(token, true).await, json!([]));
    }

    api.request("/tasks/assign", json!({"task_ids":[id,999]}), &admin, 404)
        .await;
    let owner: Option<i64> = sqlx::query_scalar("SELECT assigned_to FROM tasks")
        .fetch_one(&api.0.db)
        .await
        .unwrap();
    assert_eq!(owner, None);
    assert_eq!(api.mine(&bond, true).await, json!([]));

    api.request("/tasks/assign", assignment, &admin, 200).await;
    let tasks = api.mine(&bond, false).await;
    assert_eq!(tasks.as_array().unwrap().len(), 1);
    assert_eq!(tasks[0]["id"], *id);
    assert_eq!(tasks[0]["title"], "Mission");
    assert_eq!(api.mine(&bond, true).await, tasks);
    assert_eq!(api.mine(&admin, true).await, json!([]));
}

#[actix_web::test]
async fn reassignment_refreshes_both_users_and_hits_work_without_sqlite() {
    let api = Api::new(true).await;
    let users = api.seed().await;
    let admin = api.token(&users[0]).await;
    let bond = api.token(&users[1]).await;
    // Seed an existing owner because the assignment API only targets Bond.
    let id = sqlx::query("INSERT INTO tasks(title,description,assigned_to) SELECT 'Transfer','',id FROM users WHERE admin=1")
        .execute(&api.0.db).await.unwrap().last_insert_rowid();
    assert_eq!(api.mine(&admin, false).await[0]["id"], id);
    assert_eq!(api.mine(&bond, false).await, json!([]));
    api.request("/tasks/assign", json!({"task_ids":[id]}), &admin, 200)
        .await;
    assert_eq!(api.mine(&admin, false).await, json!([]));
    let tasks = api.mine(&bond, false).await;
    assert_eq!(tasks[0]["id"], id);
    api.0.db.close().await;
    assert_eq!(api.mine(&bond, true).await, tasks);
    assert_eq!(api.mine(&admin, true).await, json!([]));
}

#[actix_web::test]
async fn assessment_end_to_end_admin_creates_five_and_bond_sees_only_three() {
    let api = Api::new(true).await;
    let users = api.seed().await;
    assert_eq!(users.as_array().unwrap().len(), 2);
    let admin = api.token(&users[0]).await;

    let priorities = ["high", "low", "medium", "high", "low"];
    let mut created = Vec::new();
    for n in 1..=5 {
        let title = format!("Mission {n}");
        let task = api
            .request(
                "/tasks",
                json!({"title": title, "priority": priorities[n-1]}),
                &admin,
                201,
            )
            .await;
        assert_eq!(task["title"], title);
        created.push(task);
    }

    // Choosing nonconsecutive IDs catches implementations that return the first three rows.
    let selected = [0, 2, 4];
    let ids = selected.map(|i| created[i]["id"].as_i64().unwrap());
    api.request("/tasks/assign", json!({"task_ids": ids}), &admin, 200)
        .await;

    let bond = api.token(&users[1]).await;
    api.request(
        "/tasks",
        json!({"title": "Unauthorized mission"}),
        &bond,
        403,
    )
    .await;

    let counts: (i64, i64) = sqlx::query_as("SELECT COUNT(*), COUNT(assigned_to) FROM tasks")
        .fetch_one(&api.0.db)
        .await
        .unwrap();
    assert_eq!(counts, (5, 3));

    let mut response = api.request(MINE, Value::Null, &bond, 200).await;
    assert_eq!(response["user"], json!({"email":BOND,"role":"staff"}));
    assert_eq!(response["summary"], json!({"total_assigned_tasks":3}));
    assert_eq!(response["cache"]["hit"], false);
    let first = &response["tasks"];
    let tasks = first.as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    for i in selected {
        let task = tasks
            .iter()
            .find(|task| task["id"] == created[i]["id"])
            .expect("Bond must see each selected task");
        assert_eq!(task["title"], created[i]["title"]);
        assert_eq!(task["assigned_to"], BOND);
        assert_eq!(task["status"], "todo");
        assert_eq!(task["priority"], priorities[i]);
    }
    response["cache"]["hit"] = json!(true);
    assert_eq!(api.request(MINE, Value::Null, &bond, 200).await, response);
}

#[actix_web::test]
async fn migration_preserves_existing_assignments_and_defaults() {
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql(include_str!("../migrations/0001_initial.sql"))
        .execute(&db)
        .await
        .unwrap();
    sqlx::raw_sql("INSERT INTO users(id,name,email,password_hash) VALUES(42,'James Bond','jamesbond@example.com','fixture');
                   INSERT INTO tasks(title,description,assigned_to) VALUES('Existing','Briefing',42);")
        .execute(&db).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    let row: (String, i64, String, String) =
        sqlx::query_as("SELECT title,assigned_to,status,priority FROM tasks")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(row, ("Existing".into(), 42, "todo".into(), "medium".into()));
}
