// What the Mods page draws for a .fvpack imported from this PC (docs/coordination-1.0.80/03-local-fvpack-frontend.md).
import { describe, expect, it } from "vitest";
import { CarFront, Puzzle, Store } from "lucide-react";
import { localCard, localFacts } from "./localPacks";
import type { LocalPack } from "@/stores/marketplace";

const pack: LocalPack = {
  id: "honda-civic-coupe-94",
  name: "Honda Civic Coupe",
  version: "1.2",
  kind: "vehicles",
  sha256: "abcdef1234567890abcdef",
  size: 12.5,
};

describe("local packs", () => {
  it("draws a local card with no cover art, flagged for the Local badge", () => {
    const card = localCard(pack);
    expect(card.id).toBe("market-honda-civic-coupe-94");
    expect(card.name).toBe("Honda Civic Coupe");
    expect(card.kind).toBe("Vehicles");
    expect(card.icon).toBe(CarFront);
    expect(card.art).toBeUndefined();
    expect(card.local).toBe(true);
    expect(card.description).toBe("Imported from your computer");
    expect(card.tones).toEqual(["#1a1620", "#09080c", "255 255 255"]);
  });

  it("shows an import in progress on the card", () => {
    expect(localCard(pack, { state: "installing", progress: 0.4 }).description).toBe("Importing…");
    expect(localCard(pack, { state: "installed", version: "1.2" }).description).toBe("Imported from your computer");
  });

  it("kinds a pack by its category, or by what the launcher's record says", () => {
    expect(localCard({ ...pack, kind: "mod" }).kind).toBe("Mods");
    expect(localCard({ ...pack, kind: "mod" }).icon).toBe(Store);
    expect(localCard({ ...pack, kind: "mods" }).icon).toBe(Puzzle);
    expect(localCard({ ...pack, kind: "game" }).kind).toBe("Pack");
  });

  it("lists the version (the installed one), size, 12-char hash and source", () => {
    expect(localFacts(pack)).toEqual([
      ["Version", "1.2"],
      ["Size", "13 MB"],
      ["SHA-256", "abcdef123456…"],
      ["Source", "Local file"],
    ]);
    expect(localFacts(pack, { state: "installed", version: "1.3" })).toContainEqual(["Version", "1.3"]);
  });

  it("shows a dash for a pack the record has no size or hash for", () => {
    const facts = localFacts({ ...pack, sha256: "", size: 0 });
    expect(facts).toContainEqual(["Size", "—"]);
    expect(facts).toContainEqual(["SHA-256", "—"]);
  });
});
