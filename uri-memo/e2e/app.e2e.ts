import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { afterAll, afterEach, beforeAll, describe, expect, it } from "vitest";
import { launch, resetData, startDriver, stopDriver, setLanguage, type App } from "./driver";

/** Wait longer than the editor's save debounce (500 ms) and the document batch (200 ms) */
const SAVE_WAIT_MS = 1500;

let app: App | null = null;

beforeAll(async () => {
  resetData();
  await startDriver();
});

/** Screenshots of failed tests (uploaded by CI) */
const SHOTS = new URL("../e2e-screenshots/", import.meta.url);

afterEach(async (ctx) => {
  if (app && ctx.task.result?.state === "fail") {
    mkdirSync(SHOTS, { recursive: true });
    const name = ctx.task.name.replace(/\W+/g, "-");
    await app.saveScreenshot(fileURLToPath(new URL(`${name}.png`, SHOTS))).catch(() => {});
  }
  await app?.deleteSession();
  app = null;
});

afterAll(() => {
  stopDriver();
  resetData();
});

async function open() {
  app = await launch();
  await setLanguage(app, "ko");
  return app;
}

/** Read from the DOM: WebKitWebDriver's getText returns "" for these elements */
async function titles(a: App) {
  return a.execute(() =>
    [...document.querySelectorAll(".note-card-title")].map((e) => e.textContent ?? ""),
  );
}

async function editorText(a: App) {
  return a.execute(() => document.querySelector(".note-editor-content")?.textContent ?? "");
}

async function newNote(a: App, text: string) {
  await a.$(".new-btn").click();
  const editor = a.$(".note-editor-content");
  await editor.waitForExist();
  await editor.click();
  await editor.addValue(text);
  // WebKitWebDriver may not deliver send-keys to contenteditable: insert through the browser's
  // editing command instead, which ProseMirror handles like typing
  if (!(await editorText(a)).includes(text)) {
    await a.execute((t) => document.execCommand("insertText", false, t), text);
  }
  await a.pause(SAVE_WAIT_MS);
}

describe("Urinote desktop app", () => {
  it("keeps a new note after restarting the app", async () => {
    let a = await open();
    await newNote(a, "Groceries");
    await a.waitUntil(async () => (await titles(a)).includes("Groceries"));

    await a.deleteSession();
    a = app = await launch();
    await a.$(".note-card").waitForExist({ timeout: 10_000 });
    await a.waitUntil(async () => (await titles(a)).includes("Groceries"));
  });

  it("searches, trashes and restores notes", async () => {
    const a = await open();
    await newNote(a, "Meeting notes");

    await a.$("input.search").setValue("Groc");
    await a.waitUntil(async () => (await titles(a)).join() === "Groceries");

    // clear like a user does (WebDriver clear doesn't fire React's input event)
    await a.$("input.search").click();
    await a.keys(["Control", "a"]);
    await a.keys("Backspace");
    await a.waitUntil(async () => (await titles(a)).length === 2);
    // the newest note is selected → move it to the trash
    await a.$('button[aria-label="휴지통으로 이동"]').click();
    await a.waitUntil(async () => (await titles(a)).join() === "Groceries");

    const tabs = await a.$$(".view-tab");
    await tabs[2].click(); // trash
    await a.waitUntil(async () => (await titles(a)).join() === "Meeting notes");
    await a.$(".note-card").click();
    await a.$("button=복원").click();
    await tabs[0].click(); // all
    await a.waitUntil(async () => (await titles(a)).length === 2);
  });

  it("creates a folder and files new notes into it", async () => {
    const a = await open();
    await a.$(".folder-chip.add").click();
    await a.$('input[name="name"]').setValue("Work");
    await a.keys("Enter");
    await a
      .$(
        "//button[contains(@class, 'folder-chip') and contains(@class, 'active') and text()='Work']",
      )
      .waitForExist();

    await newNote(a, "Quarterly goals");
    await a.waitUntil(async () => (await titles(a)).join() === "Quarterly goals");

    await a.$("//button[contains(@class, 'folder-chip') and text()='모든 폴더']").click();
    await a.waitUntil(async () => (await titles(a)).length === 3);
  });

  it("switches the UI to English from settings", async () => {
    const a = await open();
    await a.$('button[aria-label="설정"]').click();
    await a.$('input[name="language"][value="en"]').parentElement().click();
    await a.$('button[aria-label="Settings"]').waitForExist();
    expect(await a.$("input.search").getAttribute("placeholder")).toMatch(/^Search notes/);
  });

  it("opens a note as a sticky window and syncs edits back to the list", async () => {
    const a = await open();
    await a.$("//span[contains(@class, 'note-card-title') and text()='Groceries']").click();
    const hub = await a.getWindowHandle();
    await a.$('button[aria-label="바탕화면에 붙이기"]').click();
    await a.waitUntil(async () => (await a.getWindowHandles()).length === 2, { timeout: 15_000 });

    const sticky = (await a.getWindowHandles()).find((h) => h !== hub)!;
    await a.switchToWindow(sticky);
    const editor = a.$(".note-editor-content");
    await editor.waitForExist({ timeout: 15_000 });
    await editor.click();
    await a.keys(["Control", "Home"]);
    await a.keys("Weekly ");
    // same WebKitWebDriver fallback as in newNote: insert at the start of the first line
    if (!(await editorText(a)).includes("Weekly")) {
      await a.execute(() => {
        const first = document.querySelector(".note-editor-content")!.firstElementChild!;
        const range = document.createRange();
        range.setStart(first, 0);
        range.collapse(true);
        getSelection()!.removeAllRanges();
        getSelection()!.addRange(range);
        document.execCommand("insertText", false, "Weekly ");
      });
    }
    await a.pause(SAVE_WAIT_MS);

    await a.switchToWindow(hub);
    await a.waitUntil(async () => (await titles(a)).includes("Weekly Groceries"), {
      timeout: 10_000,
    });
  });
});
