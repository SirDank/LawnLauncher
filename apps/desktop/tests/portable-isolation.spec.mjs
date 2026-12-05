import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

describe("LawnLauncher Portable Isolation Smoke Test", () => {
  it("renders the Fluent 2 UI and writes zero files to %APPDATA% or %LOCALAPPDATA%", async () => {
    const title = await browser.getTitle();
    assert.equal(title, "LawnLauncher");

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

    for (const envVar of ["APPDATA", "LOCALAPPDATA"]) {
      const base = process.env[envVar];
      if (!base || !fs.existsSync(base)) continue;
      const entries = fs.readdirSync(base);
      const leaked = entries.filter((name) =>
        name.toLowerCase().includes("lawnlauncher")
      );
      assert.deepEqual(
        leaked,
        [],
        `Forbidden portable isolation leak in %${envVar}%: ${leaked.join(", ")}`
      );
    }
  });
});
