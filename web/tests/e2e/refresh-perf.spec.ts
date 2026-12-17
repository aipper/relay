import { test, expect } from "./fixtures/app";

test.use({ trace: "off", video: "off", screenshot: "off" });

test.describe("5.4 渲染性能门禁（WEB-081）", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "固定 390×844 视口 + 4× CPU 由 desktop 项目驱动");
  });

  test("1500 事件 / 4× CPU / 390×844：首开渲染 <200ms、DOM <4000、滚动 max frame <34ms", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/?e2e_perf=1");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(400);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });

    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 });

    await page.evaluate(() => {
      const w = window as unknown as Record<string, any>;
      w.__e2ePerf = null;
      w.__e2eFirstRowsFrameAt = 0;
      const tick = () => {
        if (!w.__e2eFirstRowsFrameAt && document.querySelectorAll(".chat-feed .chat-row").length > 0) {
          w.__e2eFirstRowsFrameAt = performance.now();
          return;
        }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });

    await page.locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row').first().click();
    await expect(page.locator(".chat-feed .chat-row")).toHaveCount(150, { timeout: 20000 });

    const metrics = await page.evaluate(() => {
      const w = window as unknown as Record<string, any>;
      const perf = w.__e2ePerf ?? {};
      const feed = document.querySelector(".chat-feed") as HTMLElement | null;
      return {
        fetchStart: perf.fetchStart ?? 0,
        parseStart: perf.parseStart ?? 0,
        parseEnd: perf.parseEnd ?? 0,
        parseMs: perf.parseMs ?? 0,
        rowsFetched: perf.rows ?? 0,
        firstRowsFrameAt: w.__e2eFirstRowsFrameAt ?? 0,
        rowCount: document.querySelectorAll(".chat-feed .chat-row").length,
        domNodes: document.querySelectorAll("*").length,
        feedScrollHeight: feed?.scrollHeight ?? 0,
        feedClientHeight: feed?.clientHeight ?? 0,
      };
    });

    const networkFetchMs = metrics.parseStart - metrics.fetchStart;
    const renderMs = metrics.firstRowsFrameAt - metrics.parseEnd;
    const totalMs = metrics.firstRowsFrameAt - metrics.fetchStart;
    console.log(
      "PERF_METRICS",
      JSON.stringify({ ...metrics, networkFetchMs, renderMs, totalMs }),
    );

    expect(metrics.rowsFetched).toBe(1500);
    expect(metrics.rowCount).toBe(150);
    expect(metrics.parseEnd).toBeGreaterThan(0);
    expect(renderMs).toBeLessThan(200);
    expect(metrics.domNodes).toBeLessThan(4000);
    expect(metrics.feedScrollHeight).toBeGreaterThan(metrics.feedClientHeight);

    // 让异步自动滚动落稳后再测稳定态滚动帧耗时。
    await page.evaluate(() => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));

    const maxFrameMs = await page.evaluate(async () => {
      const feed = document.querySelector(".chat-feed") as HTMLElement;
      return await new Promise<number>((resolve) => {
        const deltas: number[] = [];
        let prev = performance.now();
        let frame = 0;
        const max = Math.max(1, feed.scrollHeight - feed.clientHeight);
        const step = (now: number) => {
          if (frame > 2) deltas.push(now - prev);
          prev = now;
          if (frame < 300) {
            const phase = frame <= 150 ? frame / 150 : 1 - (frame - 150) / 150;
            feed.scrollTop = Math.round(max * Math.max(0, Math.min(1, phase)));
            frame++;
            requestAnimationFrame(step);
          } else {
            resolve(deltas.length ? Math.max(...deltas) : 0);
          }
        };
        requestAnimationFrame(step);
      });
    });
    console.log("PERF_SCROLL_MAX_FRAME_MS", maxFrameMs);
    expect(maxFrameMs).toBeLessThan(34);
  });
});
