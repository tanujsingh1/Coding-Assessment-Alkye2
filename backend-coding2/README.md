# Task API

## Caching for GET /tasks/view-my-tasks

The server uses the authenticated user ID from the JWT as the cache key.
The first request reads SQLite and returns `cache.hit = false`. Subsequent
requests reuse the cached list, including an empty list, and return
`cache.hit = true`.

`POST /tasks/assign` invalidates the new and previous assignees' lists.
Their next request reloads SQLite. Other users keep their cached results.
Creating an unassigned task leaves existing lists unchanged.

The in-memory cache is shared by Actix workers in one process. It resets
on restart and has no time-based expiration. Separate server processes
and direct database edits can leave cached lists stale. Use a shared cache
such as Redis with coordinated invalidation for multiple instances.
Assignment is currently the only task update operation. Any future edit
or delete handler must invalidate the affected users' lists too.

## Task fields and migrations

Run `DEV_MODE=true cargo run` for local validation and `cargo test` for the
backend suite. Startup applies the SQLx migrations in `migrations/` automatically.
Existing tasks retain their assignments and default to status `todo` and
priority `medium`.

`POST /tasks` accepts a required title, an optional description, a status
(`todo`, `in_progress`, or `done`) and a priority (`high`, `medium`, or `low`).
Omitted status and priority use the same defaults as migrated tasks.

Example first response from `GET /tasks/view-my-tasks` after assigning three tasks

```json
{
  "user": {"email": "jamesbond@example.com", "role": "staff"},
  "tasks": [
    {"id": 1, "title": "Mission 1", "description": "", "status": "todo", "priority": "high", "assigned_to": "jamesbond@example.com"},
    {"id": 3, "title": "Mission 3", "description": "", "status": "todo", "priority": "medium", "assigned_to": "jamesbond@example.com"},
    {"id": 5, "title": "Mission 5", "description": "", "status": "todo", "priority": "low", "assigned_to": "jamesbond@example.com"}
  ],
  "summary": {"total_assigned_tasks": 3},
  "cache": {"hit": false}
}
```
