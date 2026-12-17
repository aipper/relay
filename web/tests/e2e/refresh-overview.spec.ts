import { test, expect } from "./fixtures/app";

test.describe("卡 1/2 概览密度与右栏（4.2）", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "概览密度门禁固定在 1440×960 桌面视口");
  });

  async function login(page: import("@playwright/test").Page, path = "/") {
    await page.goto(path);
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(400);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  }

  test("概览右栏：统计四卡 + 待你处理；筛选后无待处理则不渲染清单", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);

    await expect(page.locator(".overview-pane")).toBeVisible();
    await expect(page.locator(".stat-card")).toHaveCount(4);
    await expect(page.locator(".stat-card-label")).toHaveText(["总会话", "活跃", "在线主机", "待处理"]);
    await expect(page.locator(".stat-card").nth(0).locator(".stat-card-value")).toHaveText("3");
    await expect(page.locator(".stat-card").nth(1).locator(".stat-card-value")).toHaveText("1");
    await expect(page.locator(".stat-card").nth(2).locator(".stat-card-value")).toHaveText("1/2");
    await expect(page.locator(".stat-card").nth(3).locator(".stat-card-value")).toHaveText("1");

    const pending = page.locator(".pending-panel");
    await expect(pending).toBeVisible();
    await expect(pending.locator(".pending-item")).toHaveCount(1);
    await expect(pending.locator(".pending-item")).toContainText("待审批");
    await expect(pending.locator(".pending-item .run-state")).toHaveAttribute("data-state", "awaiting_approval");
    await expect(pending.locator(".pending-item .run-state")).toContainText("待审批");

    // 选中无待处理项目的筛选后，「待你处理」整块不渲染。
    await page.locator('.sl-project-group[data-project-id="proj-web"] .sl-project-select').click();
    await expect(page.locator(".sl-filter-note")).toContainText("仅显示项目：web");
    await expect(page.locator(".pending-panel")).toHaveCount(0);
  });

  test("会话行三列：标题 / 状态胶囊 / meta(host·tool·时间)，cwd 不进列表", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page);

    const row = page.locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row');
    await expect(row).toHaveCount(1);
    await expect(row.locator(".sl-title")).toHaveText("relay");
    await expect(row.locator(".run-state")).toHaveAttribute("data-state", "running");
    await expect(row.locator(".run-state")).toContainText("运行中");

    const meta = row.locator(".sl-meta");
    await expect(meta).toContainText("Development");
    await expect(meta).toContainText("opencode");
    await expect(meta).toHaveText(/Development · opencode · (刚刚|\d+秒前|\d+分钟前|\d+小时前|\d+天前)/);
    await expect(row).not.toContainText("/home/ab/projects/relay");

    const h = await row.evaluate((el) => Math.round(el.getBoundingClientRect().height));
    expect(h).toBe(56);

    // 三列结构在每个会话行中都存在；状态涵盖运行中/待审批/已结束。
    await expect(page.locator("button.sl-row .sl-title")).toHaveCount(3);
    await expect(page.locator("button.sl-row .run-state")).toHaveCount(3);
    await expect(page.locator("button.sl-row .sl-meta")).toHaveCount(3);
    await expect(page.locator('.sl-row .run-state[data-state="awaiting_approval"]')).toHaveCount(1);
    await expect(page.locator('.sl-row .run-state[data-state="ended"]')).toHaveCount(1);

    // 状态胶囊有文字 + CSS 形状线索（伪元素非空且非零尺寸/边框）。
    const shapes = await page.evaluate(() => {
      return Array.from(document.querySelectorAll("button.sl-row .run-state")).map((el) => {
        const cs = getComputedStyle(el, "::before");
        return {
          state: el.getAttribute("data-state"),
          content: cs.content,
          width: cs.width,
          height: cs.height,
          borderBottom: cs.borderBottomWidth,
          borderLeft: cs.borderLeftWidth,
        };
      });
    });
    expect(shapes.map((s) => s.state).sort()).toEqual(["awaiting_approval", "ended", "running"]);
    for (const s of shapes) {
      expect(s.content).not.toBe("none");
      const hasGeometry = [s.width, s.height, s.borderBottom, s.borderLeft].some((v) => v && v !== "0px" && v !== "auto");
      expect(hasGeometry).toBe(true);
    }
  });

  test("1440 首屏可见 run ≥ 12，侧栏在内部滚动且整页无第二滚动", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await login(page, "/?e2e_many=1");
    await expect(page.locator("button.sl-row")).toHaveCount(17);

    const info = await page.evaluate(() => {
      const groups = document.querySelector(".sl-groups") as HTMLElement;
      const g = groups.getBoundingClientRect();
      const rows = Array.from(document.querySelectorAll("button.sl-row")).map((el) => {
        const r = el.getBoundingClientRect();
        return { top: r.top, bottom: r.bottom, h: Math.round(r.height) };
      });
      return {
        groupsTop: g.top,
        groupsBottom: g.bottom,
        groupsScrollHeight: groups.scrollHeight,
        groupsClientHeight: groups.clientHeight,
        visibleRows: rows.filter((r) => r.top >= g.top - 1 && r.bottom <= g.bottom + 1).length,
        heights: Array.from(new Set(rows.map((r) => r.h))),
        docHeight: document.documentElement.scrollHeight,
        docWidth: document.documentElement.scrollWidth,
        innerHeight: window.innerHeight,
        innerWidth: window.innerWidth,
      };
    });

    expect(info.heights).toEqual([56]);
    expect(info.visibleRows).toBeGreaterThanOrEqual(12);
    expect(info.groupsScrollHeight).toBeGreaterThan(info.groupsClientHeight);
    expect(info.docHeight).toBeLessThanOrEqual(info.innerHeight);
    expect(info.docWidth).toBeLessThanOrEqual(info.innerWidth);
  });
});
