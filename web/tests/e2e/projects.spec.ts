import { test, expect } from "./fixtures/app";

async function login(page: import("@playwright/test").Page) {
  await page.goto("/");
  await page.waitForLoadState("networkidle", { timeout: 30000 });
  await page.getByRole("textbox", { name: "用户名" }).fill("admin");
  await page.getByRole("textbox", { name: "密码" }).fill("password");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByText("已连接")).toBeVisible({ timeout: 15000 });
}

test.describe("项目轴（卡 10 / WEB-080）", () => {
  test.beforeEach(async ({ page }) => {
    await login(page);
  });

  test("按项目分组、最近活跃降序、host 徽标与计数", async ({ page }) => {
    const groups = page.locator(".sl-project-group");
    await expect(groups).toHaveCount(3);
    const names = (await groups.locator(".sl-project-name").allTextContents()).map((name) => name.trim());
    expect(names).toEqual(["tmp", "relay", "web"]);
    await expect(groups.locator(".sl-host-badge")).toHaveText(["Development", "Development", "Development"]);

    const relay = page.locator('.sl-project-group[data-project-id="proj-relay"]');
    await expect(relay.locator(".sl-badge-run")).toHaveText("1");
    const tmp = page.locator('.sl-project-group[data-project-id="proj-tmp"]');
    await expect(tmp.locator(".sl-badge-wait")).toHaveText("1");
  });

  test("选中项目筛选会话并可清除", async ({ page }) => {
    const relay = page.locator('.sl-project-group[data-project-id="proj-relay"]');
    const select = relay.locator(".sl-project-select");
    await select.click();
    await expect(select).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".sl-filter-note")).toContainText("仅显示项目：relay");
    await expect(page.locator(".sl-project-group")).toHaveCount(1);
    await expect(page.locator("button.sl-row")).toHaveCount(1);
    await expect(page.locator("button.sl-row")).toContainText("relay");

    await page.locator(".sl-filter-note button").click();
    await expect(page.locator(".sl-project-group")).toHaveCount(3);
    await expect(page.locator("button.sl-row")).toHaveCount(3);
  });

  test("项目菜单：Esc 关闭并归还焦点；重命名", async ({ page }) => {
    const web = page.locator('.sl-project-group[data-project-id="proj-web"]');
    const trigger = web.locator(".sl-project-more");
    await trigger.click();
    const menu = page.locator(".sl-project-menu");
    await expect(menu).toBeVisible();
    await expect(menu.getByRole("menuitem", { name: "在此项目新建会话" })).toBeVisible();
    await expect(menu.getByRole("menuitem", { name: "重命名" })).toBeVisible();
    await expect(menu.getByRole("menuitem", { name: "归档" })).toBeVisible();

    await page.keyboard.press("Escape");
    await expect(menu).toHaveCount(0);
    await expect(trigger).toBeFocused();

    await trigger.click();
    await menu.getByRole("menuitem", { name: "重命名" }).click();
    const input = page.getByRole("textbox", { name: "项目名称" });
    await expect(input).toHaveValue("web");
    await input.fill("web-renamed");
    await page.getByRole("button", { name: "保存" }).click();
    await expect(web.locator(".sl-project-select")).toContainText("web-renamed");
    await expect(input).toHaveCount(0);
  });

  test("归档不删 run 历史，可取消归档", async ({ page }) => {
    const tmp = page.locator('.sl-project-group[data-project-id="proj-tmp"]');
    await tmp.locator(".sl-project-more").click();
    await page.locator(".sl-project-menu").getByRole("menuitem", { name: "归档" }).click();
    await expect(tmp.locator(".sl-archived-badge")).toHaveText("已归档");
    await expect(page.locator("button.sl-row")).toHaveCount(3);
    await expect(tmp.locator("button.sl-row")).toHaveCount(1);

    await tmp.locator(".sl-project-more").click();
    const menu = page.locator(".sl-project-menu");
    await expect(menu.getByRole("menuitem", { name: "在此项目新建会话" })).toBeDisabled();
    await menu.getByRole("menuitem", { name: "取消归档" }).click();
    await expect(tmp.locator(".sl-archived-badge")).toHaveCount(0);
    await expect(page.locator("button.sl-row")).toHaveCount(3);
  });

  test("在此项目新建会话预填 host 与 cwd，并用 project_id 启动", async ({ page }) => {
    const relay = page.locator('.sl-project-group[data-project-id="proj-relay"]');
    await relay.locator(".sl-project-more").click();
    await page.locator(".sl-project-menu").getByRole("menuitem", { name: "在此项目新建会话" }).click();
    await expect(page.locator(".page-title")).toHaveText("启动运行");
    const hint = page.getByTestId("start-project-hint");
    await expect(hint).toContainText("relay");
    await expect(hint).toContainText("host-dev");
    await expect(hint).toContainText("/home/ab/projects/relay");
    await expect(page.locator(".launch-form select").first()).toHaveValue("host-dev");
    await expect(page.locator("input[placeholder='/path/to/project']")).toHaveValue("/home/ab/projects/relay");

    await page.locator(".launch-form .btn-primary").click();
    await expect(page.getByText("已启动 opencode")).toBeVisible({ timeout: 10000 });
    const sent = await page.evaluate(() => {
      return (window as unknown as Record<string, unknown>).__e2eLastRunStart;
    });
    expect(sent).toMatchObject({
      host_id: "host-dev",
      cwd: "/home/ab/projects/relay",
      project_id: "proj-relay",
      tool: "opencode",
    });
  });

  test("手动填写 cwd 启动时先 ensure 解析项目并携带 project_id", async ({ page }) => {
    await page.getByRole("button", { name: "启动" }).first().click();
    const cwdInput = page.locator("input[placeholder='/path/to/project']");
    await expect(cwdInput).toBeVisible();
    await cwdInput.fill("/home/ab/projects/web");
    await page.locator(".launch-form .btn-primary").click();
    await expect(page.getByText("已启动 opencode")).toBeVisible({ timeout: 10000 });
    const sent = await page.evaluate(() => {
      return (window as unknown as Record<string, unknown>).__e2eLastRunStart;
    });
    expect(sent).toMatchObject({
      host_id: "host-dev",
      cwd: "/home/ab/projects/web",
      project_id: "proj-web",
      tool: "opencode",
    });
  });
});
