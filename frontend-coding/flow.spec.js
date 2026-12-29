import { test, expect } from "@playwright/test";
test("admin assignment and staff permissions", async ({ page }) => {
  let role = "admin",
    tasks = [],
    assigned = [],
    hit = false;
  await page.route("**/api/**", async (route) => {
    const req = route.request(),
      path = new URL(req.url()).pathname.slice(4),
      body = req.postDataJSON();
    const send = (json, status = 200) => route.fulfill({ json, status });
    if (path === "/auth/login") return send({ login_challenge_id: "id" });
    if (path === "/auth/verify-2fa")
      return send({
        access_token: role,
        user: { role, email: role + "@example.com" },
      });
    expect(req.headers().authorization).toBe("Bearer " + role);
    if (path === "/tasks") {
      if (role === "staff") return send({}, 403);
      const task = { ...body, id: tasks.length + 1 };
      tasks.push(task);
      return send(task);
    }
    if (path === "/tasks/assign") {
      expect(body.assigned_to).toBe("jamesbond@example.com");
      assigned = tasks.filter((t) => body.task_ids.includes(t.id));
      return send({});
    }
    if (path === "/tasks/view-my-tasks") {
      const response = { tasks: assigned, cache: { hit } };
      hit = true;
      return send(response);
    }
    return send({}, 404);
  });
  await page.goto("/");
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  async function login() {
    await page.getByLabel("Email address").fill(role + "@example.com");
    await page.getByPlaceholder("Enter your password").fill("example");
    await click("Continue");
    await page.getByLabel("Verification code").fill("012345");
    await click("Verify and sign in");
  }
  await login();
  for (let i = 1; i <= 5; i++) {
    await page.getByLabel("Title").fill("Task " + i);
    await click("Create task");
    await expect(page.getByRole("checkbox")).toHaveCount(i);
  }
  for (const i of [0, 2, 4]) await page.getByRole("checkbox").nth(i).check();
  await click("Assign to James Bond (3)");
  await expect(page.getByRole("status")).toContainText("Assigned 3");
  await click("Sign out");
  role = "staff";
  await page.setViewportSize({ width: 375, height: 812 });
  await login();
  await expect(page.getByText("Cache hit: false")).toBeVisible();
  await expect(page.locator(".task")).toHaveCount(3);
  await click("Try creating a task");
  await page.getByLabel("Title").fill("Blocked");
  await click("Create task");
  await expect(page.getByRole("status")).toContainText("403 Forbidden");
  await click("Refresh");
  await expect(page.getByText("Cache hit: true")).toBeVisible();
});
