import { test, expect } from "./fixtures/app";

async function login(page: import("@playwright/test").Page) {
  await page.goto("/");
  await page.waitForLoadState("networkidle", { timeout: 30000 });
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
}

test.describe("详情头部模型切换", () => {
  test.beforeEach(async ({ page }) => {
    await login(page);
  });

  test("展示 host 模型列表并切默认模型", async ({ page }) => {
    await page.locator("button.sl-row").first().click();
    const select = page.getByTestId("host-default-model");
    await expect(select).toBeVisible({ timeout: 10000 });
    await expect(select).toHaveValue("gpt-4o");

    await select.selectOption("claude-3-5-sonnet");

    await expect(page.getByText(/默认模型：gpt-4o → claude-3-5-sonnet/)).toBeVisible({ timeout: 5000 });
    await expect(select).toHaveValue("claude-3-5-sonnet");
  });
});
