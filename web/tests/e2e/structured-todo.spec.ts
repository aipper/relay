import { test, expect } from "./fixtures/app";

test.describe("WEB-074 OpenCode 结构化 todo 展示与自动刷新", () => {
  async function login(page: import("@playwright/test").Page, path = "/") {
    await page.goto(path);
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(400);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByRole("button", { name: "会话" }).first()).toBeVisible({ timeout: 15000 });
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  }

  test("结构化 session todo 优先展示，隐藏文本回落并保留本地补充", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page, "/?e2e_todo=1");
    await page.locator('[data-thread-id="thr-001"]').first().click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
    await page.getByTestId("wb-tab-todos").click();

    const panel = page.getByTestId("structured-todos");
    await expect(panel).toBeVisible();
    await expect(panel).toContainText("OpenCode 计划");
    await expect(page.getByTestId("structured-todo-progress")).toHaveText("已完成 1 / 3");
    const items = page.getByTestId("structured-todo-item");
    await expect(items).toHaveCount(3);
    await expect(items.nth(0)).toContainText("梳理任务范围");
    await expect(items.nth(0)).toHaveAttribute("data-status", "completed");
    await expect(items.nth(1)).toContainText("实现待办面板");
    await expect(items.nth(1)).toHaveAttribute("data-status", "in_progress");
    await expect(items.nth(2)).toContainText("补充回归测试");
    await expect(items.nth(2)).toHaveAttribute("data-status", "pending");
    await expect(page.locator(".todo-suggestions")).toHaveCount(0);
    await expect(page.locator(".todo-local-head")).toHaveText("本地补充");
    await expect(page.locator(".todo-add-row input")).toBeVisible();
  });

  test("WS run.todo 到达后自动刷新 completed 计数", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page, "/?e2e_todo=1");
    await page.locator('[data-thread-id="thr-001"]').first().click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
    await page.getByTestId("wb-tab-todos").click();
    await expect(page.getByTestId("structured-todo-progress")).toHaveText("已完成 1 / 3");

    await page.evaluate(() => {
      const w = window as unknown as { __e2eEmitAppMessage?: (payload: unknown) => void };
      w.__e2eEmitAppMessage?.({
        type: "run.todo",
        ts: new Date().toISOString(),
        host_id: "host-dev",
        run_id: "run-001",
        data: {
          todos: [
            { content: "梳理任务范围", status: "completed", priority: "high" },
            { content: "实现待办面板", status: "completed", priority: "high" },
            { content: "补充回归测试", status: "in_progress", priority: "medium" },
          ],
        },
      });
    });

    await expect(page.getByTestId("structured-todo-progress")).toHaveText("已完成 2 / 3");
    const items = page.getByTestId("structured-todo-item");
    await expect(items.nth(1)).toHaveAttribute("data-status", "completed");
    await expect(items.nth(1)).toContainText("已完成");
    await expect(items.nth(2)).toHaveAttribute("data-status", "in_progress");
    await expect(items.nth(2)).toContainText("进行中");
  });

  test("结构化 todo 缺失时回落文本建议并可加入本地补充", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page, "/?e2e_todo=fallback");
    await page.locator('[data-thread-id="thr-001"]').first().click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
    await page.getByTestId("wb-tab-todos").click();

    await expect(page.getByTestId("structured-todos")).toHaveCount(0);
    const suggestions = page.locator(".todo-suggestions");
    await expect(suggestions).toBeVisible();
    await expect(suggestions).toContainText("建议（来自输出）");
    await expect(suggestions).toContainText("文本建议项");
    await expect(suggestions).toContainText("清单建议项");
    await suggestions.locator("li").filter({ hasText: "文本建议项" }).getByRole("button", { name: "添加" }).click();
    await expect(page.locator(".todo-list")).toContainText("文本建议项");
  });
});

test("结构化 todo 存在但为空时不回落文本建议", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?e2e_todo=empty");
  await page.waitForLoadState("domcontentloaded");
  await page.waitForTimeout(400);
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByRole("button", { name: "会话" }).first()).toBeVisible({ timeout: 15000 });
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  await page.locator('[data-thread-id="thr-001"]').first().click();
  await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
  await page.getByTestId("wb-tab-todos").click();

  await expect(page.getByTestId("structured-todos")).toContainText("OpenCode 暂无计划");
  await expect(page.getByTestId("structured-todo-progress")).toHaveCount(0);
  await expect(page.locator(".todo-suggestions")).toHaveCount(0);
  await expect(page.locator(".wb-empty")).toHaveCount(0);
});
