import { test, expect } from "./fixtures/app";

test.describe("卡 3/6 布局骨架（4.1）", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "布局矩阵在本文件内固定 1440/1024/768/390 视口");
  });

  async function login(page: import("@playwright/test").Page) {
    await page.goto("/");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(500);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByRole("button", { name: "会话" }).first()).toBeVisible({ timeout: 15000 });
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  }

  async function openRun(page: import("@playwright/test").Page) {
    await page.locator("button.sl-row").first().click();
    await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
  }

  async function measure(page: import("@playwright/test").Page) {
    return page.evaluate(() => {
      const rect = (selector: string) => {
        const el = document.querySelector(selector) as HTMLElement | null;
        if (!el) return null;
        const r = el.getBoundingClientRect();
        return {
          x: Math.round(r.x),
          y: Math.round(r.y),
          w: Math.round(r.width),
          h: Math.round(r.height),
          right: Math.round(r.right),
          bottom: Math.round(r.bottom),
        };
      };
      const display = (selector: string) => {
        const el = document.querySelector(selector) as HTMLElement | null;
        return el ? getComputedStyle(el).display : null;
      };
      const overflowY = (selector: string) => {
        const el = document.querySelector(selector) as HTMLElement | null;
        return el ? getComputedStyle(el).overflowY : null;
      };
      return {
        innerWidth: window.innerWidth,
        innerHeight: window.innerHeight,
        scrollWidth: document.documentElement.scrollWidth,
        scrollHeight: document.documentElement.scrollHeight,
        layout: rect(".sessions-layout"),
        sidebar: rect(".sessions-sidebar"),
        main: rect(".sessions-main"),
        composer: rect(".chat-input-wrapper"),
        bottomNavDisplay: display(".bottom-nav"),
        topbarNavDisplay: display(".topbar-nav"),
        groupsOverflowY: overflowY(".sl-groups"),
      };
    });
  }

  test("1440：定高双列 400px / 1fr，无 bottom nav，无整页滚动，composer 首屏可见", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await expect(page.locator(".bottom-nav")).toBeHidden();
    await expect(page.locator(".topbar-nav")).toBeVisible();
    await expect(page.locator(".overview-pane")).toBeVisible();
    await openRun(page);
    await expect(page.locator(".chat-feed")).toBeVisible();

    const m = await measure(page);
    expect(m.scrollHeight).toBeLessThanOrEqual(m.innerHeight);
    expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
    expect(m.bottomNavDisplay).toBe("none");
    expect(m.topbarNavDisplay).not.toBe("none");
    expect(m.sidebar?.w).toBeGreaterThanOrEqual(318);
    expect(m.sidebar?.w).toBeLessThanOrEqual(322);
    expect(m.sidebar?.x).toBeLessThan(m.main!.x);
    expect(m.sidebar?.h).toBe(m.main?.h);
    expect(m.composer?.y).toBeGreaterThan(0);
    expect(m.composer?.bottom).toBeLessThanOrEqual(m.innerHeight);
    expect(m.groupsOverflowY).toBe("auto");
  });

  test("1024：双列 clamp(300px,30vw,360px) / 1fr，导航在 topbar", async ({ page }) => {
    await page.setViewportSize({ width: 1024, height: 768 });
    await login(page);
    await expect(page.locator(".bottom-nav")).toBeHidden();
    await expect(page.locator(".topbar-nav")).toBeVisible();
    await openRun(page);

    const m = await measure(page);
    expect(m.scrollHeight).toBeLessThanOrEqual(m.innerHeight);
    expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
    expect(m.sidebar?.w).toBeGreaterThanOrEqual(286);
    expect(m.sidebar?.w).toBeLessThanOrEqual(290);
    expect(m.composer?.bottom).toBeLessThanOrEqual(m.innerHeight);
    expect(m.bottomNavDisplay).toBe("none");
    expect(m.topbarNavDisplay).not.toBe("none");
  });

  test("768：压缩双列 280px，bottom nav 保留，composer 首屏可见", async ({ page }) => {
    await page.setViewportSize({ width: 768, height: 1024 });
    await login(page);
    await expect(page.locator(".bottom-nav")).toBeVisible();
    await expect(page.locator(".topbar-nav")).toBeHidden();
    await openRun(page);

    const m = await measure(page);
    expect(m.scrollHeight).toBeLessThanOrEqual(m.innerHeight);
    expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
    expect(m.sidebar?.w).toBeGreaterThanOrEqual(278);
    expect(m.sidebar?.w).toBeLessThanOrEqual(282);
    expect(m.composer?.bottom).toBeLessThanOrEqual(m.innerHeight);
    expect(m.bottomNavDisplay).not.toBe("none");
    expect(m.topbarNavDisplay).toBe("none");
  });

  test("390：单列，概览/详情切换，详情无横向溢出且 composer 首屏可见", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await login(page);
    await expect(page.locator(".bottom-nav")).toBeVisible();
    await expect(page.locator(".topbar-nav")).toBeHidden();
    await expect(page.getByRole("button", { name: "主机诊断" })).toBeVisible();
    await expect(page.locator(".sessions-sidebar")).toBeVisible();
    await expect(page.locator(".sessions-main")).toBeHidden();

    await openRun(page);
    await expect(page.locator(".sessions-sidebar")).toBeHidden();
    await expect(page.locator(".sessions-main")).toBeVisible();

    const m = await measure(page);
    expect(m.scrollHeight).toBeLessThanOrEqual(m.innerHeight);
    expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
    expect(m.main?.w).toBeGreaterThanOrEqual(360);
    expect(m.composer?.y).toBeGreaterThan(0);
    expect(m.composer?.bottom).toBeLessThanOrEqual(m.innerHeight);
    expect(m.bottomNavDisplay).not.toBe("none");
    expect(m.topbarNavDisplay).toBe("none");
  });
});
