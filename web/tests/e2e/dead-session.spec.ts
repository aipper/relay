import { test, expect } from "./fixtures/app";

async function login(page: import("@playwright/test").Page) {
  await page.goto("/");
  await page.waitForLoadState("domcontentloaded");
  await page.waitForTimeout(1000);
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByRole("button", { name: "会话" })).toBeVisible({ timeout: 30000 });
}

async function openRun001(page: import("@playwright/test").Page) {
  const run001Row = page.locator("button.sl-row").filter({ hasText: "relay" });
  await run001Row.first().click();
  await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
}

async function sendChat(page: import("@playwright/test").Page, text: string) {
  await page.getByTestId("chat-input").fill(text);
  await page.getByTestId("chat-send").click();
}

function mockInputWith410(
  page: import("@playwright/test").Page,
  reason: "unknown_run" | "stale_run" | null,
) {
  return page.evaluate((r) => {
    (window as unknown as Record<string, unknown>).__e2eInputGone = r ? { "run-001": r } : null;
  }, reason);
}

test.describe("WEB-076 死会话提示 + 一键新建", () => {
  test("stale_run 410 → 会话已结束提示 → 点新建跳转到新会话", async ({ page }) => {
    await login(page);
    await openRun001(page);
    await mockInputWith410(page, "stale_run");

    await sendChat(page, "hello dead session");
    const banner = page.getByTestId("dead-session-banner");
    await expect(banner).toBeVisible({ timeout: 10000 });
    await expect(banner).toContainText("会话已结束");

    const staleCard = page.locator('.sl-row[data-stale="1"]');
    const backButton = page.getByRole("button", { name: "返回" });
    if (await backButton.isVisible().catch(() => false)) {
      await backButton.click();
      await expect(staleCard.first()).toBeVisible();
      await staleCard.first().click();
      await expect(banner).toBeVisible();
    } else {
      await expect(staleCard.first()).toBeVisible();
    }

    await page.getByTestId("dead-session-new").click();
    await expect(page.getByText("已启动")).toBeVisible({ timeout: 15000 });
    await expect(banner).toHaveCount(0);

    await sendChat(page, "hello new session");
    await expect(page.getByTestId("dead-session-banner")).toHaveCount(0);
  });

  test("unknown_run 410 → 会话不存在提示", async ({ page }) => {
    await login(page);
    await openRun001(page);
    await mockInputWith410(page, "unknown_run");

    await sendChat(page, "hello ghost session");
    const banner = page.getByTestId("dead-session-banner");
    await expect(banner).toBeVisible({ timeout: 10000 });
    await expect(banner).toContainText("会话不存在");
  });

  test("死会话再次发送 → 先确认", async ({ page }) => {
    await login(page);
    await openRun001(page);
    await mockInputWith410(page, "stale_run");

    await sendChat(page, "first message");
    await expect(page.getByTestId("dead-session-banner")).toBeVisible({ timeout: 10000 });

    await sendChat(page, "second message");
    const confirm = page.getByTestId("stale-confirm");
    await expect(confirm).toBeVisible({ timeout: 10000 });

    await page.getByRole("button", { name: "取消" }).click();
    await expect(confirm).toHaveCount(0);
  });

  test("正常会话 204 → 零打扰", async ({ page }) => {
    await login(page);
    await openRun001(page);
    await mockInputWith410(page, null);

    await sendChat(page, "hello live session");
    await page.waitForTimeout(1000);
    await expect(page.getByTestId("dead-session-banner")).toHaveCount(0);
    await expect(page.getByTestId("stale-confirm")).toHaveCount(0);
  });
});
