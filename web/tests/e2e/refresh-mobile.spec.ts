import { test, expect } from "./fixtures/app";

test.describe("卡 8/9 移动端与 tab 条（4.4）", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "移动端门禁固定在 390×844 显式视口");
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

  test("390 详情：上下文条常驻 + 无单 tab 条 + 刷新收进上下文条 + 返回栈", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await login(page);

    await page.locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row').click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });

    const bar = page.getByTestId("detail-context-bar");
    await expect(bar).toBeVisible();
    await expect(bar).toContainText("host-dev");
    await expect(bar).toContainText("/home/ab/projects/relay");
    await expect(bar).toContainText("上下文");
    await expect(bar.locator(".context-meter")).toBeVisible();

    // 单 tab 条已删除：不存在「事件」tab；刷新按钮位于上下文条内。
    await expect(page.getByRole("tab", { name: "事件" })).toHaveCount(0);
    const refresh = bar.getByRole("button", { name: "刷新" });
    await expect(refresh).toBeVisible();
    await expect(refresh).toBeEnabled();

    const back = page.getByRole("button", { name: "返回" });
    await expect(back).toBeVisible();
    await back.click();
    await expect(page.locator(".sessions-sidebar")).toBeVisible();
    await expect(page.locator(".sessions-main")).toBeHidden();
    await expect(page.locator(".mobile-overview-chrome")).toBeVisible();
  });

  test("390 底部弹层：安全区/视口内、role=dialog aria-modal、初始焦点 Cancel、Esc 关闭归还焦点", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await login(page);

    const trigger = page.locator(".sl-project-more").first();
    await trigger.click();
    const sheet = page.locator(".sl-project-menu.sheet");
    await expect(sheet).toBeVisible();
    await expect(sheet).toHaveAttribute("role", "dialog");
    await expect(sheet).toHaveAttribute("aria-modal", "true");

    const g = await page.evaluate(() => {
      const el = document.querySelector(".sl-project-menu.sheet") as HTMLElement;
      const r = el.getBoundingClientRect();
      const active = document.activeElement as HTMLElement | null;
      return {
        left: Math.round(r.left),
        right: Math.round(r.right),
        bottom: Math.round(r.bottom),
        top: Math.round(r.top),
        height: Math.round(r.height),
        innerHeight: window.innerHeight,
        innerWidth: window.innerWidth,
        activeText: active?.textContent?.trim() ?? "",
        overflowY: getComputedStyle(el).overflowY,
      };
    });
    expect(g.left).toBe(0);
    expect(g.right).toBe(g.innerWidth);
    expect(g.bottom).toBe(g.innerHeight);
    expect(g.top).toBeGreaterThanOrEqual(0);
    expect(g.overflowY).toBe("auto");
    expect(g.activeText).toBe("Cancel");

    await page.keyboard.press("Escape");
    await expect(sheet).toHaveCount(0);
    await expect(trigger).toBeFocused();
  });
});
