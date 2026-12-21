import { test, expect, type Page } from "./fixtures/app";

async function login(page: Page, path = "/") {
  await page.goto(path);
  await page.waitForLoadState("domcontentloaded");
  await page.waitForTimeout(400);
  if (await page.getByRole("textbox", { name: "用户名" }).isVisible().catch(() => false)) {
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
  }
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
}

async function openRelayRun(page: Page) {
  await page.locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row').click();
  await expect(page.getByTestId("chat-input")).toBeVisible({ timeout: 10000 });
}

async function measure(page: Page) {
  return page.evaluate(() => {
    const r = (sel: string) => {
      const el = document.querySelector(sel) as HTMLElement | null;
      if (!el) return null;
      const b = el.getBoundingClientRect();
      return { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height), right: Math.round(b.right), bottom: Math.round(b.bottom) };
    };
    return {
      innerWidth: window.innerWidth,
      innerHeight: window.innerHeight,
      scrollWidth: document.documentElement.scrollWidth,
      scrollHeight: document.documentElement.scrollHeight,
      sidebar: r(".sessions-sidebar"),
      chat: r(".chat-pane"),
      workbench: r(".workbench-host"),
      composer: r(".chat-input-wrapper"),
      feed: r(".chat-feed"),
    };
  });
}

test.describe("工作台式详情（WEB-085）", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "固定 1440/1024/768/390 视口矩阵");
  });

  test("1440：输出暂停后 10s 无操作自动恢复，手动滚动重置计时且不提示", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page, "/?e2e_output=long");
    await openRelayRun(page);
    await page.getByTestId("wb-tab-terminal").click();

    const panel = page.locator("#wb-panel-terminal");
    const feed = panel.locator(".output-feed");
    await expect(feed).toContainText("line 240:");
    await expect.poll(async () => feed.evaluate((el) => Math.round(el.scrollHeight - el.scrollTop - el.clientHeight))).toBeLessThanOrEqual(8);

    const actions = panel.locator(".output-actions");
    await actions.getByRole("button", { name: "暂停" }).click();
    await expect(panel.getByRole("button", { name: "已暂停" })).toBeVisible();

    await page.waitForTimeout(3000);
    await feed.evaluate((el) => { el.scrollTop = 0; el.dispatchEvent(new Event("scroll")); });
    await expect(actions.getByRole("button", { name: "跳到最新" })).toBeVisible();
    await page.waitForTimeout(8000);
    await expect(panel.getByRole("button", { name: "已暂停" })).toBeVisible();

    await expect(actions.getByRole("button", { name: "暂停" })).toBeVisible({ timeout: 5000 });
    await expect(panel.getByRole("button", { name: "已暂停" })).toHaveCount(0);
    await expect.poll(async () => feed.evaluate((el) => Math.round(el.scrollHeight - el.scrollTop - el.clientHeight))).toBeLessThanOrEqual(8);
    await expect(page.locator(".toast")).toHaveCount(0);
  });

  test("1440：默认展开三栏，四 tab 可切换，可收起并持久化偏好", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await openRelayRun(page);

    const toggle = page.getByTestId("workbench-toggle");
    const pane = page.getByTestId("workbench-pane");
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await expect(pane).toBeVisible();

    const m = await measure(page);
    expect(m.scrollHeight).toBeLessThanOrEqual(m.innerHeight);
    expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
    expect(m.sidebar?.w).toBeGreaterThanOrEqual(398);
    expect(m.sidebar?.w).toBeLessThanOrEqual(402);
    expect(m.chat!.x).toBeGreaterThan(m.sidebar!.right - 2);
    expect(m.workbench!.x).toBeGreaterThan(m.chat!.x);
    expect(m.workbench!.w).toBeGreaterThanOrEqual(358);
    expect(m.workbench!.w).toBeLessThanOrEqual(362);
    expect(m.composer!.y).toBeGreaterThan(0);
    expect(m.composer!.bottom).toBeLessThanOrEqual(m.innerHeight);

    // 文件（默认）
    await expect(page.getByText("读取文件（run cwd）")).toBeVisible();
    await expect(page.getByTestId("wb-file-content")).toContainText("输入路径后读取");

    // Diff
    await page.getByTestId("wb-tab-diff").click();
    await expect(page.getByTestId("wb-tab-diff")).toHaveAttribute("aria-selected", "true");
    await expect(page.getByText("Git 变更（run cwd）")).toBeVisible();
    await expect(page.getByTestId("wb-git-status")).toContainText("暂无变更");
    await expect(page.getByTestId("wb-git-diff")).toContainText("暂无变更");

    // 终端
    await page.getByTestId("wb-tab-terminal").click();
    await expect(page.getByTestId("wb-tab-terminal")).toHaveAttribute("aria-selected", "true");
    await expect(page.locator("#wb-panel-terminal")).toContainText("复制输出");

    // 待办
    await page.getByTestId("wb-tab-todos").click();
    await expect(page.getByTestId("wb-tab-todos")).toHaveAttribute("aria-selected", "true");
    await expect(page.locator("#wb-panel-todos")).toContainText("暂无待办");
    await expect(page.getByPlaceholder("新增待办…")).toBeVisible();

    // 收起
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    await expect(page.getByTestId("workbench-pane")).toHaveCount(0);
    const collapsed = await measure(page);
    expect(collapsed.chat!.w).toBeGreaterThan(m.chat!.w + 300);

    // 偏好持久化
    await page.reload();
    await page.waitForLoadState("domcontentloaded");
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
    await openRelayRun(page);
    await expect(page.getByTestId("workbench-toggle")).toHaveAttribute("aria-expanded", "false");
    await expect(page.getByTestId("workbench-pane")).toHaveCount(0);
  });

  test("1024：工作台默认收起，以抽屉打开，Esc 关闭并归还焦点", async ({ page }) => {
    await page.setViewportSize({ width: 1024, height: 768 });
    await login(page);
    await openRelayRun(page);
    const toggle = page.getByTestId("workbench-toggle");
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    await expect(page.getByTestId("workbench-pane")).toHaveCount(0);

    await toggle.click();
    const pane = page.getByTestId("workbench-pane");
    await expect(pane).toBeVisible();
    await expect(page.getByTestId("workbench-backdrop")).toBeVisible();
    await expect(page.getByTestId("workbench-close")).toBeFocused();

    const m = await measure(page);
    expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
    expect(m.workbench!.right).toBeLessThanOrEqual(m.innerWidth);
    expect(m.workbench!.x).toBeGreaterThanOrEqual(1024 - 370);
    expect(m.composer!.bottom).toBeLessThanOrEqual(m.innerHeight);

    await page.keyboard.press("Escape");
    await expect(page.getByTestId("workbench-pane")).toHaveCount(0);
    await expect(toggle).toBeFocused();
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
  });

  test("768 与 390：抽屉适配视口，无横向溢出，关闭后 composer 首屏可见", async ({ page }) => {
    for (const [w, h] of [[768, 1024], [390, 844]] as const) {
      await page.setViewportSize({ width: w, height: h });
      await login(page);
      await openRelayRun(page);
      const toggle = page.getByTestId("workbench-toggle");
      await expect(toggle).toHaveAttribute("aria-expanded", "false");
      await toggle.click();
      await expect(page.getByTestId("workbench-pane")).toBeVisible();
      await expect(page.getByTestId("workbench-backdrop")).toBeVisible();

      const m = await measure(page);
      expect(m.scrollWidth).toBeLessThanOrEqual(m.innerWidth);
      expect(m.workbench!.x).toBeGreaterThanOrEqual(0);
      expect(m.workbench!.right).toBeLessThanOrEqual(m.innerWidth);
      expect(m.workbench!.w).toBeLessThanOrEqual(Math.min(360, Math.round(w * 0.88)));
      expect(m.composer!.bottom).toBeLessThanOrEqual(m.innerHeight);

      await page.getByTestId("workbench-close").click();
      await expect(page.getByTestId("workbench-pane")).toHaveCount(0);
      await expect(toggle).toBeFocused();
      const after = await measure(page);
      expect(after.scrollWidth).toBeLessThanOrEqual(after.innerWidth);
      expect(after.composer!.bottom).toBeLessThanOrEqual(after.innerHeight);
      expect(after.chat!.w).toBeGreaterThanOrEqual(w === 390 ? 340 : 420);
    }
  });

  test("tablist 键盘左右切换与待办新增", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);
    await openRelayRun(page);
    const files = page.getByTestId("wb-tab-files");
    await files.focus();
    await page.keyboard.press("ArrowRight");
    await expect(page.getByTestId("wb-tab-diff")).toHaveAttribute("aria-selected", "true");
    await expect(page.getByTestId("wb-tab-diff")).toBeFocused();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowRight");
    await expect(page.getByTestId("wb-tab-todos")).toHaveAttribute("aria-selected", "true");
    await page.getByPlaceholder("新增待办…").fill("检查 workbench 截图");
    await page.getByRole("button", { name: "添加" }).first().click();
    await expect(page.locator("#wb-panel-todos")).toContainText("检查 workbench 截图");
    await expect(page.getByTestId("wb-tab-todos").locator(".wb-count")).toHaveText("1");
  });

  test("390：H5 字号阶梯统一，scroll-btn 不遮挡 composer，控件触控高度达标", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await login(page);

    // 概览：统计卡 2×2、字号 12/24；会话行 14/12；tab 14。
    const overview = await page.evaluate(() => {
      const stats = document.querySelector(".stat-cards") as HTMLElement;
      const label = document.querySelector(".stat-card-label") as HTMLElement;
      const value = document.querySelector(".stat-card-value") as HTMLElement;
      const tab = document.querySelector(".sl-tab") as HTMLElement;
      const title = document.querySelector("button.sl-row .sl-title") as HTMLElement;
      const meta = document.querySelector("button.sl-row .sl-meta") as HTMLElement;
      return {
        cols: getComputedStyle(stats).gridTemplateColumns.split(" ").filter(Boolean).length,
        labelFs: getComputedStyle(label).fontSize,
        valueFs: getComputedStyle(value).fontSize,
        tabFs: getComputedStyle(tab).fontSize,
        titleFs: getComputedStyle(title).fontSize,
        metaFs: getComputedStyle(meta).fontSize,
        scrollWidth: document.documentElement.scrollWidth,
        innerWidth: window.innerWidth,
      };
    });
    expect(overview.cols).toBe(2);
    expect(overview.labelFs).toBe("12px");
    expect(overview.valueFs).toBe("24px");
    expect(overview.tabFs).toBe("14px");
    expect(overview.titleFs).toBe("14px");
    expect(overview.metaFs).toBe("12px");
    expect(overview.scrollWidth).toBeLessThanOrEqual(overview.innerWidth);

    await openRelayRun(page);
    await expect(page.locator(".event-badge").first()).toBeVisible({ timeout: 10000 });

    // 详情：标题 16 / 头部按钮 13+34px / 上下文 12 / 事件元信息 12 / composer 16。
    const detail = await page.evaluate(() => {
      const fs = (sel: string) => getComputedStyle(document.querySelector(sel) as HTMLElement).fontSize;
      const btn = document.querySelector(".detail-actions button") as HTMLElement;
      const title = document.querySelector(".detail-title-main") as HTMLElement;
      const feed = document.querySelector(".chat-feed") as HTMLElement;
      feed.scrollTop = 0;
      feed.dispatchEvent(new Event("scroll"));
      return {
        titleFs: fs(".detail-title-main"),
        titleOverflow: title.scrollWidth > title.clientWidth + 1,
        btnFs: getComputedStyle(btn).fontSize,
        btnMinH: Math.round(btn.getBoundingClientRect().height),
        ctxFs: fs(".context-bar"),
        badgeFs: fs(".event-badge"),
        timeFs: fs(".chat-time"),
        inputFs: fs(".chat-textarea"),
        scrollWidth: document.documentElement.scrollWidth,
        innerWidth: window.innerWidth,
      };
    });
    expect(detail.titleFs).toBe("16px");
    expect(detail.btnFs).toBe("13px");
    expect(detail.btnMinH).toBeGreaterThanOrEqual(34);
    expect(detail.ctxFs).toBe("12px");
    expect(detail.badgeFs).toBe("12px");
    expect(detail.timeFs).toBe("12px");
    expect(detail.inputFs).toBe("16px");
    expect(detail.scrollWidth).toBeLessThanOrEqual(detail.innerWidth);

    // scroll-btn 悬浮在 composer 上方，不遮挡输入区。
    const scrollBtn = page.locator(".scroll-btn");
    await expect(scrollBtn).toBeVisible();
    const gap = await page.evaluate(() => {
      const b = document.querySelector(".scroll-btn")!.getBoundingClientRect();
      const c = document.querySelector(".chat-input-wrapper")!.getBoundingClientRect();
      return { btnBottom: Math.round(b.bottom), composerTop: Math.round(c.top) };
    });
    expect(gap.btnBottom).toBeLessThanOrEqual(gap.composerTop - 8);

    // 工作台抽屉：标题 15 / tab 14 / 按钮 13+40px / 输入 16；终端工具条 36px + 13px。
    await page.getByTestId("workbench-toggle").click();
    await expect(page.getByTestId("workbench-pane")).toBeVisible();
    const drawer = await page.evaluate(() => {
      const fs = (sel: string) => getComputedStyle(document.querySelector(sel) as HTMLElement).fontSize;
      const btn = document.querySelector(".wb-btn") as HTMLElement;
      return {
        titleFs: fs(".wb-title"),
        tabFs: fs(".wb-tab"),
        labelFs: fs(".wb-label"),
        btnFs: getComputedStyle(btn).fontSize,
        btnH: Math.round(btn.getBoundingClientRect().height),
        inputFs: fs(".wb-input"),
      };
    });
    expect(drawer.titleFs).toBe("15px");
    expect(drawer.tabFs).toBe("14px");
    expect(drawer.labelFs).toBe("12px");
    expect(drawer.btnFs).toBe("13px");
    expect(drawer.btnH).toBeGreaterThanOrEqual(40);
    expect(drawer.inputFs).toBe("16px");

    await page.getByTestId("wb-tab-terminal").click();
    const term = await page.evaluate(() => {
      const input = document.querySelector("#wb-panel-terminal .output-searchbar input") as HTMLElement;
      const btn = document.querySelector("#wb-panel-terminal .output-toolbar button") as HTMLElement;
      return {
        inputFs: getComputedStyle(input).fontSize,
        inputH: Math.round(input.getBoundingClientRect().height),
        btnFs: getComputedStyle(btn).fontSize,
        btnH: Math.round(btn.getBoundingClientRect().height),
        scrollWidth: document.documentElement.scrollWidth,
        innerWidth: window.innerWidth,
      };
    });
    expect(term.inputFs).toBe("16px");
    expect(term.inputH).toBeGreaterThanOrEqual(36);
    expect(term.btnFs).toBe("13px");
    expect(term.btnH).toBeGreaterThanOrEqual(36);
    expect(term.scrollWidth).toBeLessThanOrEqual(term.innerWidth);
  });
});
