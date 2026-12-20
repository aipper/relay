import { test, expect } from "./fixtures/app";

async function login(page: import("@playwright/test").Page) {
  await page.goto("/");
  await page.waitForLoadState("domcontentloaded");
  await page.waitForTimeout(800);
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByRole("button", { name: "会话" })).toBeVisible({ timeout: 30000 });
}

test.describe("Thread 模型 UI", () => {
  test("侧栏一 Thread 一行且展示 Thread 标题与详情 thread id", async ({ page }) => {
    await login(page);
    await expect(page.locator("button.sl-row")).toHaveCount(3, { timeout: 10000 });
    const relayRow = page.locator("button.sl-row").filter({ hasText: "relay" }).first();
    await expect(relayRow).toHaveAttribute("data-thread-id", "thr-001");
    await relayRow.click();
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001", { timeout: 10000 });
    await expect(page.getByTestId("run-boundary")).toHaveCount(1);
  });

  test("Run 深链通过 run→thread 定位并订阅", async ({ page }) => {
    await page.goto("/#/r/run-001");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(800);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001", { timeout: 15000 });
    await expect(page.locator(".chat-feed")).toBeVisible();
  });

  test("新上下文：同 Thread 内追加 Run 边界与清空分界，不新建 Thread", async ({ page }) => {
    await login(page);
    await page.locator("button.sl-row").filter({ hasText: "relay" }).first().click();
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001", { timeout: 10000 });
    await expect(page.getByTestId("run-boundary")).toHaveCount(1);
    await page.getByTestId("thread-clear-btn").click();
    await expect(page.locator(".toast")).toContainText("已开启新上下文", { timeout: 15000 });
    await expect(page.getByTestId("context-cleared-boundary")).toBeVisible({ timeout: 10000 });
    await expect(page.getByTestId("context-cleared-boundary")).toContainText("上下文已清空");
    await expect(page.getByTestId("run-boundary")).toHaveCount(2);
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001");
    await expect(page.locator("button.sl-row")).toHaveCount(3);
    await expect(page.locator('button.sl-row[data-thread-id="thr-001"]')).toHaveCount(1);
  });

  test("新上下文失败展示错误且保留同 Thread", async ({ page }) => {
    await login(page);
    await page.locator("button.sl-row").filter({ hasText: "relay" }).first().click();
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001", { timeout: 10000 });
    await page.evaluate(() => { (window as any).__e2eThreadClearFail = "thread_clear_stop_timeout"; });
    await page.getByTestId("thread-clear-btn").click();
    await expect(page.getByTestId("thread-action-error")).toContainText("thread_clear_stop_timeout", { timeout: 10000 });
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001");
  });

  test("三视口截图与 DOM/对比度/A11y 探针", async ({ page }, testInfo) => {
    test.setTimeout(120000);
    const project = testInfo.project.name;
    const shots = "test-results/screenshots";
    await page.setViewportSize(
      project === "desktop" ? { width: 1440, height: 960 } : project === "tablet" ? { width: 768, height: 1024 } : { width: 390, height: 844 },
    );

    const audit = async (label: string, opts: { alert?: boolean } = {}) => {
      const result = await page.evaluate(() => {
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
        const contrastFailures: any[] = [];
        for (const el of Array.from(document.querySelectorAll("*"))) {
          if (!isVisible(el) || el.closest("svg")) continue;
          const directText = Array.from(el.childNodes)
            .filter((n) => n.nodeType === 3)
            .map((n) => (n.textContent ?? "").trim())
            .filter(Boolean)
            .join(" ");
          if (!directText) continue;
          const cs = getComputedStyle(el);
          const fg = parseColor(cs.color);
          const bg = effectiveBg(el);
          if (!fg || !bg) continue;
          const cr = ratio(over(fg, bg), bg);
          const fs = parseFloat(cs.fontSize);
          const fw = parseInt(cs.fontWeight, 10) || 400;
          const large = fs >= 24 || (fs >= 18.66 && fw >= 700);
          if (cr + 0.01 < (large ? 3 : 4.5)) {
            contrastFailures.push({
              tag: el.tagName.toLowerCase(),
              cls: typeof el.className === "string" ? el.className : "",
              text: directText.slice(0, 40),
              cr: Math.round(cr * 100) / 100,
            });
          }
        }
        const ids = Array.from(document.querySelectorAll("[id]")).map((e) => e.id).filter(Boolean);
        const duplicateIds = Array.from(new Set(ids.filter((id, i) => ids.indexOf(id) !== i)));
        const missingNames: string[] = [];
        const accessible = (el: Element) => {
          const aria = el.getAttribute("aria-label")?.trim();
          if (aria) return true;
          const by = el.getAttribute("aria-labelledby");
          if (by && by.split(/\s+/).some((id) => (document.getElementById(id)?.textContent ?? "").trim())) return true;
          if (el.getAttribute("title")?.trim()) return true;
          if ((el.textContent ?? "").trim()) return true;
          if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement) {
            if ((el as HTMLInputElement).placeholder?.trim()) return true;
            if (el.labels && el.labels.length > 0 && Array.from(el.labels).some((l) => (l.textContent ?? "").trim())) return true;
          }
          return false;
        };
        for (const el of Array.from(document.querySelectorAll("button, a, input, select, textarea, [role='button']"))) {
          if (!isVisible(el)) continue;
          if (el.hasAttribute("disabled") || el.getAttribute("aria-disabled") === "true") continue;
          if (!accessible(el)) {
            const cls = typeof el.className === "string" ? el.className : "";
            missingNames.push(`${el.tagName.toLowerCase()}.${cls.slice(0, 30)}:${el.outerHTML.slice(0, 160)}`);
          }
        }
        const imagesMissingAlt = Array.from(document.querySelectorAll("img")).filter((img) => isVisible(img) && !img.hasAttribute("alt")).length;
        return {
          overflow: document.documentElement.scrollWidth - window.innerWidth,
          duplicateIds,
          missingNames,
          contrastFailures,
          imagesMissingAlt,
          nav: document.querySelectorAll("nav").length,
          main: document.querySelectorAll("main").length,
          alerts: Array.from(document.querySelectorAll("[role='alert']")).filter(isVisible).length,
        };
      });
      expect(result.overflow, `${label}: horizontal overflow ${result.overflow}px`).toBeLessThanOrEqual(1);
      expect(result.duplicateIds, `${label}: duplicate ids`).toEqual([]);
      expect(result.missingNames, `${label}: controls missing accessible name`).toEqual([]);
      expect(result.contrastFailures, `${label}: contrast failures`).toEqual([]);
      expect(result.imagesMissingAlt, `${label}: images missing alt`).toBe(0);
      expect(result.nav, `${label}: nav landmark`).toBeGreaterThan(0);
      expect(result.main, `${label}: main landmark`).toBeGreaterThan(0);
      if (opts.alert) expect(result.alerts, `${label}: visible role=alert`).toBeGreaterThan(0);
    };

    const snap = async (name: string) => {
      await page.screenshot({ path: `${shots}/threads-${project}-${name}.png`, fullPage: false });
    };

    await login(page);
    await expect(page.locator("button.sl-row").first()).toBeVisible({ timeout: 10000 });
    await snap("list");
    await audit(`${project}-list`);

    await page.locator("button.sl-row").filter({ hasText: "relay" }).first().click();
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001", { timeout: 10000 });
    await expect(page.getByTestId("run-boundary")).toHaveCount(1);
    await snap("timeline");
    await audit(`${project}-timeline`);
    if (project === "desktop") {
      await page.evaluate(() => document.documentElement.setAttribute("data-theme", "dark"));
      await audit(`${project}-timeline-dark`);
      await page.evaluate(() => document.documentElement.removeAttribute("data-theme"));
    }

    await page.getByTestId("thread-clear-btn").click();
    await expect(page.getByTestId("context-cleared-boundary")).toBeVisible({ timeout: 15000 });
    await expect(page.getByTestId("run-boundary")).toHaveCount(2);
    await snap("clear");
    await page.screenshot({ path: `${shots}/threads-${project}.png`, fullPage: false });
    await audit(`${project}-clear`);

    await page.goto("/#/r/run-002");
    await expect(page.getByTestId("thread-id")).toHaveText("thr-002", { timeout: 15000 });
    const resumeHint = page.getByTestId("thread-resume-state");
    await expect(resumeHint).toContainText("已结束 · 发送将恢复上次上下文");
    await snap("resume");
    await audit(`${project}-resume`);

    await page.evaluate(() => { (window as any).__e2eThreadInputResumeFail = "provider_session_not_found"; });
    await page.getByTestId("chat-input").fill("继续但恢复失败");
    await page.getByTestId("chat-send").click();
    const inputError = page.getByTestId("thread-input-error");
    await expect(inputError).toBeVisible({ timeout: 10000 });
    await expect(inputError).toContainText("恢复上次上下文失败");
    await snap("resume-error");
    await audit(`${project}-resume-error`, { alert: true });

    await page.goto("/#/r/run-001");
    await page.reload();
    await page.locator("button.sl-row").filter({ hasText: "relay" }).first().click();
    await expect(page.getByTestId("thread-id")).toHaveText("thr-001", { timeout: 15000 });
    await page.evaluate(() => { (window as any).__e2eThreadForkFail = "handoff_write_failed"; });
    await page.getByTestId("thread-fork-btn").click();
    const actionError = page.getByTestId("thread-action-error");
    await expect(actionError).toContainText("handoff_write_failed", { timeout: 10000 });
    await snap("fork-error");
    await audit(`${project}-fork-error`, { alert: true });

    await page.getByRole("button", { name: "启动" }).first().click();
    const panel = page.getByTestId("provider-session-import");
    await expect(panel).toBeVisible({ timeout: 10000 });
    await expect(panel.locator('[data-provider-session="ses-unbound-1"]')).toBeVisible();
    await panel.locator('[data-provider-session="ses-unbound-1"] .ps-main').click();
    await expect(page.getByTestId("provider-session-selected")).toBeVisible();
    await expect(page.locator("#provider-project-select")).toHaveValue("proj-relay");
    await expect(page.getByRole("button", { name: "恢复并打开 Thread" })).toBeEnabled();
    await snap("import");
    await audit(`${project}-import`);
    if (project === "desktop") {
      await page.evaluate(() => document.documentElement.setAttribute("data-theme", "dark"));
      await audit(`${project}-import-dark`);
      await page.evaluate(() => document.documentElement.removeAttribute("data-theme"));
    }
  });
});
