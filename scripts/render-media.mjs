#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");
const SRC_DIR = path.join(ROOT, "docs", "screenshots");
const OUT_DIR = path.join(ROOT, "docs", "media");

const BROWSER_CANDIDATES = [
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
];

function findBrowser() {
  for (const p of BROWSER_CANDIDATES) {
    if (fs.existsSync(p)) return p;
  }
  throw new Error("Could not find Chrome or Edge executable for headless rendering.");
}

function dataUrl(filePath, mime) {
  const buf = fs.readFileSync(filePath);
  return `data:${mime};base64,${buf.toString("base64")}`;
}

function loadFontsCss() {
  const interDir = path.join(ROOT, "node_modules", "@fontsource", "inter", "files");
  const entries = [
    { family: "Inter", weight: 400, file: path.join(interDir, "inter-latin-400-normal.woff2") },
    { family: "Inter", weight: 600, file: path.join(interDir, "inter-latin-600-normal.woff2") },
    { family: "Inter", weight: 700, file: path.join(interDir, "inter-latin-700-normal.woff2") },
    { family: "Inter", weight: 800, file: path.join(interDir, "inter-latin-800-normal.woff2") },
  ];
  return entries
    .map(
      ({ family, weight, file }) =>
        `@font-face { font-family: '${family}'; font-style: normal; font-weight: ${weight}; src: url('${dataUrl(file, "font/woff2")}') format('woff2'); }`
    )
    .join("\n");
}

function logoSvg(size, fg = "#ededef", accent = "#f0ad46") {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="${size}" height="${size}">
    <path d="M128 36 A92 92 0 1 1 36 128" fill="none" stroke="${accent}" stroke-width="34" stroke-linecap="butt"/>
    <path d="M52 72 A92 92 0 0 1 102 40" fill="none" stroke="${fg}" stroke-width="34" stroke-linecap="butt"/>
    <circle cx="128" cy="128" r="24" fill="${fg}"/>
  </svg>`;
}

function cropWindowPng(srcPath, destPath) {
  // Strip the 37px Windows title bar and 1px right border artifact.
  const py = `
from PIL import Image
im = Image.open(${JSON.stringify(srcPath)}).convert("RGB")
w, h = im.size
crop = im.crop((0, 37, w - 1, h))
crop.save(${JSON.stringify(destPath)}, optimize=True)
`;
  execFileSync("python", ["-c", py], { stdio: "inherit" });
}

function pageShell(w, h, fontsCss, bodyCss, bodyHtml) {
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<style>
${fontsCss}
* { box-sizing: border-box; margin: 0; padding: 0; }
html, body {
  width: ${w}px;
  height: ${h}px;
  overflow: hidden;
  font-family: 'Inter', 'Segoe UI', system-ui, sans-serif;
  background: #0e0e11;
  color: #f3f3f5;
  -webkit-font-smoothing: antialiased;
}
${bodyCss}
</style>
</head>
<body>
${bodyHtml}
</body>
</html>`;
}

function renderHtml(browser, tmpDir, name, html, width, height, outPath) {
  const htmlPath = path.join(tmpDir, `${name}.html`);
  fs.writeFileSync(htmlPath, html, "utf8");
  const args = [
    "--headless=new",
    "--disable-gpu",
    "--disable-extensions",
    "--no-first-run",
    "--no-default-browser-check",
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    `--window-size=${width},${height}`,
    `--screenshot=${outPath}`,
    pathToFileURL(htmlPath).href,
  ];
  execFileSync(browser, args, { stdio: "pipe" });
  const stat = fs.statSync(outPath);
  console.log(`rendered ${path.relative(ROOT, outPath)} (${width}x${height}, ${Math.round(stat.size / 1024)} KB)`);
}

function main() {
  const browser = findBrowser();
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "tf2vm-media-"));

  try {
    const fontsCss = loadFontsCss();

    const cropped = {};
    for (const file of [
      "01-studio-editor.png",
      "02-hud-skybox.png",
      "03-build-modal.png",
      "04-pro-inspector.png",
    ]) {
      const dest = path.join(tmpDir, `crop-${file}`);
      cropWindowPng(path.join(SRC_DIR, file), dest);
      cropped[file] = dataUrl(dest, "image/png");
    }

    // 1. Square avatar (512x512)
    const avatarHtml = pageShell(
      512,
      512,
      fontsCss,
      `
      .stage {
        width: 512px;
        height: 512px;
        display: flex;
        align-items: center;
        justify-content: center;
        background: #141418;
      }
      `,
      `<div class="stage">${logoSvg(296, "#f2f2f5", "#f0ad46")}</div>`
    );
    renderHtml(browser, tmpDir, "avatar-512", avatarHtml, 512, 512, path.join(OUT_DIR, "avatar-512.png"));

    // 2. GitHub social preview (1280x640, exact 2:1)
    const socialHtml = pageShell(
      1280,
      640,
      fontsCss,
      `
      .stage {
        position: relative;
        width: 1280px;
        height: 640px;
        background: #111114;
        overflow: hidden;
      }
      .left {
        position: absolute;
        left: 64px;
        top: 0;
        bottom: 0;
        width: 450px;
        display: flex;
        flex-direction: column;
        justify-content: center;
        gap: 20px;
      }
      .logo { display: flex; align-items: center; gap: 14px; }
      h1 {
        font-size: 56px;
        font-weight: 800;
        letter-spacing: -0.035em;
        line-height: 0.98;
        color: #f3f3f5;
      }
      h1 span { color: #f0ad46; display: block; }
      p {
        font-size: 20px;
        font-weight: 400;
        line-height: 1.45;
        color: #a1a1ad;
        max-width: 390px;
      }
      .meta {
        font-size: 14px;
        font-weight: 600;
        color: #777784;
      }
      .window {
        position: absolute;
        left: 548px;
        top: 64px;
        width: 856px;
        height: 513px;
        border-radius: 10px;
        overflow: hidden;
        border: 1px solid rgba(255, 255, 255, 0.13);
        box-shadow: 0 24px 64px rgba(0, 0, 0, 0.58);
        background: #161618;
      }
      .window img {
        width: 100%;
        height: 100%;
        display: block;
      }
      `,
      `
      <div class="stage">
        <div class="left">
          <div class="logo">${logoSvg(48, "#f2f2f5", "#f0ad46")}</div>
          <h1><span>TF2</span>Viewmodel<br/>Studio</h1>
          <p>3D viewmodel editor and VPK builder for Team Fortress 2.</p>
          <div class="meta">Windows &middot; MIT &middot; github.com/npchc/tf2-viewmodel-studio</div>
        </div>
        <div class="window">
          <img src="${cropped["01-studio-editor.png"]}" alt="" />
        </div>
      </div>
      `
    );
    renderHtml(
      browser,
      tmpDir,
      "github-social-preview",
      socialHtml,
      1280,
      640,
      path.join(OUT_DIR, "github-social-preview.png")
    );

    // 3. Minimalist framed screenshots (native 1437x861 + 28px matte border, no headers/copy)
    const frames = [
      { out: "01-editor.png", src: "01-studio-editor.png" },
      { out: "02-hud-preview.png", src: "02-hud-skybox.png" },
      { out: "03-build-vpk.png", src: "03-build-modal.png" },
      { out: "04-pro-mode.png", src: "04-pro-inspector.png" },
    ];

    const W = 1437 + 56; // 1493
    const H = 861 + 56; // 917

    for (const f of frames) {
      const html = pageShell(
        W,
        H,
        fontsCss,
        `
        .stage {
          width: ${W}px;
          height: ${H}px;
          display: flex;
          align-items: center;
          justify-content: center;
          background: #121215;
        }
        .window {
          width: 1437px;
          height: 861px;
          border-radius: 10px;
          overflow: hidden;
          border: 1px solid rgba(255, 255, 255, 0.12);
          box-shadow: 0 18px 48px rgba(0, 0, 0, 0.55);
          background: #161618;
        }
        .window img {
          width: 100%;
          height: 100%;
          display: block;
        }
        `,
        `<div class="stage"><div class="window"><img src="${cropped[f.src]}" alt="" /></div></div>`
      );
      renderHtml(browser, tmpDir, f.out.replace(/\.png$/, ""), html, W, H, path.join(OUT_DIR, f.out));
    }
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

main();
