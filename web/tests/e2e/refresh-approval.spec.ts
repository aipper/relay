import { test, expect } from "./fixtures/app";

async function login(page: import("@playwright/test").Page) {
  await page.goto("/");
  await page.waitForLoadState("networkidle", { timeout: 30000 });
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
}

test.describe("卡 4/7：审批决策面与品牌搜索去重", () => {
  test.beforeEach(async ({ page }) => {
    await login(page);
  });

  test("品牌/搜索框各一处，内层 sl-appbar 已移除", async ({ page }) => {
    await expect(page.locator(".sl-brand")).toHaveCount(0);
    await expect(page.getByText("CodeRemote")).toHaveCount(0);
    await expect(page.locator(".sl-search input[type=search]")).toHaveCount(1);
    await expect(page.locator(".sl-search input")).toHaveAttribute("placeholder", "搜索会话（标题 / 项目 / host）");
    const brands = await page.getByText("Relay", { exact: true }).count();
    expect(brands).toBe(1);
  });

  test("审批模态按钮层级、无 context-bar 入口、Esc 关闭与焦点归还", async ({ page }) => {
    await page.locator("button.sl-row").filter({ hasText: "待审批" }).first().click();

    const dialog = page.getByRole("dialog");
    await expect(dialog).toBeVisible({ timeout: 10000 });
    await expect(dialog.getByRole("button", { name: "取消" })).toHaveClass(/btn-ghost/);
    await expect(dialog.getByRole("button", { name: "拒绝" })).toHaveClass(/btn-outline/);
    await expect(dialog.getByRole("button", { name: "中止运行" })).toHaveClass(/btn-danger-outline/);
    await expect(dialog.getByRole("button", { name: "同意" })).toHaveClass(/btn-primary/);
    await expect(page.locator(".btn-approval")).toHaveCount(0);

    await expect(dialog.getByRole("button", { name: "取消" })).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);

    const opener = page.getByTestId("open-approval-detail");
    await expect(opener).toBeVisible();
    await opener.click();
    await expect(page.getByRole("dialog")).toBeVisible();
    await expect(page.getByRole("dialog").getByRole("button", { name: "取消" })).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(opener).toBeFocused();
  });
});
