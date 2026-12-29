export const recipient = "jamesbond@example.com";
async function request(path, body, token) {
  const response = await fetch("/api" + path, {
    method: body ? "POST" : "GET",
    cache: "no-store",
    headers: {
      ...(body && { "Content-Type": "application/json" }),
      ...(token && { Authorization: "Bearer " + token }),
    },
    body: JSON.stringify(body),
  });
  const data = await response.json().catch(() => null);
  if (!response.ok)
    throw Object.assign(
      new Error(
        data?.message ||
          data?.error ||
          "Request failed (" + response.status + "). Check the Rust API.",
      ),
      { status: response.status },
    );
  return data;
}
export const api = {
  seed: () => request("/seed/users", {}),
  latest: () => request("/dev/email-logs/latest"),
  async login(email, password) {
    const data = await request("/auth/login", { email, password });
    if (!data?.login_challenge_id) throw Error("Missing login challenge.");
    return data.login_challenge_id;
  },
  async verify(login_challenge_id, code) {
    const data = await request("/auth/verify-2fa", {
      login_challenge_id,
      code,
    });
    if (!data?.access_token || !["admin", "staff"].includes(data.user?.role))
      throw Error("Expected access_token and user.role from verification.");
    return data;
  },
  async create(token, fields) {
    const data = await request("/tasks", { ...fields, status: "todo" }, token);
    const task = data?.task ?? data;
    if (task?.id == null)
      throw Error("Task response missing ID. Check the API before retrying.");
    return task;
  },
  assign: (token, task_ids) =>
    request("/tasks/assign", { task_ids, assigned_to: recipient }, token),
  mine: (token) => request("/tasks/view-my-tasks", undefined, token),
};
