import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";

const portableBinary = path.resolve(
  process.cwd(),
  "..",
  "..",
  "dist",
  "lawnlauncher-smoke-win64-portable",
  "lawnlauncher.exe"
);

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
    const driverName = os.platform() === "win32" ? "tauri-driver.exe" : "tauri-driver";
    tauriDriver = spawn(driverName, [], { stdio: "inherit" });
  },
  onComplete: () => {
    if (tauriDriver) {
      tauriDriver.kill();
    }
  }
};
