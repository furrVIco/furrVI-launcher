import opentype from "opentype.js";
import sharp from "sharp";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const fonts = path.join(path.dirname(fileURLToPath(import.meta.url)), "fonts");
const italic = opentype.parse(fs.readFileSync(path.join(fonts, "Montserrat-ExtraBoldItalic.ttf")).buffer);
const bold = opentype.parse(fs.readFileSync(path.join(fonts, "Montserrat-ExtraBold.ttf")).buffer);

function tightPaths(font, text, size) {
  const probe = font.getPath(text, 0, 0, size);
  const box = probe.getBoundingBox();
  const pad = 2;
  const minX = box.x1 - pad;
  const minY = box.y1 - pad;
  const w = box.x2 - box.x1 + pad * 2;
  const h = box.y2 - box.y1 + pad * 2;
  const d = font.getPath(text, -minX, -minY, size).toPathData(2);
  return { d, w, h };
}

// ---- App icon (1024) -------------------------------------------------------
const vi = tightPaths(italic, "VI", 420);
// Center VI in 1024 canvas with room for glow
const iconSvg = `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#171027"/>
      <stop offset="1" stop-color="#05050D"/>
    </linearGradient>
    <linearGradient id="viFill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#F3E8FF"/>
      <stop offset="0.45" stop-color="#D8B4FE"/>
      <stop offset="1" stop-color="#A66BFF"/>
    </linearGradient>
    <filter id="glow" x="-60%" y="-60%" width="220%" height="220%" color-interpolation-filters="sRGB">
      <feGaussianBlur in="SourceGraphic" stdDeviation="28" result="b"/>
      <feColorMatrix in="b" type="matrix" values="0.7 0 0 0 0.35  0 0.35 0 0 0.1  0 0 1 0 0.55  0 0 0 0.9 0" result="t"/>
      <feMerge>
        <feMergeNode in="t"/>
        <feMergeNode in="t"/>
        <feMergeNode in="SourceGraphic"/>
      </feMerge>
    </filter>
  </defs>
  <rect x="48" y="48" width="928" height="928" rx="220" fill="url(#bg)"/>
  <rect x="48" y="48" width="928" height="928" rx="220" fill="none" stroke="#8D52E8" stroke-width="18"/>
  <g transform="translate(${(1024 - vi.w) / 2} ${(1024 - vi.h) / 2 + 18})" filter="url(#glow)">
    <path d="${vi.d}" fill="url(#viFill)"/>
  </g>
</svg>`;

const iconSvgPath = path.join(root, "public/assets/furrvi-app-icon.svg");
const iconPngPath = path.join(root, "app-icon-1024.png");
fs.writeFileSync(iconSvgPath, iconSvg);

// Also write 512 logo for public/resources
const logo512 = iconSvg.replace('width="1024" height="1024" viewBox="0 0 1024 1024"', 'width="512" height="512" viewBox="0 0 1024 1024"');
fs.writeFileSync(path.join(root, "public/logo.svg"), logo512);
fs.writeFileSync(path.join(root, "resources/logo.svg"), logo512);

await sharp(Buffer.from(iconSvg)).png().toFile(iconPngPath);
console.log("wrote", iconPngPath);

// ---- Transparent wordmark PNG ---------------------------------------------
const furr = tightPaths(bold, "Furr", 180);
const tracking = -6;
const viMark = tightPaths(italic, "VI", 180);
const gap = tracking;
const totalW = furr.w + gap + viMark.w;
const totalH = Math.max(furr.h, viMark.h);
const padX = 40;
const padY = 48;
const canvasW = totalW + padX * 2;
const canvasH = totalH + padY * 2;

const wordSvg = `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="${canvasW}" height="${canvasH}" viewBox="0 0 ${canvasW} ${canvasH}">
  <defs>
    <linearGradient id="viGradient" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#F3E8FF"/>
      <stop offset="0.4" stop-color="#D8B4FE"/>
      <stop offset="1" stop-color="#A66BFF"/>
    </linearGradient>
    <filter id="viGlow" x="-50%" y="-60%" width="200%" height="220%" color-interpolation-filters="sRGB">
      <feGaussianBlur in="SourceGraphic" stdDeviation="8" result="blur"/>
      <feColorMatrix in="blur" type="matrix" values="0.75 0 0 0 0.32  0 0.4 0 0 0.12  0 0 1 0 0.55  0 0 0 0.85 0" result="tint"/>
      <feMerge>
        <feMergeNode in="tint"/>
        <feMergeNode in="tint"/>
        <feMergeNode in="SourceGraphic"/>
      </feMerge>
    </filter>
  </defs>
  <g transform="translate(${padX} ${padY + (totalH - furr.h) / 2})">
    <path d="${furr.d}" fill="#FFFFFF"/>
  </g>
  <g transform="translate(${padX + furr.w + gap} ${padY + (totalH - viMark.h) / 2})" filter="url(#viGlow)">
    <path d="${viMark.d}" fill="url(#viGradient)"/>
  </g>
</svg>`;

const outDir = path.join("C:/Users/dev/Downloads", "FurrVI-exports");
fs.mkdirSync(outDir, { recursive: true });
const wordPng = path.join(outDir, "FurrVI-wordmark-transparent.png");
const wordSvgOut = path.join(outDir, "FurrVI-wordmark-transparent.svg");
fs.writeFileSync(wordSvgOut, wordSvg);
await sharp(Buffer.from(wordSvg)).png().toFile(wordPng);

// Also a larger 2x export
const wordPng2x = path.join(outDir, "FurrVI-wordmark-transparent@2x.png");
await sharp(Buffer.from(wordSvg)).resize(Math.round(canvasW * 2), Math.round(canvasH * 2)).png().toFile(wordPng2x);

console.log(JSON.stringify({ iconPngPath, wordPng, wordPng2x, wordSvgOut, canvasW, canvasH }, null, 2));
