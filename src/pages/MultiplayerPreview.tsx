// The sidebar's Multiplayer opens the squad page (MultiplayerSquad.tsx). Its Servers tab is ServersView; the old page
// (Multiplayer.tsx) is only reached from there by the Dev button (the local test server and bots, host PCs only).
import { useState } from "react";
import { ArrowLeft } from "lucide-react";
import { Multiplayer } from "@/pages/Multiplayer";
import { MultiplayerSquad } from "@/pages/MultiplayerSquad";
import { tr } from "@/lib/i18n";

export function MultiplayerPreview() {
  const [old, setOld] = useState(false);
  const openDev = () => {
    try {
      localStorage.setItem("furrvi.mp.tab", "dev");
    } catch {
      /* private mode */
    }
    setOld(true);
  };
  if (!old) return <MultiplayerSquad onOldPage={openDev} />;
  return (
    <div>
      <button
        type="button"
        onClick={() => setOld(false)}
        className="mb-3 inline-flex cursor-pointer items-center gap-2 rounded-full bg-white/[0.07] px-3.5 py-1.5 text-[13px] font-medium text-strong ring-1 ring-inset ring-white/[0.12] backdrop-blur-xl hover:bg-white/[0.12]"
      >
        <ArrowLeft className="size-4" aria-hidden /> {tr("Back to squads")}
      </button>
      <Multiplayer />
    </div>
  );
}
