import { test, expect } from "./fixtures/app";

test.describe("WEB-032 会话详情错误摘要", () => {
  async function login(page: import("@playwright/test").Page) {
    await page.goto("/?e2e_error=1");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(500);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByRole("button", { name: "会话" }).first()).toBeVisible({ timeout: 15000 });
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  }

  test("历史错误运行显示 exit_code + 最后 200 字符 stderr + 工具失败", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await page.locator('[data-thread-id="thr-err"]').first().click();

    const summary = page.getByTestId("error-summary");
    await expect(summary).toBeVisible({ timeout: 10000 });
    await expect(page.getByTestId("error-summary-exit")).toHaveText("exit_code 2");
    await expect(page.getByTestId("error-summary-tool")).toHaveText("工具调用失败");
    await expect(summary).toContainText("仅显示最后 200 字符");
    const stderr = await page.getByTestId("error-summary-stderr").innerText();
    expect(Array.from(stderr)).toHaveLength(200);
    expect(stderr.endsWith("-TAIL_ERR")).toBe(true);
    expect(stderr.startsWith("prefix-")).toBe(false);
    await expect(page.locator('.detail-head .run-state[data-state="error"]')).toBeVisible();
    await expect(page.locator('.detail-head .run-state[data-state="error"]')).toContainText("错误");
  });

  test("实时 run.output stderr + tool.result ok=false + run.exited 即时更新摘要", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await page.locator('[data-thread-id="thr-001"]').first().click();

    const summary = page.getByTestId("error-summary");
    await expect(summary).toBeVisible({ timeout: 10000 });
    await expect(page.getByTestId("error-summary-exit")).toHaveText("exit_code 7");
    await expect(page.getByTestId("error-summary-tool")).toHaveText("工具调用失败");
    await expect(page.getByTestId("error-summary-stderr")).toContainText("live-boom");
    await expect(page.locator('.detail-head .run-state[data-state="error"]')).toBeVisible();
  });

  test("正常结束会话不显示错误摘要", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await page.locator('[data-thread-id="thr-002"]').first().click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
    await expect(page.getByTestId("error-summary")).toHaveCount(0);
  });
});
