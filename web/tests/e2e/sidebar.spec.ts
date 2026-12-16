import { test, expect } from "./fixtures/app";

async function login(page: import("@playwright/test").Page) {
  await page.goto("/");
  await page.waitForLoadState("networkidle", { timeout: 30000 });
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
}

test.describe("侧栏", () => {
  test.beforeEach(async ({ page }) => {
    await login(page);
  });

  test("Sessions / Files 双 tab 切换", async ({ page }) => {
    await expect(page.getByTestId("sidebar-tab-sessions")).toHaveAttribute("aria-selected", "true");
    await expect(page.locator("button.sl-row").first()).toBeVisible();

    await page.getByTestId("sidebar-tab-files").click();
    await expect(page.getByTestId("sidebar-tab-files")).toHaveAttribute("aria-selected", "true");
    await expect(page.getByText("文件（run cwd）")).toBeVisible();
    await expect(page.locator("button.sl-row")).toHaveCount(0);

    await page.getByTestId("sidebar-tab-sessions").click();
    await expect(page.locator("button.sl-row").first()).toBeVisible();
  });

  test("host 分组折叠并显示计数", async ({ page }) => {
    const header = page.locator(".sl-group-header").first();
    await expect(header).toContainText("Development");
    await expect(header.locator(".sl-badge-run")).toHaveText("1");
    await expect(header.locator(".sl-badge-wait")).toHaveText("1");

    await header.click();
    await expect(header).toHaveAttribute("aria-expanded", "false");
    await expect(page.locator("button.sl-row")).toHaveCount(0);

    await header.click();
    await expect(header).toHaveAttribute("aria-expanded", "true");
    await expect(page.locator("button.sl-row").first()).toBeVisible();
  });

  test("会话行右键菜单：跳转/刷新/停止，Esc 关闭", async ({ page }) => {
    const row = page.locator("button.sl-row").first();
    await row.click({ button: "right" });
    const menu = page.locator(".sl-menu");
    await expect(menu).toBeVisible();
    await expect(menu.getByRole("menuitem", { name: "跳转" })).toBeVisible();
    await expect(menu.getByRole("menuitem", { name: "刷新" })).toBeVisible();
    await expect(menu.getByRole("menuitem", { name: "停止" })).toBeVisible();

    await page.keyboard.press("Escape");
    await expect(menu).toHaveCount(0);

    await page.locator(".sl-row-wrap").first().locator(".sl-more").click();
    await expect(menu).toBeVisible();
    await menu.getByRole("menuitem", { name: "跳转" }).click();
    await expect(page.locator(".chat-feed")).toBeVisible({ timeout: 10000 });
  });
});
