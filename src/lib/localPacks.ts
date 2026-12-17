// What the Mods page shows for a .fvpack imported from this PC: its card in the row and its facts in the detail.
// Pure (no hooks), so the node test environment can check it (vite.config.ts:13).
import { CarFront, PartyPopper, Puzzle, Shirt, Store, type LucideIcon } from "lucide-react";
import { CATEGORIES, formatSize } from "@/lib/marketplace";
import type { CardInfo } from "@/lib/mods";
import { tr } from "@/lib/i18n";
import type { Download, LocalPack } from "@/stores/marketplace";

const KIND_ICON: Record<string, LucideIcon> = { vehicles: CarFront, clothing: Shirt, emotes: PartyPopper, mods: Puzzle };

/** A pack's kind as people read it: the Marketplace's category when it is one, else the launcher's "game"/"mod". */
function kindLabel(kind: string): string {
  return CATEGORIES.find((c) => c.id === kind)?.label ?? (kind === "mod" ? "Mods" : kind === "game" ? "Pack" : kind);
}

/** A local pack's card: the Marketplace items' shape, flagged local (the badge), with no cover art. */
export type LocalCard = CardInfo & { local: true };

export function localCard(l: LocalPack, d?: Download): LocalCard {
  return {
    id: `market-${l.id}`,
    name: l.name,
    kind: kindLabel(l.kind),
    description: d && d.state !== "installed" ? tr("Importing…") : tr("Imported from your computer"),
    icon: KIND_ICON[l.kind] ?? Store,
    tones: ["#1a1620", "#09080c", "255 255 255"],
    local: true,
  };
}

/** A local pack's detail facts: the version (the installed one once it is), the size, the pack's hash and its source. */
export function localFacts(l: LocalPack, d?: Download): [string, string][] {
  return [
    [tr("Version"), d?.state === "installed" ? d.version : l.version],
    [tr("Size"), l.size > 0 ? formatSize(l.size) : "—"],
    [tr("SHA-256"), l.sha256 ? `${l.sha256.slice(0, 12)}…` : "—"],
    [tr("Source"), tr("Local file")],
  ];
}
