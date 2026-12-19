import { test, expect } from "./fixtures/app";

async function login(page: import("@playwright/test").Page) {
  await page.goto("/");
  await page.waitForLoadState("domcontentloaded");
  await page.waitForTimeout(800);
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByRole("button", { name: "会话" })).toBeVisible({ timeout: 30000 });
}

test.describe("Thread 新建", () => {
  test.beforeEach(async ({ page }) => { await login(page); });

  test("启动页不再提供旧 Session ID 输入框", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    await expect(page.getByRole("heading", { name: "已有 Provider 会话" }).or(page.getByText("已有 Provider 会话").first())).toBeVisible({ timeout: 10000 });
    await expect(page.locator("input[placeholder='ses_xxx 或留空新建']")).toHaveCount(0);
  });

  test("新目录启动创建新 Thread，run.start 不带旧 opencode_session_id", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    await page.locator("input[placeholder='/path/to/project']").fill("/tmp");
    await page.locator("main").getByRole("button", { name: /^启动$/ }).click();
    await expect(page.getByText("已启动")).toBeVisible({ timeout: 15000 });
    await expect(page.getByTestId("thread-id")).toBeVisible({ timeout: 10000 });
    const last = await page.evaluate(() => (window as any).__e2eLastRunStart);
    expect(last).toBeTruthy();
    expect(last.opencode_session_id).toBeUndefined();
  });
});
