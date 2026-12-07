import { useState } from "react";
import { FileText, LogOut } from "lucide-react";
import { Button } from "@/components/ui/button";
import { KV, Panel } from "@/components/ui/primitives";
import { LegalDialog } from "@/pages/Auth";
import { useAuth } from "@/stores/auth";
import type { LegalDoc } from "@/lib/legal";
import { tr } from "@/lib/i18n";

/** Settings → Account: who is signed in, the documents they accepted, and signing out of this computer. */
export function AccountPanel() {
  const session = useAuth((s) => s.session);
  const signOut = useAuth((s) => s.signOut);
  const [busy, setBusy] = useState(false);
  const [doc, setDoc] = useState<LegalDoc | null>(null);
  const user = session?.user;
  const meta = (user?.user_metadata ?? {}) as Record<string, string | undefined>;
  const accepted = meta.terms_accepted_at ? new Date(meta.terms_accepted_at).toLocaleDateString() : "?";
  return (
    <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
      <Panel>
        <KV k="Username" v={meta.username ?? "?"} />
        <KV k="Email" v={<span className="selectable">{user?.email ?? "?"}</span>} />
        <KV k="Terms accepted" v={`${accepted} (${meta.terms_version ?? "?"})`} />
        <div className="mt-4">
          <Button
            variant="danger"
            size="sm"
            loading={busy}
            onClick={async () => {
              setBusy(true);
              try {
                await signOut();
              } finally {
                setBusy(false);
              }
            }}
          >
            <LogOut className="h-3.5 w-3.5" /> {tr("Sign out")}
          </Button>
        </div>
        <p className="mt-3 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">{tr("FurrVI keeps you signed in on this computer. Signing out removes the saved session; you'll sign in again on the next start.")}</p>
      </Panel>
      <Panel>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" onClick={() => setDoc("terms")}><FileText className="h-3.5 w-3.5" /> {tr("Terms of Service")}</Button>
          <Button size="sm" onClick={() => setDoc("privacy")}><FileText className="h-3.5 w-3.5" /> {tr("Privacy Policy")}</Button>
        </div>
        <p className="mt-3 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">{tr("To see, export or delete your account data, ask on the FurrVI Discord.")}</p>
      </Panel>
      <LegalDialog doc={doc} onClose={() => setDoc(null)} />
    </div>
  );
}
