import React, { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import {
  ListChecks,
  Mail,
  LockKeyhole,
  ArrowRight,
  Eye,
  EyeOff,
  Terminal,
  RefreshCw,
  LogOut,
  ShieldCheck,
} from "lucide-react";
import { api } from "./api";
import Landscape from "./Landscape";
import "./style.css";

function App() {
  const [session, setSession] = useState(null),
    [busy, setBusy] = useState(false),
    [notice, say] = useState(null),
    [dev, setDev] = useState(false);
  async function run(action) {
    setBusy(true);
    say(null);
    try {
      await action();
    } catch (e) {
      if (session && e.status === 401) setSession(null);
      say({ error: true, text: e.message });
    } finally {
      setBusy(false);
    }
  }
  const message = (
    <div role="status">
      {busy
        ? "Working…"
        : notice && (
            <div className={notice.error ? "error" : "success"}>
              {notice.text}
            </div>
          )}
    </div>
  );
  return (
    <>
      <header>
        <strong>
          <ListChecks className="logo" />
          Taskline
        </strong>
        {session ? (
          <button
            className="light"
            disabled={busy}
            onClick={() => {
              setSession(null);
              say(null);
            }}
          >
            <LogOut />
            Sign out
          </button>
        ) : (
          import.meta.env.DEV && (
            <button
              className="light"
              aria-expanded={dev}
              disabled={busy}
              onClick={() => setDev(!dev)}
            >
              <Terminal />
              Dev tools
            </button>
          )
        )}
      </header>
      <main className={session ? "workspace" : ""}>
        <fieldset disabled={busy}>
          {session ? (
            <Dashboard
              session={session}
              run={run}
              say={say}
              message={message}
            />
          ) : (
            <Login
              {...{ dev, run, say, message }}
              enter={(data) => {
                setSession(data);
                setDev(false);
              }}
            />
          )}
        </fieldset>
      </main>
    </>
  );
}
function Login({ dev, run, say, message, enter }) {
  const [email, setEmail] = useState(""),
    [challenge, setChallenge] = useState(null),
    [visible, toggle] = useState(false);
  function submit(e) {
    e.preventDefault();
    const data = new FormData(e.currentTarget);
    run(async () => {
      if (challenge)
        enter(await api.verify(challenge, data.get("code").trim()));
      else setChallenge(await api.login(email.trim(), data.get("password")));
    });
  }
  return (
    <>
      {dev && (
        <section className="tools">
          <button
            className="light"
            onClick={() =>
              run(async () => {
                await api.seed();
                say({ text: "Admin and James Bond seeded." });
              })
            }
          >
            Seed users
          </button>
          <button
            className="light"
            onClick={() =>
              run(async () => {
                const log = await api.latest();
                say({
                  text: log?.code
                    ? "Latest code: " + log.code
                    : "No code available.",
                });
              })
            }
          >
            Latest email code
          </button>
        </section>
      )}
      <section className="card">
        <Landscape />
        <form key={challenge} onSubmit={submit}>
          <h1>{challenge ? "Check your email" : "Welcome back"}</h1>
          <p>
            {challenge
              ? "Enter the code sent to " + email + ". It expires in 5 minutes."
              : "Sign in to your Taskline workspace."}
          </p>
          {challenge ? (
            <label>
              Verification code
              <input
                autoFocus
                required
                name="code"
                autoComplete="one-time-code"
              />
            </label>
          ) : (
            <>
              <label>
                Email address
                <span>
                  <Mail />
                  <input
                    type="email"
                    autoComplete="username"
                    required
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    placeholder="you@example.com"
                  />
                </span>
              </label>
              <label htmlFor="password">Password</label>
              <span>
                <LockKeyhole />
                <input
                  id="password"
                  type={visible ? "text" : "password"}
                  required
                  name="password"
                  autoComplete="current-password"
                  placeholder="Enter your password"
                />
                <button
                  type="button"
                  className="eye"
                  aria-label={visible ? "Hide password" : "Show password"}
                  onClick={() => toggle(!visible)}
                >
                  {visible ? <EyeOff /> : <Eye />}
                </button>
              </span>
            </>
          )}
          <button className="primary">
            {challenge ? "Verify and sign in" : "Continue"}
            <ArrowRight />
          </button>
          {challenge && (
            <button
              type="button"
              className="light"
              onClick={() => {
                setChallenge(null);
                say(null);
              }}
            >
              Back to sign in
            </button>
          )}
          {message}
        </form>
      </section>
      <small>
        <ShieldCheck />
        Protected by two-factor authentication
      </small>
    </>
  );
}
function Dashboard({ session, run, say, message }) {
  const { access_token: token, user } = session,
    admin = user.role === "admin";
  const [tasks, setTasks] = useState([]),
    [selected, select] = useState([]),
    [hit, cache] = useState(null),
    [probe, show] = useState(false);
  function refresh() {
    return run(async () => {
      const data = await api.mine(token);
      if (!Array.isArray(data?.tasks) || typeof data.cache?.hit !== "boolean")
        throw Error("Expected tasks and cache.hit.");
      setTasks(data.tasks);
      cache(data.cache.hit);
    });
  }
  useEffect(() => {
    if (!admin) refresh();
  }, []);
  function create(e) {
    e.preventDefault();
    const form = e.currentTarget,
      fields = Object.fromEntries(new FormData(form));
    run(async () => {
      let task;
      try {
        task = await api.create(token, fields);
      } catch (e) {
        if (e.status === 403)
          throw Error("403 Forbidden — Only admins can create tasks.");
        throw e;
      }
      if (!admin)
        throw Error("The API unexpectedly allowed staff to create a task.");
      setTasks([...tasks, task]);
      form.reset();
      say({ text: "Task created." });
    });
  }
  function assign() {
    run(async () => {
      await api.assign(token, selected);
      setTasks(
        tasks.map((t) =>
          selected.includes(t.id) ? { ...t, assigned_to: "James Bond" } : t,
        ),
      );
      select([]);
      say({ text: "Assigned " + selected.length + " tasks to James Bond." });
    });
  }
  return (
    <>
      <h1>{admin ? "Admin workspace" : "My tasks"}</h1>
      <p>{user.email}</p>
      {message}
      <div className="grid">
        <section className="card pad">
          <div className="row">
            <h2>
              {admin ? "Created this session" : "Assigned to me"} (
              {tasks.length})
            </h2>
            {!admin && (
              <button className="light" onClick={refresh}>
                <RefreshCw />
                Refresh
              </button>
            )}
          </div>
          {!admin && hit !== null && <p>Cache hit: {String(hit)}</p>}
          {!tasks.length && (admin || hit !== null) && (
            <p>
              {admin
                ? "Create a task to get started."
                : "No tasks assigned yet."}
            </p>
          )}
          {tasks.map((t) => (
            <label className="task" key={t.id}>
              {admin && !t.assigned_to && (
                <input
                  type="checkbox"
                  checked={selected.includes(t.id)}
                  onChange={(e) =>
                    select(
                      e.target.checked
                        ? [...selected, t.id]
                        : selected.filter((id) => id !== t.id),
                    )
                  }
                />
              )}
              <div>
                {t.title}
                <div className="meta">
                  {t.status} · {t.priority} priority{" "}
                  {admin && t.assigned_to && "· " + t.assigned_to}
                </div>
                {t.description}
              </div>
            </label>
          ))}
          {admin && (
            <button
              className="primary"
              disabled={!selected.length}
              onClick={assign}
            >
              Assign to James Bond ({selected.length})
            </button>
          )}
        </section>
        <section className="card pad">
          {!admin && (
            <button className="light" onClick={() => show(!probe)}>
              {probe ? "Cancel" : "Try creating a task"}
            </button>
          )}
          {(admin || probe) && (
            <form onSubmit={create}>
              <h2>New task</h2>
              <label>
                Title
                <input name="title" required pattern=".*\S.*" />
              </label>
              <label>
                Description
                <textarea name="description" />
              </label>
              <label>
                Priority
                <select name="priority" defaultValue="medium">
                  <option>low</option>
                  <option>medium</option>
                  <option>high</option>
                </select>
              </label>
              <button className="primary">Create task</button>
            </form>
          )}
        </section>
      </div>
    </>
  );
}
createRoot(document.getElementById("root")).render(<App />);
