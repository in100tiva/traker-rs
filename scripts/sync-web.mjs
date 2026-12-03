import { cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
import path from "node:path";

const root = process.cwd();
const distDir = path.join(root, "dist");
const publicAssets = path.join(root, "public", "assets");
const distAssets = path.join(distDir, "assets");
const distIndex = path.join(distDir, "index.html");
const viewTarget = path.join(root, "resources", "views", "app.html");

if (!existsSync(distIndex)) {
  throw new Error("dist/index.html not found; run vite build first.");
}

rmSync(publicAssets, { recursive: true, force: true });
if (existsSync(distAssets)) {
  mkdirSync(publicAssets, { recursive: true });
  cpSync(distAssets, publicAssets, { recursive: true });
}

mkdirSync(path.dirname(viewTarget), { recursive: true });
cpSync(distIndex, viewTarget);
