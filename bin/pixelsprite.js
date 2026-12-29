#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const https = require("node:https");
const os = require("node:os");
const path = require("node:path");

const pkg = require("../package.json");
const VERSION = pkg.version;
const REPO = "AeNzs/pixelsprite";
const MAX_REDIRECTS = 5;

const PLATFORM_ASSETS = {
  "win32-x64": "pixelsprite-win32-x64.exe",
  "linux-x64": "pixelsprite-linux-x64",
  "darwin-arm64": "pixelsprite-darwin-arm64",
  "darwin-x64": "pixelsprite-darwin-x64",
};

function getCachePath(assetName) {
  const base =
    process.platform === "win32"
      ? process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local")
      : process.env.XDG_CACHE_HOME || path.join(os.homedir(), ".cache");
  return path.join(base, "pixelsprite", `v${VERSION}`, assetName);
}

function downloadFile(url, destPath, redirectsLeft) {
  return new Promise((resolve, reject) => {
    const req = https.get(
      url,
      { headers: { "User-Agent": `pixelsprite-npm/${VERSION}` } },
      (res) => {
        const status = res.statusCode || 0;
        if (
          [301, 302, 303, 307, 308].includes(status) &&
          res.headers.location
        ) {
          res.resume();
          if (redirectsLeft <= 0) {
            reject(new Error(`Too many redirects while downloading ${url}`));
            return;
          }
          const nextUrl = new URL(res.headers.location, url).toString();
          resolve(downloadFile(nextUrl, destPath, redirectsLeft - 1));
          return;
        }
        if (status !== 200) {
          res.resume();
          reject(new Error(`HTTP ${status} downloading ${url}`));
          return;
        }

        fs.mkdirSync(path.dirname(destPath), { recursive: true });
        const tmpPath = `${destPath}.tmp.${process.pid}`;
        const out = fs.createWriteStream(tmpPath);

        res.on("error", (err) => {
          out.destroy();
          fs.rmSync(tmpPath, { force: true });
          reject(err);
        });
        out.on("error", (err) => {
          fs.rmSync(tmpPath, { force: true });
          reject(err);
        });
        out.on("finish", () => {
          out.close(() => {
            try {
              fs.renameSync(tmpPath, destPath);
              if (process.platform !== "win32") {
                fs.chmodSync(destPath, 0o755);
              }
              resolve(destPath);
            } catch (err) {
              fs.rmSync(tmpPath, { force: true });
              reject(err);
            }
          });
        });

        res.pipe(out);
      }
    );
    req.on("error", reject);
  });
}

async function resolveBinary() {
  const envBin = process.env.PIXELSPRITE_BIN;
  if (envBin && fs.existsSync(envBin)) {
    return envBin;
  }

  const localName =
    process.platform === "win32" ? "pixelsprite.exe" : "pixelsprite";
  const localRelease = path.join(__dirname, "..", "target", "release", localName);
  if (fs.existsSync(localRelease)) {
    return localRelease;
  }

  const key = `${process.platform}-${process.arch}`;
  const assetName = PLATFORM_ASSETS[key];
  if (!assetName) {
    throw new Error(
      `Unsupported platform/arch: ${key}. Install from source with:\n  cargo install --git https://github.com/${REPO} pixelsprite-cli`
    );
  }

  const cachePath = getCachePath(assetName);
  if (fs.existsSync(cachePath)) {
    return cachePath;
  }

  const url = `https://github.com/${REPO}/releases/download/v${VERSION}/${assetName}`;
  process.stderr.write(`Downloading pixelsprite v${VERSION} (${key})...\n`);
  try {
    return await downloadFile(url, cachePath, MAX_REDIRECTS);
  } catch (err) {
    throw new Error(
      `Failed to download prebuilt binary from ${url}: ${err.message}\n` +
        `Install from source instead:\n  cargo install --git https://github.com/${REPO} pixelsprite-cli`
    );
  }
}

async function main() {
  let binPath;
  try {
    binPath = await resolveBinary();
  } catch (err) {
    process.stderr.write(`pixelsprite: ${err.message}\n`);
    process.exit(1);
  }

  const result = spawnSync(binPath, process.argv.slice(2), {
    stdio: "inherit",
  });
  if (result.error) {
    process.stderr.write(
      `pixelsprite: failed to execute ${binPath}: ${result.error.message}\n`
    );
    process.exit(1);
  }
  process.exit(typeof result.status === "number" ? result.status : 1);
}

main();
