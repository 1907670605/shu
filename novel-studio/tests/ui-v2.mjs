import { chromium, expect } from "@playwright/test";
import { mkdtempSync, copyFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
import { join } from "node:path";

const env = {
  ...process.env,
  NOVEL_HOME: mkdtempSync(join(tmpdir(), "studio-ui-v2-")),
};
const api = (name, args = {}) =>
  JSON.parse(
    execFileSync("target/release/examples/ui_test_host", [], {
      env,
      input: JSON.stringify({ name, args }),
      encoding: "utf8",
    }),
  );
const { novel_id } = api("create_novel", {
  request_id: "start",
  title: "如梦令",
});
const { created } = api("apply_changes", {
  novel_id,
  request_id: "plan",
  base_rev: 1,
  changes: [
    {
      kind: "chapter",
      title: "渡口",
      body: "摆渡人捡到了一片铜钱。",
      local_id: "@c1",
    },
    { kind: "chapter", title: "远山", local_id: "@c2" },
    { kind: "character", title: "摆渡人", local_id: "@p" },
    { kind: "item", title: "铜钱", local_id: "@coin" },
  ],
});
const c1 = created["@c1"],
  c2 = created["@c2"],
  p = created["@p"],
  coin = created["@coin"];
const event = api("apply_changes", {
  novel_id,
  request_id: "events",
  base_rev: 2,
  changes: [
    {
      kind: "event",
      title: "获得铜钱",
      source: c1,
      subject: coin,
      links: [p],
      fields: { 属性: "持有人", 变为: "摆渡人" },
      local_id: "@ev",
    },
    { kind: "knowledge", title: "古币来历", viewer: p, source: c1 },
    { kind: "reveal", title: "岸边的马车", source: c1 },
    { kind: "foreshadowing", title: "青铜旧事", source: c1, due: c2 },
  ],
}).created["@ev"];
api("apply_changes", {
  novel_id,
  request_id: "dependencies",
  base_rev: 3,
  changes: [{ kind: "task", title: "归还失物", links: [event], due: c2 }],
});
const browser = await chromium.launch({ channel: "chrome", headless: true });
try {
  const page = await browser.newPage({
    viewport: { width: 1220, height: 790 },
  });
  page.setDefaultTimeout(6000);
  await page.exposeFunction("invokeLocal", ({ name, args }) => api(name, args));
  await page.addInitScript(
    () =>
      (window.__TAURI_INTERNALS__ = {
        invoke: (cmd, a) =>
          cmd === "operate" ? window.invokeLocal(a) : Promise.resolve(),
      }),
  );
  await page.route("**/*", (r) => {
    const path = new URL(r.request().url()).pathname;
    if (!/^\/(assets\/[\w.-]+)?$/.test(path)) return r.abort();
    r.fulfill({ path: "dist" + (path === "/" ? "/index.html" : path) });
  });
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).first().click();
  const close = () => page.keyboard.press("Escape");
  const dialog = page.locator("article");
  await page.goto("http://localhost/");
  await page.locator(".book").first().click();
  await click("远山");
  await page.locator("summary").first().click();
  await page.getByLabel("规划", { exact: true }).check();
  await click("保存");
  await expect(page.locator(".workflow")).toContainText("1 / 6");
  await click("创作上下文");
  await expect(dialog).toContainText("青铜旧事");
  await page.screenshot({ path: "docs/创作上下文.png" });
  await page.getByLabel("预览视角").selectOption(p);
  await expect(dialog).toContainText("古币来历");
  await expect(dialog).not.toContainText("岸边的马车");
  await page.getByLabel("预览视角").selectOption("reader");
  await expect(dialog).toContainText("岸边的马车");
  await expect(dialog).not.toContainText("古币来历");
  await close();
  await click("渡口");
  await click("管理");
  await click("修改影响");
  await expect(dialog).toContainText("归还失物");
  await expect(dialog).toContainText("间接");
  await page.screenshot({ path: "docs/修改影响.png" });
  await close();
  await click("世界状态");
  await expect(page.locator(".state")).toHaveCount(1);
  await expect(page.locator(".state")).toContainText("摆渡人");
  await page.getByLabel("回查对象").selectOption(p);
  await expect(page.locator(".state")).toHaveCount(0);
  await page.getByLabel("回查对象").selectOption(coin);
  await expect(page.locator(".state")).toHaveCount(1);
  await page.getByLabel("查询时点").selectOption("start");
  await expect(page.locator(".state")).toHaveCount(0);
  await close();
  await click("剧情");
  await page
    .locator(".treelist button")
    .filter({ hasText: "获得铜钱" })
    .click();
  await expect(page.getByLabel("变化主体")).toHaveValue(coin);
  await click("全书搜索");
  await page.fill("#query", "铜钱");
  await click("混合检索");
  await expect(dialog.locator(".hit").first()).toBeVisible();
  if (api("get_capabilities").local_embeddings) {
    await expect(dialog).toContainText("本地 BGE");
    await click("补全语义索引");
    await expect(dialog).toContainText("本地向量已覆盖");
  }
  await close();
  const { book_rev } = api("get_novel", { novel_id });
  api("apply_changes", {
    request_id: "many",
    novel_id,
    base_rev: book_rev,
    changes: Array.from({ length: 325 }, (_, i) => ({
      kind: "event",
      title: "长篇事件" + (i + 1),
    })),
  });
  await expect(page.getByLabel("目录页码")).toBeVisible({ timeout: 8000 });
  await expect(page.locator(".treelist button")).toHaveCount(150);
  await click("下一页");
  await expect(page.getByLabel("目录页码")).toHaveValue("1");
  await page.getByPlaceholder("筛选标题").fill("长篇事件325");
  await expect(page.locator(".treelist button")).toHaveCount(1);
  await expect(page.locator(".treelist")).toContainText("长篇事件325");
  await click("书架");
  await click("迁移作品");
  const backup = api("backup", { novel_id });
  const inbox = await page.locator(".transfer-path").textContent();
  copyFileSync(backup, join(inbox, "test.bak"));
  await click("导入全部备份");
  await expect(dialog).toContainText("已导入 1 本");
  await close();
  await expect(page.locator(".book")).toHaveCount(2);
  console.log(
    "PASS V2 UI timeline, state, character/reader perspectives, workflow, impact, hybrid search and backup transfer",
  );
} finally {
  await browser.close();
}
