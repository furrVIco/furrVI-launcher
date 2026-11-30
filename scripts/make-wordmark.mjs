import opentype from "opentype.js";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.dirname(fileURLToPath(import.meta.url));
const bold = opentype.parse(fs.readFileSync(path.join(root, "fonts/Montserrat-ExtraBold.ttf")).buffer);
const italic = opentype.parse(fs.readFileSync(path.join(root, "fonts/Montserrat-ExtraBoldItalic.ttf")).buffer);

// Target display ~310×72 → aspect ≈ 4.306. Nudge tracking/size until cropped box is close.
const size = 64;
const tracking = -2.2; // em-ish px pull between Furr and VI

function pathFor(font, text, x, y, fontSize) {
  return font.getPath(text, x, y, fontSize);
}

const furrProbe = pathFor(bold, "Furr", 0, 0, size);
const furrBox = furrProbe.getBoundingBox();
const viStartX = furrBox.x2 + tracking;
const viProbe = pathFor(italic, "VI", viStartX, 0, size);
const viBox = viProbe.getBoundingBox();

const padX = 1;
const padY = 2;
const minX = Math.min(furrBox.x1, viBox.x1) - padX;
const maxX = Math.max(furrBox.x2, viBox.x2) + padX;
const minY = Math.min(furrBox.y1, viBox.y1) - padY;
const maxY = Math.max(furrBox.y2, viBox.y2) + padY;
const w = maxX - minX;
const h = maxY - minY;

const furrD = pathFor(bold, "Furr", -minX, -minY, size).toPathData(2);
const viD = pathFor(italic, "VI", viStartX - minX, -minY, size).toPathData(2);

const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w.toFixed(2)} ${h.toFixed(2)}" role="img" aria-labelledby="title">
  <title id="title">FurrVI</title>
  <defs>
    <linearGradient id="viGradient" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#F3E8FF"/>
      <stop offset="0.4" stop-color="#D8B4FE"/>
      <stop offset="1" stop-color="#A66BFF"/>
    </linearGradient>
    <filter id="viGlow" x="-40%" y="-50%" width="180%" height="200%" color-interpolation-filters="sRGB">
      <feGaussianBlur in="SourceGraphic" stdDeviation="2.8" result="blur"/>
      <feColorMatrix in="blur" type="matrix" values="0.78 0 0 0 0.32  0 0.42 0 0 0.12  0 0 1 0 0.55  0 0 0 0.88 0" result="tint"/>
      <feMerge>
        <feMergeNode in="tint"/>
        <feMergeNode in="tint"/>
        <feMergeNode in="SourceGraphic"/>
      </feMerge>
    </filter>
  </defs>
  <path d="${furrD}" fill="#FFFFFF"/>
  <path d="${viD}" fill="url(#viGradient)" filter="url(#viGlow)"/>
</svg>
`;

const out = path.join(root, "../public/assets/furrvi-wordmark.svg");
fs.writeFileSync(out, svg);
const at310h = (310 * h) / w;
console.log(JSON.stringify({ w: +w.toFixed(2), h: +h.toFixed(2), aspect: +(w / h).toFixed(3), heightAt310: +at310h.toFixed(1) }, null, 2));
