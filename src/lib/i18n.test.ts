// Every language file must stay line-for-line with keys.txt, and keep each string's {0}, {1}… placeholders.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (name: string) => readFileSync(`src/locales/${name}.txt`, "utf8").replace(/\r/g, "").replace(/\n$/, "").split("\n");
const placeholders = (s: string) => [...s.matchAll(/\{\d+\}/g)].map((m) => m[0]).sort().join("");
const keys = read("keys");

describe("translations", () => {
  it("has no duplicate keys", () => {
    expect(new Set(keys).size).toBe(keys.length);
  });
  for (const lang of ["fr", "es", "pt-BR", "ar", "ckb", "de", "lb", "it", "ru"]) {
    it(`${lang} has one line per key and keeps the placeholders`, () => {
      const lines = read(lang);
      expect(lines.length).toBe(keys.length);
      const broken = keys.filter((k, i) => placeholders(k) !== placeholders(lines[i] ?? "")).map((k, i) => `${i + 1}: ${k}`);
      expect(broken).toEqual([]);
      expect(lines.filter((l) => !l.trim()).length).toBe(0);
    });
  }
});
