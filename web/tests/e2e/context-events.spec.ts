import { test, expect, type Page } from "./fixtures/app";

async function openWithScenario(page: Page, scenario: string) {
  await page.goto(`/?e2e_context=${encodeURIComponent(scenario)}`);
  await page.waitForLoadState("domcontentloaded");
  await page.waitForTimeout(400);
  const loginBtn = page.getByRole("button", { name: "登录" });
  if (await loginBtn.isVisible().catch(() => false)) {
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await loginBtn.click();
  }
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  await page.locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row').first().click();
  await expect(page.getByTestId("detail-context-bar")).toBeVisible({ timeout: 10000 });
  await expect(page.getByTestId("context-meter")).toBeVisible({ timeout: 10000 });
}

async function emit(page: Page, type: string, runId: string, seq: number, data: unknown, ts?: string) {
  await page.evaluate(({ type, runId, seq, data, ts }) => {
    const w = window as unknown as Record<string, any>;
    w.__e2eEmitAppMessage?.({
      type,
      ts: ts ?? new Date().toISOString(),
      run_id: runId,
      seq,
      data,
    });
  }, { type, runId, seq, data, ts });
}

test.describe("Context events UI", () => {
  test("report 四态精确汇总、分类明细、阈值与 progressbar", async ({ page }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "四态/交互逻辑在 desktop 验证；三视口由专门用例覆盖");
    await page.setViewportSize({ width: 1440, height: 960 });
    await openWithScenario(page, "report");
    const meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "report");
    await expect(meter).toHaveAttribute("data-kind", "ok");
    await expect(meter.getByTestId("context-used")).toHaveText("12.3k");
    await expect(meter.getByTestId("context-window")).toHaveText("128k");
    await expect(meter.getByTestId("context-percent")).toHaveText("9.6%");
    const bar = meter.getByRole("progressbar");
    await expect(bar).toHaveAttribute("aria-valuemin", "0");
    await expect(bar).toHaveAttribute("aria-valuemax", "100");
    await expect(bar).toHaveAttribute("aria-valuetext", "9.6%");
    expect(Number(await bar.getAttribute("aria-valuenow"))).toBeCloseTo(9.609, 2);
    await meter.locator("summary").click();
    await expect(meter.getByTestId("context-auto-compact")).toContainText("100k");
    await expect(meter.getByTestId("context-categories")).toContainText("system");
    await expect(meter.getByTestId("context-categories")).toContainText("messages");
    await expect(meter.getByTestId("context-categories")).toContainText("延迟");
    await expect(meter.getByTestId("context-categories-omitted")).toHaveText("另有 2 类未列出");
  });

  test("estimate 徽标/无 window 不伪造比例；percentage>100 文本不截断", async ({ page }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "四态/交互逻辑在 desktop 验证；三视口由专门用例覆盖");
    await page.setViewportSize({ width: 1440, height: 960 });
    await openWithScenario(page, "estimate");
    let meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "estimate");
    await expect(meter.getByTestId("context-estimate-badge")).toHaveText("估算");
    await expect(meter.getByTestId("context-used")).toHaveText("12.3k");
    await expect(meter.getByTestId("context-window")).toHaveText("128k");
    await expect(meter.getByTestId("context-percent")).toHaveText("9.6%");

    await openWithScenario(page, "estimate_nowindow");
    meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "estimate");
    await expect(meter.getByTestId("context-used")).toHaveText("12.3k");
    await expect(meter.getByTestId("context-window")).toHaveCount(0);
    await expect(meter.getByTestId("context-percent")).toHaveCount(0);
    await expect(meter.getByRole("progressbar")).toHaveCount(0);
    await expect(meter.getByTestId("context-meter-track")).toHaveAttribute("aria-hidden", "true");

    await openWithScenario(page, "percentage");
    meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "percentage");
    await expect(meter.getByTestId("context-used")).toHaveCount(0);
    await expect(meter.getByTestId("context-window")).toHaveCount(0);
    await expect(meter.getByTestId("context-percent")).toHaveText("128.5%");
    const bar = meter.getByRole("progressbar");
    await expect(bar).toHaveAttribute("aria-valuenow", "128.5");
    await expect(bar).toHaveAttribute("aria-valuemax", "128.5");
    await expect(bar).toHaveAttribute("aria-valuetext", "128.5%");
    const fillWidth = await meter.locator(".context-fill").evaluate((el) => (el as HTMLElement).style.width);
    expect(fillWidth).toBe("100%");
  });

  test("unknown 显示待上报/未知原因且清除旧数值，不用 alert", async ({ page }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "四态/交互逻辑在 desktop 验证；三视口由专门用例覆盖");
    await page.setViewportSize({ width: 1440, height: 960 });
    await openWithScenario(page, "unknown_unsupported");
    let meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "unknown");
    await expect(meter.getByTestId("context-unknown")).toContainText("未知");
    await expect(meter.getByTestId("context-reason")).toHaveText("当前提供商不支持上下文上报");
    await expect(meter.getByTestId("context-unknown")).toHaveAttribute("role", "status");
    await expect(meter.getByRole("alert")).toHaveCount(0);
    await expect(meter.getByTestId("context-used")).toHaveCount(0);
    await expect(meter.getByTestId("context-window")).toHaveCount(0);
    await expect(meter.getByTestId("context-percent")).toHaveCount(0);
    await expect(meter.getByRole("progressbar")).toHaveCount(0);

    await openWithScenario(page, "model_changed");
    meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "unknown");
    await expect(meter.getByTestId("context-unknown")).toContainText("待上报");
    await expect(meter.getByTestId("context-reason")).toHaveText("模型切换后等待新数据");
    await expect(meter).not.toContainText("12.3k");
  });

  test("compaction 系统块展示触发/仅存在字段，旧 Run 快照保留且新值恢复", async ({ page }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "四态/交互逻辑在 desktop 验证；三视口由专门用例覆盖");
    await page.setViewportSize({ width: 1440, height: 960 });
    await openWithScenario(page, "compaction");
    let meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "unknown");
    await expect(meter.getByTestId("context-reason")).toHaveText("上下文压缩后等待新数据");
    await expect(meter).not.toContainText("12.3k");
    const row = page.getByTestId("run-compaction-row");
    await expect(row).toBeVisible();
    await expect(row).toContainText("上下文已压缩");
    await expect(row).toContainText("触发：自动");
    await expect(page.getByTestId("compaction-tokens-before")).toHaveText("压缩前 12k");
    await expect(page.getByTestId("compaction-tokens-after")).toHaveText("压缩后 2k");
    await expect(page.getByTestId("compaction-turns-covered")).toHaveText("覆盖 3 轮");
    await expect(page.getByTestId("context-snapshot-row").filter({ hasText: "已用 12.3k / 128k" }).first()).toContainText("已用 12.3k / 128k (9.6%)");

    await openWithScenario(page, "compaction_min");
    await expect(page.getByTestId("run-compaction-row")).toContainText("触发：provider 命令");
    await expect(page.getByTestId("compaction-tokens-before")).toHaveCount(0);
    await expect(page.getByTestId("compaction-tokens-after")).toHaveCount(0);
    await expect(page.getByTestId("compaction-turns-covered")).toHaveCount(0);
    await expect(page.getByTestId("run-compaction-row")).not.toContainText("压缩前 0");
    await expect(page.getByTestId("run-compaction-row")).not.toContainText("压缩后 0");
  });

  test("clear 新上下文复位未知并保留旧 Run 历史事件", async ({ page }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "四态/交互逻辑在 desktop 验证；三视口由专门用例覆盖");
    await page.setViewportSize({ width: 1440, height: 960 });
    await openWithScenario(page, "report");
    const meter = page.getByTestId("context-meter");
    await expect(meter.getByTestId("context-used")).toHaveText("12.3k");
    await page.getByTestId("thread-clear-btn").click();
    await expect(page.locator(".toast")).toContainText("已开启新上下文", { timeout: 15000 });
    await expect(meter).toHaveAttribute("data-state", "unknown", { timeout: 10000 });
    await expect(meter.getByTestId("context-reason")).toHaveText("已开启新上下文");
    await expect(meter).not.toContainText("12.3k");
    await expect(page.getByTestId("context-cleared-boundary")).toBeVisible();
    await expect(page.getByTestId("context-snapshot-row").filter({ hasText: "已用 12.3k / 128k" }).first()).toContainText("已用 12.3k / 128k (9.6%)");
  });

  test("WS 实时 context/compaction/模型切换/100%+ 与重复 seq 去重", async ({ page }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "四态/交互逻辑在 desktop 验证；三视口由专门用例覆盖");
    await page.setViewportSize({ width: 1440, height: 960 });
    await openWithScenario(page, "none");
    const meter = page.getByTestId("context-meter");
    await expect(meter).toHaveAttribute("data-state", "unknown");
    await expect(meter.getByTestId("context-reason")).toHaveText("新 Run 尚无上下文数据");
    const base = { state: "estimate", captured_at: "2026-12-20T12:00:00Z", used_tokens: 5000, window_tokens: 10000 };
    await emit(page, "run.context", "run-001", 20, base, "2026-12-20T12:00:00Z");
    await expect(meter).toHaveAttribute("data-state", "estimate");
    await expect(meter.getByTestId("context-used")).toHaveText("5k");
    await expect(meter.getByTestId("context-window")).toHaveText("10k");
    await expect(meter.getByTestId("context-percent")).toHaveText("50%");
    // Duplicate seq (even with different ts/key) must not render a second snapshot block.
    await emit(page, "run.context", "run-001", 20, base, "2026-12-20T12:00:01Z");
    await page.waitForTimeout(150);
    await expect(page.getByTestId("context-snapshot-row")).toHaveCount(1);

    await emit(page, "run.compaction", "run-001", 21, { trigger: "relay_command", tokens_before: 5000 });
    await expect(meter).toHaveAttribute("data-state", "unknown");
    await expect(meter.getByTestId("context-reason")).toHaveText("上下文压缩后等待新数据");
    await expect(page.getByTestId("run-compaction-row")).toContainText("触发：Relay 命令");
    await expect(page.getByTestId("compaction-tokens-before")).toHaveText("压缩前 5k");
    await expect(page.getByTestId("compaction-tokens-after")).toHaveCount(0);
    await expect(page.getByTestId("compaction-turns-covered")).toHaveCount(0);

    await emit(page, "run.context", "run-001", 22, { state: "estimate", captured_at: "2026-12-20T12:00:02Z", used_tokens: 3000, window_tokens: 10000 });
    await expect(meter).toHaveAttribute("data-state", "estimate");
    await expect(meter.getByTestId("context-used")).toHaveText("3k");

    await emit(page, "run.context", "run-001", 23, { state: "unknown", captured_at: "2026-12-20T12:00:03Z", reason: "model_changed" });
    await expect(meter).toHaveAttribute("data-state", "unknown");
    await expect(meter.getByTestId("context-reason")).toHaveText("模型切换后等待新数据");
    await expect(meter).not.toContainText("3k");

    await emit(page, "run.context", "run-001", 24, { state: "percentage", captured_at: "2026-12-20T12:00:04Z", percent: 128 });
    await expect(meter).toHaveAttribute("data-state", "percentage");
    await expect(meter.getByTestId("context-percent")).toHaveText("128%");
    await expect(meter.getByRole("progressbar")).toHaveAttribute("aria-valuetext", "128%");
  });

  test("三视口四态/compaction/clear 截图与 DOM/对比度/A11y 探针（含 dark/light）", async ({ page }, testInfo) => {
    test.setTimeout(180000);
    const project = testInfo.project.name;
    await page.setViewportSize(
      project === "desktop" ? { width: 1440, height: 960 } : project === "tablet" ? { width: 768, height: 1024 } : { width: 390, height: 844 },
    );

    const audit = (scenario: string) => page.evaluate((scenario) => {
      type RGBA = { r: number; g: number; b: number; a: number };
      const parseColor = (s: string): RGBA | null => {
        const t = (s || "").trim();
        let m = t.match(/^rgba?\(([^)]+)\)$/i);
        if (m) {
          const p = m[1]!.split(/[,/\s]+/).filter(Boolean).map(Number);
          if (p.length >= 3 && p.slice(0, 3).every((v) => Number.isFinite(v))) return { r: p[0]!, g: p[1]!, b: p[2]!, a: p[3] ?? 1 };
        }
        m = t.match(/^color\(srgb\s+([^)]+)\)$/i);
        if (m) {
          const p = m[1]!.replace(/\//g, " ").split(/\s+/).filter(Boolean).map(Number);
          if (p.length >= 3 && p.slice(0, 3).every((v) => Number.isFinite(v))) return { r: p[0]! * 255, g: p[1]! * 255, b: p[2]! * 255, a: p[3] ?? 1 };
        }
        if (t === "transparent") return { r: 0, g: 0, b: 0, a: 0 };
        return null;
      };
      const over = (fg: RGBA, bg: RGBA): RGBA => ({
        r: fg.r * fg.a + bg.r * (1 - fg.a),
        g: fg.g * fg.a + bg.g * (1 - fg.a),
        b: fg.b * fg.a + bg.b * (1 - fg.a),
        a: fg.a + bg.a * (1 - fg.a),
      });
      const lum = (c: RGBA) => {
        const f = (v: number) => {
          const x = Math.max(0, Math.min(255, v)) / 255;
          return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
        };
        return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b);
      };
      const ratio = (a: RGBA, b: RGBA) => {
        const la = lum(a);
        const lb = lum(b);
        return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
      };
      const isVisible = (el: Element) => {
        const r = el.getBoundingClientRect();
        if (r.width <= 0 || r.height <= 0) return false;
        const cs = getComputedStyle(el);
        return cs.display !== "none" && cs.visibility !== "hidden" && Number(cs.opacity) > 0.05;
      };
      const effectiveBg = (el: Element): RGBA | null => {
        const layers: RGBA[] = [];
        for (let n: Element | null = el; n; n = n.parentElement) {
          const cs = getComputedStyle(n);
          if (cs.backgroundImage && cs.backgroundImage !== "none") return null;
          const c = parseColor(cs.backgroundColor);
          if (c && c.a > 0) layers.push(c);
          if (c && c.a >= 0.999) break;
        }
        let bg: RGBA = { r: 255, g: 255, b: 255, a: 1 };
        for (let i = layers.length - 1; i >= 0; i--) bg = over(layers[i]!, bg);
        return bg;
      };
      const meter = document.querySelector('[data-testid="context-meter"]') as HTMLElement;
      if (!meter) return { fatal: "missing context-meter" };
      const mr = meter.getBoundingClientRect();
      const textFailures: string[] = [];
      const graphicFailures: string[] = [];
      if (isVisible(meter)) {
        for (const el of Array.from(meter.querySelectorAll("*"))) {
          if (!isVisible(el)) continue;
          const ownText = Array.from(el.childNodes).some((n) => n.nodeType === Node.TEXT_NODE && (n.textContent ?? "").trim());
          if (!ownText) continue;
          const cs = getComputedStyle(el);
          const fg = parseColor(cs.color);
          const bg = effectiveBg(el);
          if (!fg || !bg) continue;
          const ratioVal = ratio(over(fg, bg), bg);
          if (ratioVal < 4.5) textFailures.push(`${el.tagName}.${el.className}:${ratioVal.toFixed(2)}`);
        }
      }
      const fill = meter.querySelector(".context-fill") as HTMLElement | null;
      const track = meter.querySelector('[role="progressbar"]') as HTMLElement | null;
      if (fill && track && isVisible(fill)) {
        const fg = parseColor(getComputedStyle(fill).backgroundColor);
        const bg = effectiveBg(track);
        if (fg && bg) {
          const r = ratio(over(fg, bg), bg);
          if (r < 3) graphicFailures.push(r.toFixed(2));
        }
      }
      const pct = document.querySelector('[data-testid="context-percent"]') as HTMLElement | null;
      const summary = meter.querySelector("summary") as HTMLElement | null;
      const detailsBody = meter.querySelector(".context-details-body") as HTMLElement | null;
      const composer = document.querySelector(".chat-input-wrapper") as HTMLElement | null;
      return {
        state: meter.getAttribute("data-state"),
        bodyScroll: document.documentElement.scrollWidth,
        innerWidth: window.innerWidth,
        meterLeft: Math.round(mr.left),
        meterRight: Math.round(mr.right),
        meterScroll: meter.scrollWidth,
        meterClient: meter.clientWidth,
        pctText: pct?.textContent?.trim() ?? "",
        pctTruncated: pct ? pct.scrollWidth > pct.clientWidth + 1 : false,
        summaryHeight: summary ? Math.round(summary.getBoundingClientRect().height) : 0,
        detailsBottom: detailsBody && isVisible(detailsBody) ? Math.round(detailsBody.getBoundingClientRect().bottom) : 0,
        composerTop: composer ? Math.round(composer.getBoundingClientRect().top) : 0,
        textFailures,
        graphicFailures,
        roleProgress: meter.querySelectorAll('[role="progressbar"]').length,
        statusRole: meter.querySelector('[data-testid="context-unknown"]')?.getAttribute("role") ?? "",
        hasOldNumbers: meter.textContent?.includes("12.3k") ?? false,
        compactionText: document.querySelector('[data-testid="run-compaction-row"]')?.textContent ?? "",
        scenario,
      };
    }, scenario);

    const shots = "test-results/screenshots";
    const scenarios = ["report", "estimate", "estimate_nowindow", "percentage", "unknown_unsupported", "compaction"] as const;
    for (const scenario of scenarios) {
      await openWithScenario(page, scenario);
      await page.evaluate(() => document.documentElement.setAttribute("data-theme", "dark"));
      if (scenario === "report") {
        await page.getByTestId("context-meter").locator("summary").click();
      }
      const dark = await audit(scenario);
      expect(dark.fatal).toBeUndefined();
      expect(dark.bodyScroll, `${project} ${scenario} horizontal overflow`).toBeLessThanOrEqual(dark.innerWidth + 1);
      expect(dark.meterLeft, `${project} ${scenario} meter left`).toBeGreaterThanOrEqual(0);
      expect(dark.meterRight, `${project} ${scenario} meter right`).toBeLessThanOrEqual(dark.innerWidth + 1);
      expect(dark.meterScroll, `${project} ${scenario} meter internal overflow`).toBeLessThanOrEqual(dark.meterClient + 1);
      expect(dark.textFailures, `${project} ${scenario} dark contrast`).toEqual([]);
      expect(dark.graphicFailures, `${project} ${scenario} dark graphic contrast`).toEqual([]);
      if (project !== "desktop" && dark.summaryHeight > 0) {
        expect(dark.summaryHeight, `${project} touch target`).toBeGreaterThanOrEqual(44);
      }
      if (scenario === "report" && dark.detailsBottom > 0) {
        expect(dark.detailsBottom, `${project} details overlaps composer`).toBeLessThanOrEqual(dark.composerTop + 1);
      }
      if (scenario === "percentage") {
        expect(dark.pctText).toBe("128.5%");
        expect(dark.pctTruncated).toBe(false);
        expect(dark.roleProgress).toBe(1);
      }
      if (scenario === "unknown_unsupported") {
        expect(dark.statusRole).toBe("status");
        expect(dark.roleProgress).toBe(0);
        expect(dark.hasOldNumbers).toBe(false);
      }
      if (scenario === "compaction") {
        expect(dark.compactionText).toContain("上下文已压缩");
        expect(dark.compactionText).toContain("触发：自动");
        expect(dark.hasOldNumbers).toBe(false);
        expect(dark.statusRole).toBe("status");
      }
      await page.screenshot({ path: `${shots}/context-${project}-${scenario}-dark.png`, fullPage: false });

      // Light theme probe + screenshot for the primary report/percentage states.
      await page.evaluate(() => {
        document.documentElement.setAttribute("data-theme", "light");
        if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
          document.documentElement.setAttribute("data-testid-reduced-motion", "1");
        }
      });
      const light = await audit(scenario);
      expect(light.textFailures, `${project} ${scenario} light contrast`).toEqual([]);
      expect(light.graphicFailures, `${project} ${scenario} light graphic contrast`).toEqual([]);
      if (scenario === "report" || scenario === "estimate" || scenario === "percentage") {
        await page.screenshot({ path: `${shots}/context-${project}-${scenario}-light.png`, fullPage: false });
      }
    }

    // clear: 新上下文复位 unknown，旧 Run 历史快照仍保留在时间线。
    await openWithScenario(page, "report");
    await page.getByTestId("thread-clear-btn").click();
    await expect(page.getByTestId("context-meter")).toHaveAttribute("data-state", "unknown", { timeout: 15000 });
    await expect(page.getByTestId("context-reason")).toHaveText("已开启新上下文");
    await page.evaluate(() => document.documentElement.setAttribute("data-theme", "dark"));
    const cleared = await audit("clear");
    expect(cleared.fatal).toBeUndefined();
    expect(cleared.state).toBe("unknown");
    expect(cleared.hasOldNumbers).toBe(false);
    expect(cleared.bodyScroll).toBeLessThanOrEqual(cleared.innerWidth + 1);
    expect(cleared.textFailures).toEqual([]);
    expect(cleared.roleProgress).toBe(0);
    await expect(page.getByTestId("context-cleared-boundary")).toBeVisible();
    await expect(page.getByTestId("context-snapshot-row").filter({ hasText: "12.3k" }).first()).toBeVisible();
    await page.screenshot({ path: `${shots}/context-${project}-clear-dark.png`, fullPage: false });
  });
});
