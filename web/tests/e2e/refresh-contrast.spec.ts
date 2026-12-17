import { test, expect } from "./fixtures/app";

test.use({ trace: "off", video: "off", screenshot: "off" });

async function openState(page: import("@playwright/test").Page, state: string, theme: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?e2e_states=1");
  await page.waitForLoadState("domcontentloaded");
  await page.waitForTimeout(400);
  const loginBtn = page.getByRole("button", { name: "登录" });
  if (await loginBtn.isVisible().catch(() => false)) {
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await loginBtn.click();
  }
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
  await expect(page.locator("button.sl-row").first()).toBeVisible({ timeout: 10000 });
  await page.evaluate((t) => document.documentElement.setAttribute("data-theme", t), theme);
  if (state === "detail") {
    await page
      .locator('.sl-project-group[data-project-id="proj-relay"] button.sl-row')
      .filter({ has: page.locator('.run-state[data-state="running"]') })
      .first()
      .click();
    await expect(page.locator(".chat-feed .chat-row").first()).toBeVisible({ timeout: 10000 });
  } else if (state === "approval") {
    await page.locator('button.sl-row').filter({ has: page.locator('.run-state[data-state="awaiting_approval"]') }).first().click();
    await expect(page.getByRole("dialog")).toBeVisible({ timeout: 10000 });
    await expect(page.getByRole("dialog").getByRole("button", { name: "取消" })).toBeFocused({ timeout: 3000 });
  } else if (state === "awaiting-input") {
    await page.locator('button.sl-row').filter({ has: page.locator('.run-state[data-state="awaiting_input"]') }).first().click();
    await expect(page.locator(".awaiting-card-prompt")).toContainText("需要你确认下一步", { timeout: 10000 });
  } else if (state === "settings") {
    await page.evaluate(() => {
      const btns = Array.from(document.querySelectorAll("nav button")) as HTMLButtonElement[];
      const target = btns.find((b) => (b.textContent ?? "").trim() === "设置" && b.getBoundingClientRect().width > 0);
      target?.click();
    });
    await expect(page.locator(".page-title")).toHaveText("设置");
    await page.getByRole("button", { name: "生成配对码" }).click();
    await expect(page.getByTestId("pair-qr")).toBeVisible();
  }
}

function auditContrast(page: import("@playwright/test").Page) {
  return page.evaluate(() => {
    type RGBA = { r: number; g: number; b: number; a: number };
    const parseColor = (s: string): RGBA | null => {
      const t = (s || "").trim();
      let m = t.match(/^rgba?\(([^)]+)\)$/i);
      if (m) {
        const p = m[1]!.split(/[,/\s]+/).filter(Boolean).map(Number);
        if (p.length >= 3 && p.slice(0, 3).every((v) => Number.isFinite(v))) {
          return { r: p[0]!, g: p[1]!, b: p[2]!, a: p[3] ?? 1 };
        }
      }
      m = t.match(/^color\(srgb\s+([^)]+)\)$/i);
      if (m) {
        const p = m[1]!.replace(/\//g, " ").split(/\s+/).filter(Boolean).map(Number);
        if (p.length >= 3 && p.slice(0, 3).every((v) => Number.isFinite(v))) {
          return { r: p[0]! * 255, g: p[1]! * 255, b: p[2]! * 255, a: p[3] ?? 1 };
        }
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
    const failures: any[] = [];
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
      const eff: RGBA = over(fg, bg);
      const cr = ratio(eff, bg);
      const fs = parseFloat(cs.fontSize);
      const fw = parseInt(cs.fontWeight, 10) || 400;
      const large = fs >= 24 || (fs >= 18.66 && fw >= 700);
      const threshold = large ? 3 : 4.5;
      if (cr + 0.01 < threshold) {
        failures.push({
          tag: el.tagName.toLowerCase(),
          cls: typeof el.className === "string" ? el.className : "",
          text: directText.slice(0, 40),
          cr: Math.round(cr * 100) / 100,
          fs,
          fw,
        });
      }
    }
    return failures;
  });
}

test("6.2 五态 × 明暗主题文字对比度 ≥ 4.5（正文/meta/状态胶囊）", async ({ page }, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "固定 1440 视口由 desktop 项目驱动");
  test.setTimeout(120000);
  for (const theme of ["light", "dark"]) {
    for (const state of ["overview", "detail", "approval", "awaiting-input", "settings"]) {
      await openState(page, state, theme);
      const failures = await auditContrast(page);
      expect(failures, `${theme} ${state} contrast failures`).toEqual([]);
    }
  }
});
