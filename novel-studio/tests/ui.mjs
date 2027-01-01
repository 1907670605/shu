import { chromium, expect } from "@playwright/test";
import { mkdtempSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
const dir = mkdtempSync(tmpdir() + "/studio-ui-");
const env = { ...process.env, NOVEL_HOME: dir };
const run = (exe, args, data) =>
  JSON.parse(
    execFileSync(exe, args, {
      env,
      input: JSON.stringify(data),
      encoding: "utf8",
    }),
  );
const api = (name, args = {}) =>
  run("target/release/examples/ui_test_host", [], { name, args });
const mcp = (name, args = {}) =>
  run("bin/novel-mcp", ["--mode", "read-write", "--call", name], args);
const browser = await chromium.launch({ channel: "chrome", headless: true });
try {
  const page = await browser.newPage({
    viewport: { width: 1220, height: 790 },
  });
  page.setDefaultTimeout(4000);
  page.on("pageerror", console.error);
  await page.exposeFunction("backend", ({ name, args }) => api(name, args));
  await page.addInitScript(
    () =>
      (window.__TAURI_INTERNALS__ = {
        invoke: (cmd, data) =>
          cmd === "appearance" ? Promise.resolve() : window.backend(data),
      }),
  );
  await page.route("**/*", (route) => {
    const path = new URL(route.request().url()).pathname;
    if (!/^\/(assets\/[\w.-]+)?$/.test(path)) return route.abort();
    route.fulfill({ path: "dist" + (path == "/" ? "/index.html" : path) });
  });
  await page.goto("http://localhost/");
  const click = async (name) =>
    page.getByRole("button", { name, exact: true }).first().click();
  const btn = (name) => page.getByRole("button", { name, exact: true }).first();
  await page.waitForSelector(".newbook");
  await page.screenshot({ path: ".tools/shelf.png" });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.selectOption("select[aria-label=界面主题]", "light");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.selectOption("select[aria-label=界面主题]", "dark");
  await click("新建作品");
  await page.fill("#newtitle", "山海之间");
  await click("创建作品");
  await page.waitForSelector(".paper");
  await click("新建章节");
  await page.fill("#newtitle", "第一章　归舟");
  await click("创建章节");
  await expect(page.locator(".title")).toHaveValue("第一章　归舟");
  await page.fill(".body", "山下的渡口起了雾。");
  await click("保存");
  await expect(btn("保存")).toBeDisabled();
  const novel_id = mcp("list_novels")[0].novel_id;
  const info = mcp("get_writing_tasks", { novel_id });
  const chapter = mcp("get_records", { novel_id, kind: "chapter" }).data
    .items[0];
  if (info.data.words !== 9) throw Error(JSON.stringify(info));
  const text =
    "山下的渡口起了雾。\n\n最后一班船离岸时，阿远在石阶上捡到了一封寄给自己的信。信纸还带着水汽，落款却是十年前的今天。";
  mcp("commit_chapter", {
    novel_id,
    base_rev: info.book_rev,
    expected_version: chapter.version,
    chapter_id: chapter.id,
    request_id: "via-mcp",
    title: chapter.title,
    body: text,
    summary: "阿远在渡口捡到一封旧信。",
  });
  await expect(page.locator(".body")).toHaveValue(text, { timeout: 8000 });
  await page.waitForTimeout(3900);
  await page.screenshot({ path: ".tools/editor.png" });
  await click("版本");
  await page.waitForSelector("ins");
  await click("恢复为新版本");
  await expect(page.locator(".body")).toHaveValue("山下的渡口起了雾。");
  await page.fill(".body", "这份手稿必须保留。");
  await page.reload();
  await page.waitForSelector(".book");
  await page.locator(".book").first().click();
  await expect(page.locator(".body")).toHaveValue("这份手稿必须保留。");
  const latest = mcp("get_records", { novel_id, id: chapter.id });
  mcp("commit_chapter", {
    novel_id,
    base_rev: latest.book_rev,
    expected_version: latest.data.version,
    chapter_id: chapter.id,
    request_id: "conflict",
    title: chapter.title,
    body: "外部来稿",
    summary: "新版本",
  });
  await page.waitForSelector(".columns", { timeout: 8000 });
  await expect(page.locator(".columns")).toContainText("这份手稿必须保留。");
  await expect(page.locator(".columns")).toContainText("外部来稿");
  await click("保留草稿继续编辑");
  await click("保存");
  await expect(btn("保存")).toBeDisabled();
  await expect(page.locator(".body")).toHaveValue("这份手稿必须保留。");
  await click("人物");
  await click("添加记录");
  await page.fill("#newtitle", "阿远");
  await click("创建人物");
  await expect(page.locator(".title")).toHaveValue("阿远");
  await page.fill(".body", "码头的船夫");
  await click("保存");
  await click("全书搜索");
  await page.fill("#query", "船夫");
  await page.locator("article button.primary").click();
  await page.waitForSelector(".hit");
  await page.keyboard.press("Escape");
  await click("备份与导出");
  await click("完整备份");
  await page.waitForSelector("article .record");
  await page.keyboard.press("Escape");
  await click("书架");
  await page.waitForSelector(".book");
  const deleteBook = btn("删除《山海之间》");
  await deleteBook.click();
  await click("取消");
  await expect(page.locator(".book")).toHaveCount(1);
  await deleteBook.click();
  await click("移入回收站");
  await expect(page.locator(".book")).toHaveCount(0);
  await click("回收站");
  await expect(btn("恢复《山海之间》")).toBeVisible();
  await page.screenshot({ path: ".tools/recycle.png" });
  await click("恢复《山海之间》");
  await expect(deleteBook).toBeVisible();
  await page.screenshot({ path: ".tools/restored.png" });
  await page.locator(".book").first().click();
  await expect(page.locator(".body")).toHaveValue("码头的船夫");
  console.log(
    "PASS shelf, book/chapters, MCP, external reload, rollback, characters, search, backup, cancel deletion, recycle and restore",
  );
} finally {
  await browser.close();
}
