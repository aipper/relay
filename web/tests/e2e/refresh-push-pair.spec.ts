import { test, expect } from "./fixtures/app";

test.describe("P4 配对 / Web Push / 深链审批", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "配对/Push/深链 e2e 在 1440×960 桌面视口验证");
  });

  async function login(page: import("@playwright/test").Page, path = "/") {
    await page.goto(path);
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(300);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  }

  test("设置页配对卡片：生成二维码、链接与有效期", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await page.getByRole("button", { name: "设置" }).click();
    await expect(page.locator(".page-title")).toHaveText("设置");

    const card = page.getByTestId("pairing-card");
    await expect(card).toBeVisible();
    await card.getByRole("button", { name: "生成配对码" }).click();
    await expect(page.getByTestId("pair-qr")).toBeVisible();
    await expect(page.getByTestId("pair-qr").locator("svg")).toHaveCount(1);
    await expect(page.getByTestId("pair-qr")).toHaveAttribute("aria-label", "配对二维码");
    await expect(card.locator(".pair-url")).toContainText("/#/pair?code=mock-pair-code");
    await expect(card.getByRole("button", { name: "复制链接" })).toBeVisible();
    await expect(card.locator(".pair-meta")).toContainText("有效期剩余");
    await expect(card.getByRole("button", { name: "重新生成" })).toBeVisible();
  });

  test("配对深链完成关联并进入会话", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.goto("/#/pair?code=mock-pair-code");
    await page.waitForLoadState("domcontentloaded");
    await expect(page.getByTestId("pair-route")).toBeVisible({ timeout: 10000 });
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
    await expect(page.getByRole("navigation").first()).toBeVisible();
    const hasToken = await page.evaluate(() => {
      const raw = localStorage.getItem("relay.auth.v1");
      if (!raw) return false;
      try { return "token" in (JSON.parse(raw) as Record<string, unknown>); } catch { return false; }
    });
    expect(hasToken).toBe(false);
    await expect.poll(() => page.evaluate(() => document.cookie.includes("relay_session="))).toBe(true);
  });

  test("无效配对码显示错误并可返回登录", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.goto("/#/pair?code=expired-code");
    await page.waitForLoadState("domcontentloaded");
    await expect(page.getByTestId("pair-route")).toBeVisible({ timeout: 10000 });
    await expect(page.getByRole("alert")).toContainText("配对码无效或已过期");
    await page.getByRole("button", { name: "返回登录" }).click();
    await expect(page.getByRole("textbox", { name: "用户名" })).toBeVisible({ timeout: 10000 });
  });

  test("Push 订阅在用户手势内同步调用 pushManager.subscribe 并绑定会话", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page, "/?e2e_push=1");
    await page.getByRole("button", { name: "设置" }).click();
    const card = page.getByTestId("push-card");
    await expect(card).toBeVisible();
    await expect(page.getByTestId("push-subscribe")).toBeVisible({ timeout: 10000 });
    await page.getByTestId("push-subscribe").click();
    await expect(card.getByTestId("push-status")).toHaveText("已开启推送通知", { timeout: 10000 });
    const calls = await page.evaluate(() => (window as any).__e2ePushCalls || []);
    expect(calls.length).toBeGreaterThanOrEqual(1);
    const first = calls[0];
    expect(first.userVisibleOnly).toBe(true);
    expect(first.keyType).toBe("bytes");
    expect(first.keyLen).toBe(65);
    expect(first.syncActive).toBe(true);
    const subscribes = await page.evaluate(() => (window as any).__e2ePushSubscribes || []);
    expect(subscribes.at(-1)?.endpoint).toBe("https://push.test/e2e-sub");
    expect(subscribes.at(-1)?.keys?.p256dh.length).toBe(87);

    await card.getByRole("button", { name: "关闭推送" }).click();
    await expect(page.getByTestId("push-subscribe")).toBeVisible({ timeout: 10000 });
    const unsubscribes = await page.evaluate(() => (window as any).__e2ePushUnsubscribes || []);
    expect(unsubscribes.at(-1)?.endpoint).toBe("https://push.test/e2e-sub");
  });

  test("iOS Safari 标签页显示安装提示而非订阅按钮", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.addInitScript(() => {
      try {
        Object.defineProperty(navigator, "userAgent", {
          get: () => "Mozilla/5.0 (iPhone; CPU iPhone OS 18_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.4 Mobile/15E148 Safari/604.1",
        });
        Object.defineProperty(navigator, "platform", { get: () => "iPhone" });
        Object.defineProperty(navigator, "maxTouchPoints", { get: () => 5 });
      } catch { /* ignore */ }
      const orig = window.matchMedia.bind(window);
      window.matchMedia = ((q: string) => {
        if (q === "(display-mode: standalone)") {
          return { matches: false, media: q, onchange: null, addListener() {}, removeListener() {}, addEventListener() {}, removeEventListener() {}, dispatchEvent() { return false; } } as MediaQueryList;
        }
        return orig(q);
      }) as typeof window.matchMedia;
    });
    await login(page, "/?e2e_push=1");
    await page.getByRole("button", { name: "设置" }).click();
    await expect(page.getByTestId("push-card")).toBeVisible();
    await expect(page.getByTestId("push-card").getByText("请先添加到主屏幕后开启通知")).toBeVisible({ timeout: 10000 });
    await expect(page.getByTestId("push-subscribe")).toHaveCount(0);
  });

  test("深链 /#/r/<run_id>?focus=approval&req=<id> 打开预填审批", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.goto("/#/r/run-003?focus=approval&req=req-001");
    await page.waitForLoadState("domcontentloaded");
    await expect(page.getByRole("textbox", { name: "用户名" })).toBeVisible({ timeout: 10000 });
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
    const dialog = page.getByRole("dialog");
    await expect(dialog).toBeVisible({ timeout: 10000 });
    await expect(dialog.getByText("待审批")).toBeVisible();
    await expect(dialog.locator(".approval-details")).toBeVisible({ timeout: 10000 });
    await expect(dialog.locator(".approval-details")).toHaveAttribute("open", "");
    await expect(dialog.locator(".approval-details")).toContainText("/etc/passwd");
  });

  test("启动时已存在订阅则静默重新绑定（iOS 补订阅）", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page, "/?e2e_push=1&e2e_push_existing=1");
    await page.waitForFunction(() =>
      ((window as any).__e2ePushSubscribes || []).some(
        (b: any) => b?.endpoint === "https://push.test/e2e-sub",
      ),
    );
    await page.getByRole("button", { name: "设置" }).click();
    await expect(page.getByTestId("push-status")).toHaveText("已开启推送通知");
    await expect(page.getByTestId("push-subscribe")).toHaveCount(0);
  });

  test("退出登录撤销会话并回到登录页", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await page.getByRole("button", { name: "设置" }).click();
    await page.getByRole("button", { name: "退出登录" }).click();
    await expect(page.getByRole("textbox", { name: "用户名" })).toBeVisible({ timeout: 10000 });
    await expect.poll(() => page.evaluate(() => document.cookie.includes("relay_session="))).toBe(false);
  });
});
