# Taskline

Use Node 22.21 or newer. Run `npm ci` and `npm run dev`. Open the local URL printed by Vite. Start your Rust API separately on http://127.0.0.1:8080 or copy .env.example to .env and change API_TARGET before starting Vite. Vite strips /api when forwarding requests. For a static build use `npm run build` and configure the same reverse proxy for dist.

## Local validation

1. Open Dev tools on the login screen and seed users once on a fresh database. Use the credentials configured in your backend seed.
2. Sign in as Admin. Use Latest email code or the server log to obtain the verification code.
3. Create five tasks, check three and assign them to James Bond before signing out. The assessment specifies no admin listing endpoint. Reloading clears the in-memory JWT and admin list. Created tasks remain on the server.
4. Sign in as jamesbond@example.com using a fresh code. Check the three task titles and initial cache miss. Try creating a task and expect 403 Forbidden. Refresh the list and check for a cache hit.

## Integration assumptions

Edit src/api.js if the Rust DTOs differ. All requests use JSON. Protected calls carry a Bearer token. The server must enforce permissions, code expiry, single use and per-user caching. Restrict seed and email log routes to local development.

| Method and route | Request | Expected success |
|---|---|---|
| POST /seed/users | {} | 2xx |
| POST /auth/login | email, password | login_challenge_id |
| GET /dev/email-logs/latest | | code as a string |
| POST /auth/verify-2fa | login_challenge_id, code | access_token and user with email and role (admin or staff) |
| POST /tasks | title, description, priority, status (todo) | task object with id, directly or under task |
| POST /tasks/assign | task_ids array, assigned_to email | 2xx |
| GET /tasks/view-my-tasks | | tasks array and cache.hit boolean per assessment |

## Browser test

Run `npx playwright install chromium` then `npm test`, or use `CHROME_CHANNEL=chrome npm test` with Google Chrome installed. Playwright intercepts API calls for this test only. Actual backend responses and cache behavior still require live validation.
