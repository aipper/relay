import { test, expect } from "./fixtures/app";

test.describe("P2 close 三态与 host_offline（SRV-002）", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "连接三态固定 1440 视口用例");
  });

  async function login(page: import("@playwright/test").Page) {
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.goto("/");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(400);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
    await expect(page.locator("button.sl-row").first()).toBeVisible({ timeout: 10000 });
  }

  test("4401 auth_failed 清会话并回到登录页", async ({ page }) => {
    await login(page);
    await page.evaluate(() => (window as unknown as Record<string, (...args: unknown[]) => void>).__e2eCloseAppSocket(4401, "auth_failed"));
    await expect(page.getByRole("textbox", { name: "用户名" })).toBeVisible({ timeout: 10000 });
    await expect(page.getByText("登录已过期")).toBeVisible({ timeout: 5000 });
    await expect(page.locator(".conn-badge")).toHaveCount(0);
  });

  test("4408 slow_client 显示连接受限", async ({ page }) => {
    await login(page);
    await page.evaluate(() => (window as unknown as Record<string, (...args: unknown[]) => void>).__e2eCloseAppSocket(4408, "slow_client"));
    const badge = page.locator('.conn-badge[data-issue="limited"]');
    await expect(badge).toBeVisible();
    await expect(badge).toContainText("连接受限，稍后重试");
    await expect(badge).not.toHaveAttribute("data-issue", "auth");
  });

  test("4429 connection_limit 显示连接受限", async ({ page }) => {
    await login(page);
    await page.evaluate(() => (window as unknown as Record<string, (...args: unknown[]) => void>).__e2eCloseAppSocket(4429, "connection_limit"));
    const badge = page.locator('.conn-badge[data-issue="limited"]');
    await expect(badge).toBeVisible();
    await expect(badge).toContainText("连接受限，稍后重试");
  });

  test("run.host_offline 将对应 run 标为主机离线并更新 host 在线状态", async ({ page }) => {
    await login(page);
    await page.evaluate(() =>
      (window as unknown as Record<string, (msg: unknown) => void>).__e2eEmitAppMessage({
        type: "run.host_offline",
        ts: new Date().toISOString(),
        host_id: "host-dev",
        run_id: "run-001",
        data: {
          host_id: "host-dev",
          reason: "host_disconnected",
          close_code: 4404,
          host_close_reason: "host_offline",
        },
      }),
    );
    const rowState = page
      .locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row')
      .filter({ has: page.locator('.run-state[data-state="offline"]') })
      .first();
    await expect(rowState).toBeVisible();
    await expect(rowState.locator(".run-state")).toContainText("主机离线");

    await rowState.click();
    await expect(page.locator('.context-bar .dot[data-online="0"]')).toBeVisible({ timeout: 10000 });
  });
});
