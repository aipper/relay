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

test.describe("Provider Session 导入与 Thread Fork", () => {
  test.beforeEach(async ({ page }) => { await login(page); });

  test("Provider 会话列表展示未绑定/已绑定/不可恢复状态", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    const panel = page.getByTestId("provider-session-import");
    await expect(panel).toBeVisible({ timeout: 10000 });
    await expect(panel.locator('[data-provider-session="ses-unbound-1"]')).toContainText("未绑定");
    await expect(panel.locator('[data-provider-session="ses-bound-1"]')).toContainText("已绑定");
    await expect(panel.locator('[data-provider-session="ses-unavailable-1"]')).toContainText("会话不存在");
    await expect(panel.locator('[data-provider-session="ses-unavailable-1"] .ps-action')).toBeDisabled();
  });

  test("搜索 Provider 会话", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    const panel = page.getByTestId("provider-session-import");
    await expect(panel.locator(".ps-row")).toHaveCount(3, { timeout: 10000 });
    await page.getByRole("searchbox", { name: "搜索 Provider 会话" }).fill("登录修复");
    await expect(panel.locator(".ps-row")).toHaveCount(1, { timeout: 10000 });
    await expect(panel).toContainText("ses-unbound-1");
  });

  test("未绑定会话选择后预填项目并可恢复打开 Thread", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    const panel = page.getByTestId("provider-session-import");
    await panel.locator('[data-provider-session="ses-unbound-1"] .ps-main').click();
    await expect(page.getByTestId("provider-session-selected")).toBeVisible();
    await expect(page.locator("#provider-project-select")).toHaveValue("proj-relay");
    const restoreBtn = page.getByRole("button", { name: "恢复并打开 Thread" });
    await expect(restoreBtn).toBeEnabled();
    await restoreBtn.click();
    await expect(page.getByText("已恢复 Provider 会话")).toBeVisible({ timeout: 15000 });
    await expect(page.getByTestId("thread-id")).toContainText("thr-resume-");
  });

  test("未绑定会话缺少 Project 时恢复按钮禁用并提示", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    const panel = page.getByTestId("provider-session-import");
    await panel.locator('[data-provider-session="ses-unbound-1"] .ps-main').click();
    await expect(page.getByTestId("provider-session-selected")).toBeVisible();
    await page.locator("#provider-project-select").selectOption("");
    await expect(page.getByRole("button", { name: "恢复并打开 Thread" })).toBeDisabled();
    await expect(page.getByTestId("provider-session-selected")).toContainText("请选择项目");
  });

  test("已绑定会话可打开所属 Thread", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    const panel = page.getByTestId("provider-session-import");
    await panel.locator('[data-provider-session="ses-bound-1"] .ps-main').click();
    await expect(page.getByTestId("thread-id")).toContainText("thr-002", { timeout: 10000 });
  });

  test("Fork 当前会话创建新 Thread 且不复制旧事件", async ({ page }) => {
    await page.locator("button.sl-row").filter({ hasText: "relay" }).first().click();
    await expect(page.getByTestId("thread-id")).toContainText("thr-001", { timeout: 10000 });
    await page.getByTestId("thread-fork-btn").click();
    await expect(page.getByText("已 Fork 到新会话")).toBeVisible({ timeout: 15000 });
    await expect(page.getByTestId("thread-id")).toContainText("thr-fork-");
    await expect(page.getByTestId("run-boundary")).toHaveCount(1);
  });

  test("Fork 失败展示错误且不切换 Thread", async ({ page }) => {
    await page.locator("button.sl-row").filter({ hasText: "relay" }).first().click();
    await expect(page.getByTestId("thread-id")).toContainText("thr-001", { timeout: 10000 });
    await page.evaluate(() => { (window as any).__e2eThreadForkFail = "handoff_write_failed"; });
    await page.getByTestId("thread-fork-btn").click();
    await expect(page.getByTestId("thread-action-error")).toContainText("handoff_write_failed", { timeout: 10000 });
    await expect(page.getByTestId("thread-id")).toContainText("thr-001");
  });
});
