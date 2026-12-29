# Task manager

Admins create tasks and assign them to James Bond, the demo staff user. Staff can view their own assignments.

**Known login issue** — The dashboard currently stops at sign-in against the live API. The [React client](frontend-coding/src/api.js) reads and sends `login_challenge_id`, while the [Rust API](backend-coding/src/auth.rs) uses `challenge_id`. The client also expects `user.role` after verification. The API returns a bearer token and provides the role through `GET /tasks/view-my-tasks`. You can exercise the live API directly using the commands below.

## Folder structure

- [`backend-coding/`](backend-coding/) contains the Rust API.
- [`frontend-coding/`](frontend-coding/) contains the React dashboard.

## Run locally

Use a current stable Rust toolchain with Cargo and Node.js 22.12+ with npm. Start each terminal in the directory containing this README.

### 1. Start the API

```sh
cd backend-coding
DEV_MODE=true cargo run --locked
```

Actix Web listens on `127.0.0.1:8080`. SQLx creates `tasks.db` and applies migrations on startup. Set `DATABASE_URL` to use another SQLite database. Restarting the server invalidates tokens and pending login codes.

Use development mode only on a trusted local machine. It exposes account creation and the latest verification code. Outside development mode, the API uses `/usr/sbin/sendmail` for code delivery.

### 2. Create demo accounts

In a second terminal, run this **before clicking Seed users** in the dashboard.

```sh
API=http://127.0.0.1:8080
curl -sS -X POST "$API/seed/users"
```

Save the generated passwords for `admin@example.com` and `jamesbond@example.com`. The dashboard discards the returned passwords, and repeated requests return `null` for existing users. If you need fresh demo accounts, restart the API with an unused database filename, for example `DATABASE_URL='sqlite://demo.db?mode=rwc' DEV_MODE=true cargo run --locked`, then seed again.

### 3. Try the API

In the same terminal, replace the placeholders with values from the preceding responses. The verification code expires after five minutes. Check that the latest code belongs to the account you requested.

```sh
curl -sS "$API/auth/login" -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","password":"ADMIN_PASSWORD"}'
curl -sS "$API/dev/email-logs/latest"
curl -sS "$API/auth/verify-2fa" -H 'Content-Type: application/json' \
  -d '{"challenge_id":"CHALLENGE_ID","code":"CODE"}'
```

Use the returned access token to create a task. Replace `1` in the assignment request with the numeric ID returned by task creation.

```sh
TOKEN='ADMIN_ACCESS_TOKEN'
curl -sS "$API/tasks" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' -d '{"title":"Review release notes","priority":"high"}'
curl -sS "$API/tasks/assign" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' -d '{"task_ids":[1]}'
```

Repeat the login and verification steps with James Bond's email and password. Use his token to see the assignment.

```sh
TOKEN='STAFF_ACCESS_TOKEN'
curl -sS "$API/tasks/view-my-tasks" -H "Authorization: Bearer $TOKEN"
```

See the [backend README](backend-coding/README.md) for task fields, cache behavior, and an example response.

### 4. Start the dashboard

```sh
cd frontend-coding
npm ci
npm run dev
```

Open the local URL that Vite prints. Vite strips the `/api` prefix and forwards requests to the Rust server. To change the target, copy [.env.example](frontend-coding/.env.example) to `frontend-coding/.env`, edit `API_TARGET`, and restart Vite.

## Build and test

Run these commands from the workspace root after installing the frontend dependencies.

```sh
(cd backend-coding && cargo test --locked)
(cd frontend-coding && npm run build)
(cd frontend-coding && npx playwright install chromium && npm test)
```

The frontend build writes to `frontend-coding/dist/`. Playwright starts Vite on port 5179. Its [browser test](frontend-coding/flow.spec.js) mocks API requests, so it checks the dashboard flow independently of the live Rust login issue.
