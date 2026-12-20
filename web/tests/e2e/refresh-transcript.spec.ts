import { test, expect } from "./fixtures/app";

test.describe("卡 3/5 详情 transcript 与事件徽章（4.3）", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "详情取景固定在桌面/390 显式视口");
  });

  async function login(page: import("@playwright/test").Page) {
    await page.goto("/");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(400);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  }

  async function openRelayRun(page: import("@playwright/test").Page) {
    await page.locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row').click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
    await expect(page.locator(".chat-feed")).toBeVisible();
  }

  test("上下文条常驻；transcript 72ch 居中；时间戳收进 meta 行", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await openRelayRun(page);

    const bar = page.getByTestId("detail-context-bar");
    await expect(bar).toBeVisible();
    await expect(bar).toContainText("host-dev");
    await expect(bar).toContainText("/home/ab/projects/relay");
    await expect(bar).toContainText("run-001");
    await expect(bar).toContainText("opencode");
    await expect(bar).toContainText("上下文");
    await expect(page.getByTestId("context-meter")).toBeVisible();
    await expect(page.getByTestId("context-meter")).toHaveAttribute("data-state", "unknown");

    const geometry = await page.evaluate(() => {
      const feed = document.querySelector(".chat-feed") as HTMLElement;
      const col = document.querySelector(".feed-column") as HTMLElement;
      const fr = feed.getBoundingClientRect();
      const cr = col.getBoundingClientRect();
      const cs = getComputedStyle(col);
      return {
        feedWidth: Math.round(fr.width),
        colWidth: Math.round(cr.width),
        leftGap: Math.round(cr.left - fr.left),
        rightGap: Math.round(fr.right - cr.right),
        maxWidth: cs.maxWidth,
        colCenter: cr.left + cr.width / 2,
        feedCenter: fr.left + fr.width / 2,
        chatTsCount: document.querySelectorAll(".chat-ts").length,
        metaCount: document.querySelectorAll(".chat-row .chat-time").length,
        bubbleCount: document.querySelectorAll(".chat-bubble").length,
      };
    });
    expect(geometry.feedWidth).toBeGreaterThan(600);
    expect(geometry.colWidth).toBeLessThan(geometry.feedWidth - 40);
    expect(geometry.maxWidth).not.toBe("none");
    expect(Math.abs(geometry.colCenter - geometry.feedCenter)).toBeLessThanOrEqual(2);
    expect(Math.abs(geometry.leftGap - geometry.rightGap)).toBeLessThanOrEqual(2);
    expect(geometry.chatTsCount).toBe(0);
    expect(geometry.metaCount).toBeGreaterThanOrEqual(4);
    expect(geometry.bubbleCount).toBeGreaterThanOrEqual(2);
  });

  test("徽章词表 6 项齐全；工具结果默认折叠单行，点开看全文", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await openRelayRun(page);

    await expect(page.locator('.event-badge[data-kind="system"]').first()).toBeVisible();
    await expect(page.locator('.event-badge[data-kind="assistant"]').first()).toBeVisible();
    await expect(page.locator('.event-badge[data-kind="tool_call"]').first()).toHaveText("工具调用");
    await expect(page.locator('.event-badge[data-kind="tool_result"]').first()).toHaveText("工具结果");

    const toolCards = page.locator(".tool-card");
    await expect(toolCards).toHaveCount(2);
    for (const card of await toolCards.all()) {
      expect(await card.evaluate((el) => (el as HTMLDetailsElement).open)).toBe(false);
      const h = await card.locator("summary").evaluate((el) => Math.round(el.getBoundingClientRect().height));
      expect(h).toBeLessThanOrEqual(40);
    }
    await toolCards.first().locator("summary").click();
    await expect(toolCards.first().locator(".tool-json")).toBeVisible();
    expect(await toolCards.first().evaluate((el) => (el as HTMLDetailsElement).open)).toBe(true);

    // 用户输入徽章（fixture 默认带一条用户消息）。
    await expect(page.locator('.event-badge[data-kind="user"]').first()).toBeVisible();
    await expect(page.locator('.event-badge[data-kind="user"]').first()).toHaveText("用户输入");
    // 审批徽章：打开待审批会话（关闭自动弹窗后仍可在事件流看到审批行）。
    await page.locator('.sl-project-group[data-project-id="proj-tmp"] button.sl-row').click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
    await page.keyboard.press("Escape");
    await expect(page.locator('.event-badge[data-kind="approval"]').first()).toBeVisible({ timeout: 10000 });
    await expect(page.locator('.event-badge[data-kind="approval"]').first()).toHaveText("审批");
  });

  test("390 详情上下文条常驻显示 host·cwd 与上下文计量，无横向溢出", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await login(page);
    await openRelayRun(page);

    const bar = page.getByTestId("detail-context-bar");
    await expect(bar).toBeVisible();
    await expect(bar).toContainText("host-dev");
    await expect(bar).toContainText("/home/ab/projects/relay");
    await expect(bar).toContainText("上下文");

    const m = await page.evaluate(() => {
      const barEl = document.querySelector("[data-testid=detail-context-bar]") as HTMLElement;
      const host = document.querySelector(".ctx-host") as HTMLElement;
      const cwd = document.querySelector(".ctx-cwd") as HTMLElement;
      const gauge = document.querySelector(".context-meter") as HTMLElement;
      return {
        scrollWidth: document.documentElement.scrollWidth,
        innerWidth: window.innerWidth,
        barW: Math.round(barEl.getBoundingClientRect().width),
        hostDisplay: getComputedStyle(host).display,
        cwdDisplay: getComputedStyle(cwd).display,
        gaugeDisplay: getComputedStyle(gauge).display,
        barBottom: Math.round(barEl.getBoundingClientRect().bottom),
        composerBottom: Math.round((document.querySelector(".chat-input-wrapper") as HTMLElement).getBoundingClientRect().bottom),
        innerHeight: window.innerHeight,
      };
    });
    expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
    expect(m.barW).toBeLessThanOrEqual(m.innerWidth);
    expect(m.hostDisplay).not.toBe("none");
    expect(m.cwdDisplay).not.toBe("none");
    expect(m.gaugeDisplay).not.toBe("none");
    expect(m.composerBottom).toBeLessThanOrEqual(m.innerHeight);
  });
});
