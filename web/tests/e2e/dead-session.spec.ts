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

async function openThread(page: import("@playwright/test").Page, title: string) {
  const row = page.locator("button.sl-row").filter({ hasText: title });
  await row.first().click();
  await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
}

async function sendChat(page: import("@playwright/test").Page, text: string) {
  await page.getByTestId("chat-input").fill(text);
  await page.getByTestId("chat-send").click();
}

test.describe("Thread 自动恢复上下文与失败恢复", () => {
  test.beforeEach(async ({ page }) => {
    await login(page);
  });

  test("活动 Run：发送走 Thread input，不出现恢复或错误提示", async ({ page }) => {
    await openThread(page, "relay");
    await sendChat(page, "hello active thread");
    await page.waitForTimeout(800);
    await expect(page.getByTestId("thread-input-error")).toHaveCount(0);
    await expect(page.getByTestId("thread-resume-state")).toHaveCount(0);
  });

  test("已结束且可恢复：展示恢复提示，发送后自动恢复为新 Run", async ({ page }) => {
    await openThread(page, "web");
    const hint = page.getByTestId("thread-resume-state");
    await expect(hint).toBeVisible({ timeout: 10000 });
    await expect(hint).toContainText("已结束 · 发送将恢复上次上下文");

    await sendChat(page, "继续上次工作");
    await expect(hint).toHaveCount(0, { timeout: 15000 });
    await expect(page.getByTestId("thread-input-error")).toHaveCount(0);
    await expect(page.getByTestId("thread-id")).toContainText("thr-002");
  });

  test("自动恢复失败：显示错误与开启新上下文入口，点击后同一 Thread 新 Run 出现清空分界", async ({ page }) => {
    await openThread(page, "web");
    await page.evaluate(() => { (window as any).__e2eThreadInputResumeFail = "provider_session_not_found"; });
    await sendChat(page, "继续但恢复失败");
    const err = page.getByTestId("thread-input-error");
    await expect(err).toBeVisible({ timeout: 10000 });
    await expect(err).toContainText("恢复上次上下文失败");

    await err.getByRole("button", { name: "开启新上下文" }).click();
    await expect(err).toHaveCount(0, { timeout: 10000 });
    await expect(page.getByTestId("context-cleared-boundary")).toBeVisible({ timeout: 10000 });
    await expect(page.getByTestId("thread-id")).toContainText("thr-002");
  });
});
