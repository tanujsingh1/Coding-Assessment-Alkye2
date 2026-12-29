use super::*;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use rand::{Rng, rngs::OsRng};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub struct Challenge {
    id: String,
    code: String,
    email: String,
    created: std::time::Instant,
    attempts: u8,
    admin: bool,
}

#[derive(Deserialize)]
pub struct Credentials {
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct Verification {
    challenge_id: String,
    code: String,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: i64,
    admin: bool,
    exp: u64,
}

pub async fn seed(s: Data<State>) -> Result<Json<Value>> {
    let mut users = vec![];
    for (name, email, admin) in [
        ("Admin", "admin@example.com", true),
        ("James Bond", BOND, false),
    ] {
        let password = format!("{:032x}", OsRng.r#gen::<u128>());
        let secret = password.clone();
        let hash = web::block(move || {
            Argon2::default()
                .hash_password(secret.as_bytes(), &SaltString::generate(&mut OsRng))
                .map(|h| h.to_string())
        })
        .await
        .map_err(internal)?
        .map_err(internal)?;
        let created = sqlx::query("INSERT INTO users(name,email,password_hash,admin) VALUES(?,?,?,?) ON CONFLICT(email) DO NOTHING")
            .bind(name).bind(email).bind(hash).bind(admin).execute(&s.db).await.map_err(internal)?.rows_affected()>0;
        users.push(json!({"email":email,"password":created.then_some(password)}));
    }
    Ok(Json(json!({"users":users})))
}

fn send_code(email: String, code: String) -> std::io::Result<()> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    if email.contains(['\r', '\n']) {
        return Err(std::io::Error::other("Invalid recipient"));
    }
    let mut child = Command::new("/usr/sbin/sendmail")
        .args(["-i", "--", &email])
        .stdin(Stdio::piped())
        .spawn()?;
    write!(
        child.stdin.take().unwrap(),
        "To: {email}\nSubject: Login verification\n\nYour code is {code}. It expires in five minutes.\n"
    )?;
    if child.wait()?.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("Mail delivery failed"))
    }
}

pub async fn login(s: Data<State>, input: Json<Credentials>) -> Result<Json<Value>> {
    let invalid = || ErrorUnauthorized("Invalid credentials");
    let email = input.email.trim().to_lowercase();
    let (uid, hash, admin): (i64, String, bool) =
        sqlx::query_as("SELECT id,password_hash,admin FROM users WHERE email=?")
            .bind(&email)
            .fetch_optional(&s.db)
            .await
            .map_err(internal)?
            .ok_or_else(invalid)?;
    let valid = web::block(move || {
        PasswordHash::new(&hash).is_ok_and(|h| {
            Argon2::default()
                .verify_password(input.password.as_bytes(), &h)
                .is_ok()
        })
    })
    .await
    .map_err(internal)?;
    if !valid {
        return Err(invalid());
    }
    let id = format!("{:032x}", OsRng.r#gen::<u128>());
    let code = format!("{:06}", OsRng.gen_range(0..1_000_000));
    if !s.dev {
        let recipient = email.clone();
        let digits = code.clone();
        web::block(move || send_code(recipient, digits))
            .await
            .map_err(internal)?
            .map_err(internal)?;
    }
    s.inbox.lock().map_err(internal)?.insert(
        uid,
        Challenge {
            id: id.clone(),
            code,
            email,
            created: std::time::Instant::now(),
            attempts: 5,
            admin,
        },
    );
    Ok(Json(json!({"challenge_id":id,"expires_in":300})))
}

pub async fn latest(s: Data<State>) -> Result<Json<Value>> {
    let inbox = s.inbox.lock().map_err(internal)?;
    let c = inbox
        .values()
        .filter(|c| c.created.elapsed().as_secs() < 300 && c.attempts > 0)
        .max_by_key(|c| c.created)
        .ok_or_else(|| ErrorNotFound("No active code"))?;
    Ok(Json(
        json!({"email":c.email,"code":c.code,"challenge_id":c.id}),
    ))
}

pub async fn verify(s: Data<State>, input: Json<Verification>) -> Result<Json<Value>> {
    let invalid = || ErrorUnauthorized("Invalid or expired challenge");
    let mut inbox = s.inbox.lock().map_err(internal)?;
    let (&uid, c) = inbox
        .iter_mut()
        .find(|(_, c)| c.id == input.challenge_id)
        .ok_or_else(invalid)?;
    if c.created.elapsed().as_secs() >= 300 || c.attempts == 0 {
        return Err(invalid());
    }
    c.attempts -= 1;
    if c.code != input.code {
        return Err(invalid());
    }
    let claims = Claims {
        sub: uid,
        admin: c.admin,
        exp: now() + 3600,
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(&s.key),
    )
    .map_err(internal)?;
    inbox.remove(&uid);
    Ok(Json(
        json!({"access_token":token,"token_type":"Bearer","expires_in":3600}),
    ))
}

pub fn user(s: &State, req: &HttpRequest, admin_only: bool) -> Result<i64> {
    let invalid = || ErrorUnauthorized("Invalid bearer token");
    let token = req
        .headers()
        .get("Authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or_else(invalid)?;
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(&s.key),
        &Validation::default(),
    )
    .map_err(|_| invalid())?
    .claims;
    if admin_only && !claims.admin {
        return Err(ErrorForbidden("Admin only"));
    }
    Ok(claims.sub)
}

#[cfg(test)]
impl Challenge {
    pub(super) fn expire(&mut self) {
        self.created -= std::time::Duration::from_secs(300);
    }
}
