import { test, expect } from "./fixtures/app";

test.describe("4.5 token/动效收敛", () => {
  test.beforeEach(async ({}, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "动效门禁在桌面项目固定检查");
  });

  test("prefers-reduced-motion 总开关关闭 transition 与 animation", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.goto("/");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(400);
    await page.getByRole("textbox", { name: "用户名" }).fill("admin");
    await page.getByRole("textbox", { name: "密码" }).fill("password");
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });

    const styles = await page.evaluate(() => {
      const el = document.querySelector(".sl-project-more") as HTMLElement;
      const cs = getComputedStyle(el);
      const btn = getComputedStyle(document.querySelector("button") as HTMLElement);
      return {
        duration: cs.transitionDuration,
        property: cs.transitionProperty,
        animationName: cs.animationName,
        buttonDuration: btn.transitionDuration,
        buttonAnimation: btn.animationName,
      };
    });
    expect(styles.duration.split(",").every((v) => v.trim() === "0s")).toBe(true);
    expect(styles.buttonDuration.split(",").every((v) => v.trim() === "0s")).toBe(true);
    expect(styles.animationName).toBe("none");
    expect(styles.buttonAnimation).toBe("none");
  });
});
