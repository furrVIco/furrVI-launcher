import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const file = path.join(path.dirname(fileURLToPath(import.meta.url)), "../public/assets/furrvi-wordmark.svg");
let s = fs.readFileSync(file, "utf8");
s = s.replace(/\s*filter="url\(#viGlow\)"/g, "");
s = s.replace(/\s*<filter id="viGlow"[\s\S]*?<\/filter>/, "");
fs.writeFileSync(file, s);
console.log("stripped baked VI glow from", file);
