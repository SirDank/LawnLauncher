import fs from "node:fs";
import net from "node:net";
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
const webviewDir = path.join(portableRoot, "data", "webview");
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

function waitForPort(port, host = "127.0.0.1", timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  return new Promise((resolve, reject) => {
    const attempt = () => {
      const socket = net.createConnection({ port, host });
      socket.once("connect", () => {
        socket.destroy();
        resolve();
      });
      socket.once("error", () => {
        socket.destroy();
        if (Date.now() >= deadline) {
          reject(new Error(`Timed out waiting for tauri-driver on ${host}:${port}`));
        } else {
          setTimeout(attempt, 150);
        }
      });
    };
    attempt();
  });
}

let tauriDriver;
let driverClosing = false;

export const config = {
  hostname: "127.0.0.1",
  port: 4444,
  specs: ["./portable-isolation.spec.mjs"],
  maxInstances: 1,
  capabilities: [
    {
      maxInstances: 1,
      "tauri:options": {
        application: portableBinary,
        webviewOptions: {
          userDataFolder: webviewDir
        }
      }
    }
  ],
  reporters: ["spec"],
  framework: "mocha",
  mochaOpts: {
    ui: "bdd",
    timeout: 60000
  },
  onPrepare: async () => {
    fs.writeFileSync(baselinePath, JSON.stringify(snapshotAppDataDirs(), null, 2));
    process.env.LAWNLAUNCHER_ISOLATION_BASELINE = baselinePath;
    const driverName = os.platform() === "win32" ? "tauri-driver.exe" : "tauri-driver";
    tauriDriver = spawn(driverName, [], { stdio: "inherit" });
    tauriDriver.once("error", (err) => {
      console.error("tauri-driver failed to start:", err);
      process.exit(1);
    });
    tauriDriver.once("exit", (code) => {
      if (!driverClosing) {
        console.error("tauri-driver exited unexpectedly with code:", code);
      }
    });
    await waitForPort(4444);
  },
  onComplete: () => {
    driverClosing = true;
    if (tauriDriver) {
      tauriDriver.kill();
    }
    if (fs.existsSync(baselinePath)) {
      fs.rmSync(baselinePath, { force: true });
    }
  }
};
