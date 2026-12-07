#!/usr/bin/env node
// Scans build output (dist/, the setup .exe, a source zip's folder...) for things that must never ship.
// usage: node scripts/check-secrets.mjs <file or folder>... ; exit code 1 when something is found.
// Public by design and NOT reported: the Supabase URL and its publishable / anon key.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const RULES = [
  ["Supabase secret key", /sb_secret_[A-Za-z0-9_-]{10,}/g],
  ["GitHub token", /\b(ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,}/g],
  ["private key", /-----BEGIN [A-Z ]*PRIVATE KEY-----/g],
  ["Postgres URL with a password", /postgres(ql)?:\/\/[^:\s"']+:[^@\s"']+@/g],
  ["Stripe secret key", /\b(sk|rk)_live_[A-Za-z0-9]{20,}/g],
];
// JWTs: only the ones whose role is service_role (the legacy anon key is a JWT too, and it is public)
const JWT = /eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}/g;

function serviceRole(jwt) {
  try {
    const p = JSON.parse(Buffer.from(jwt.split(".")[1], "base64url").toString("utf8"));
    return p.role === "service_role";
  } catch {
    return false;
  }
}

function* files(p) {
  const s = statSync(p);
  if (s.isFile()) return yield p;
  for (const name of readdirSync(p)) {
    if (name === "node_modules" || name === ".git" || name === "target") continue;
    yield* files(join(p, name));
  }
}

let found = 0;
const args = process.argv.slice(2);
if (!args.length) {
  console.error("usage: node scripts/check-secrets.mjs <file or folder>...");
  process.exit(2);
}
for (const root of args) {
  for (const f of files(root)) {
    // latin1 keeps every byte, so ASCII text inside binaries (the exe, compressed setups excepted) is searched too
    const text = readFileSync(f).toString("latin1");
    for (const [what, re] of RULES) {
      for (const m of text.matchAll(re)) {
        found++;
        console.log(`${f}: ${what}: ${m[0].slice(0, 12)}…`);
      }
    }
    for (const m of text.matchAll(JWT)) {
      if (serviceRole(m[0])) {
        found++;
        console.log(`${f}: Supabase service_role key: ${m[0].slice(0, 12)}…`);
      }
    }
  }
}
console.log(found ? `${found} secret(s) found: do not ship this.` : "no secrets found");
process.exit(found ? 1 : 0);
