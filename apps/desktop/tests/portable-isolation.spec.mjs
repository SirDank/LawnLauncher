import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const FORBIDDEN_PATTERNS = ["lawnlauncher", "io.github.sirdank.lawnlauncher", "ebwebview"];

function matchesForbiddenPattern(name) {
  const lower = name.toLowerCase();
  return FORBIDDEN_PATTERNS.some((pattern) => lower.includes(pattern));
}

describe("LawnLauncher Portable Isolation Smoke Test", () => {
  it("renders the Fluent 2 UI and writes zero files to %APPDATA% or %LOCALAPPDATA%", async () => {
    await browser.waitUntil(async () => (await browser.getTitle()) === "LawnLauncher", {
      timeout: 15000,
      interval: 200,
      timeoutMsg: "Expected WebView2 document title to become 'LawnLauncher'"
    });
    assert.equal(await browser.getTitle(), "LawnLauncher");

    const portableRoot = path.resolve(
      process.cwd(),
      "..",
      "..",
      "dist",
      "lawnlauncher-smoke-win64-portable"
    );
    const webviewDir = path.join(portableRoot, "data", "webview");
    assert.equal(
      fs.existsSync(webviewDir),
      true,
      `Expected isolated WebView2 directory at ${webviewDir}`
    );

    const baselinePath =
      process.env.LAWNLAUNCHER_ISOLATION_BASELINE ||
      path.join(os.tmpdir(), "lawnlauncher-isolation-baseline.json");
    const baseline = fs.existsSync(baselinePath)
      ? JSON.parse(fs.readFileSync(baselinePath, "utf8"))
      : {};

    for (const envVar of ["APPDATA", "LOCALAPPDATA"]) {
      const base = process.env[envVar];
      if (!base || !fs.existsSync(base)) continue;

      const beforeEntries = baseline[envVar] ?? {};
      const afterEntries = fs.readdirSync(base);
      const leaked = [];

      for (const name of afterEntries) {
        if (!matchesForbiddenPattern(name)) continue;

        let mtimeMs;
        try {
          mtimeMs = fs.statSync(path.join(base, name)).mtimeMs;
        } catch {
          mtimeMs = 0;
        }

        const existedBefore = Object.prototype.hasOwnProperty.call(beforeEntries, name);
        const modifiedAfterLaunch = !existedBefore || mtimeMs > (beforeEntries[name] ?? 0);
        const lower = name.toLowerCase();
        const isAppIdentifier =
          lower.includes("lawnlauncher") || lower.includes("io.github.sirdank.lawnlauncher");

        if (modifiedAfterLaunch || isAppIdentifier) {
          leaked.push(existedBefore ? `${name} (modified)` : `${name} (created)`);
        }
      }

      assert.deepEqual(
        leaked,
        [],
        `Forbidden portable isolation leak in %${envVar}%: ${leaked.join(", ")}`
      );
    }
  });
});
