import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";

const portableRoot = path.resolve(
  process.cwd(),
  "..",
  "..",
  "dist",
  "lawnlauncher-smoke-win64-portable"
);
const portableBinary = path.join(portableRoot, "lawnlauncher.exe");
const baselinePath = path.join(os.tmpdir(), "lawnlauncher-isolation-baseline.json");

function snapshotAppDataDirs() {
  const result = {};
  for (const envVar of ["APPDATA", "LOCALAPPDATA"]) {
    const base = process.env[envVar];
    const entries = {};
    if (base && fs.existsSync(base)) {
      for (const name of fs.readdirSync(base)) {
        try {
          const stat = fs.statSync(path.join(base, name));
          entries[name] = stat.mtimeMs;
        } catch {
          entries[name] = 0;
        }
      }
    }
    result[envVar] = entries;
  }
  return result;
}

let tauriDriver;

export const config = {
  hostname: "127.0.0.1",
  port: 4444,
  specs: ["./portable-isolation.spec.mjs"],
  maxInstances: 1,
  capabilities: [
    {
      maxInstances: 1,
      "tauri:options": {
        application: portableBinary
      }
    }
  ],
  reporters: ["spec"],
  framework: "mocha",
  mochaOpts: {
    ui: "bdd",
    timeout: 60000
  },
  onPrepare: () => {
    fs.writeFileSync(baselinePath, JSON.stringify(snapshotAppDataDirs(), null, 2));
    process.env.LAWNLAUNCHER_ISOLATION_BASELINE = baselinePath;
    const driverName = os.platform() === "win32" ? "tauri-driver.exe" : "tauri-driver";
    tauriDriver = spawn(driverName, [], { stdio: "inherit" });
  },
  onComplete: () => {
    if (tauriDriver) {
      tauriDriver.kill();
    }
    if (fs.existsSync(baselinePath)) {
      fs.rmSync(baselinePath, { force: true });
    }
  }
};
