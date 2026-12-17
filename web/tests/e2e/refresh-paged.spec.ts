import { test, expect } from "./fixtures/app";

test.describe("5.2 ChatFeed 窗口化与更早分页", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "固定 390×844 视口由 desktop 项目驱动");
  });

  test("150 块窗口 + 加载更早用 before_id 拉取并展开", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/?e2e_paged=1");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(400);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });

    await page.locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row').first().click();
    await expect(page.locator(".chat-feed .chat-row")).toHaveCount(150, { timeout: 10000 });

    const firstWindowRow = page.locator(".chat-feed .chat-row").first();
    await expect(firstWindowRow).toContainText("较早提问 #231");
    await expect(page.locator(".earlier-bar .earlier-btn")).toHaveText("加载更早");
    await expect(page.locator(".earlier-bar .earlier-hint")).toContainText("还有 50 块");

    await page.locator(".earlier-bar .earlier-btn").click();
    await expect(page.locator(".chat-feed .chat-row")).toHaveCount(380, { timeout: 10000 });
    const requests = await page.evaluate(() => (window as unknown as Record<string, any>).__e2eMessageRequests as string[]);
    expect(requests.some((u) => u.includes("/sessions/run-001/messages") && u.includes("before_id=181"))).toBe(true);
    await expect(page.locator(".chat-feed .chat-row").first()).toContainText("较早提问 #1");
    await expect(page.locator(".earlier-bar")).toHaveCount(0);

    const overflow = await page.evaluate(() => ({
      docScrollWidth: document.documentElement.scrollWidth,
      innerWidth: window.innerWidth,
      docScrollHeight: document.documentElement.scrollHeight,
      innerHeight: window.innerHeight,
    }));
    expect(overflow.docScrollWidth).toBeLessThanOrEqual(overflow.innerWidth);
    expect(overflow.docScrollHeight).toBeLessThanOrEqual(overflow.innerHeight);
  });
});
