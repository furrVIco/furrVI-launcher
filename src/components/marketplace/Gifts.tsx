// Marketplace gifts (supabase/migrations/20261207020000_market_gifts.sql): the gifts waiting for me at the top of the
// Marketplace, to accept (the item is mine, ready to install) or decline; and, for the FurrVI account only, the dialog
// that sends an item to someone.
import { useEffect, useMemo, useState } from "react";
import * as RDialog from "@radix-ui/react-dialog";
import { AnimatePresence, motion } from "framer-motion";
import { Check, Gift, Loader2, Send, X } from "lucide-react";
import { Cover, InstallButton } from "./parts";
import type { MarketItem } from "@/lib/marketplace";
import { useMarket, type MarketGift, type SentGift } from "@/stores/marketplace";
import { socialMessage, useSocial } from "@/stores/social";
import { Avatar } from "@/components/social/parts";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

// Selectors must return the same value while the store is unchanged (a fresh [] each read makes React re-render
// forever and the page goes blank), so the empty lists are these constants.
const NO_GIFTS: MarketGift[] = [];
const NO_SENT: SentGift[] = [];

/** The gifts waiting for me, then the ones I just accepted (with their Install button) until I close them. */
export function GiftInbox() {
  const gifts = useMarket((s) => s.access?.gifts ?? NO_GIFTS);
  const items = useMarket((s) => s.items);
  const [accepted, setAccepted] = useState<string[]>([]);
  const shown = gifts.filter((g) => items.some((m) => m.id === g.itemId));
  const yours = accepted.flatMap((id) => items.filter((m) => m.id === id));
  if (!shown.length && !yours.length) return null;

  return (
    <section aria-label={tr("Gifts for you")} className="flex flex-col gap-2.5">
      <h2 className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.14em] text-white/55">
        <Gift className="size-4 text-[var(--accent-hi)]" />
        {tr("Gifts for you")}
      </h2>
      <AnimatePresence initial={false}>
        {shown.map((g) => (
          <motion.div key={`g${g.id}`} layout initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, height: 0 }}>
            <GiftRow gift={g} item={items.find((m) => m.id === g.itemId)!} onAccepted={(id) => setAccepted((a) => [...a, id])} />
          </motion.div>
        ))}
        {yours.map((item) => (
          <motion.div key={`y${item.id}`} layout initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, height: 0 }}>
            <Row item={item}>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5 text-[12.5px] font-medium text-emerald-300">
                  <Check className="size-4" strokeWidth={2.6} />
                  {tr("It's yours")}
                </div>
                <div className="mt-0.5 truncate text-[16px] font-semibold text-white">{item.name}</div>
              </div>
              <InstallButton item={item} size="md" />
              <button
                type="button"
                aria-label={tr("Close")}
                onClick={() => setAccepted((a) => a.filter((x) => x !== item.id))}
                className="grid size-9 shrink-0 cursor-pointer place-items-center rounded-full text-white/50 transition-colors hover:bg-white/10 hover:text-white"
                style={{ outline: "none" }}
              >
                <X className="size-4" />
              </button>
            </Row>
          </motion.div>
        ))}
      </AnimatePresence>
    </section>
  );
}

function Row({ item, children }: { item: MarketItem; children: React.ReactNode }) {
  const setOpen = useMarket((s) => s.setOpen);
  return (
    <div className="flex items-center gap-4 rounded-[20px] bg-[color-mix(in_srgb,var(--accent)_12%,var(--surface-1))] p-2.5 pr-4 ring-1 ring-inset ring-[color-mix(in_srgb,var(--accent-hi)_30%,transparent)]">
      <button
        type="button"
        aria-label={item.name}
        onClick={() => setOpen(item.id)}
        className="aspect-[16/9] w-[132px] shrink-0 cursor-pointer overflow-hidden rounded-[14px]"
        style={{ outline: "none" }}
      >
        <Cover item={item} still />
      </button>
      {children}
    </div>
  );
}

function GiftRow({ gift, item, onAccepted }: { gift: MarketGift; item: MarketItem; onAccepted: (id: string) => void }) {
  const respond = useMarket((s) => s.respondGift);
  const [busy, setBusy] = useState<"accept" | "decline" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const answer = async (accept: boolean) => {
    setBusy(accept ? "accept" : "decline");
    setError(null);
    try {
      await respond(gift.id, accept);
      if (accept) onAccepted(item.id);
    } catch (e) {
      setError(socialMessage(e));
      setBusy(null);
    }
  };
  return (
    <Row item={item}>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5 text-[12.5px] text-white/60">
          <Avatar p={{ id: gift.from.id, displayName: gift.from.displayName, avatarUrl: gift.from.avatarUrl, status: "offline" }} size={18} dot={false} />
          {tr("{0} sent you a gift", gift.from.displayName)}
        </div>
        <div className="mt-0.5 truncate text-[16px] font-semibold text-white">{item.name}</div>
        {gift.note && <p className="mt-0.5 truncate text-[13px] italic text-white/55">“{gift.note}”</p>}
        {error && <p className="mt-0.5 text-[12.5px] text-red-300">{error}</p>}
      </div>
      <button
        type="button"
        disabled={!!busy}
        onClick={() => answer(false)}
        className="h-10 shrink-0 cursor-pointer rounded-full bg-white/[0.08] px-4 text-[14px] font-semibold text-white/80 ring-1 ring-inset ring-white/12 transition-colors hover:bg-white/[0.14] hover:text-white disabled:opacity-50"
        style={{ outline: "none" }}
      >
        {busy === "decline" ? <Loader2 className="size-4 animate-spin" /> : tr("Decline")}
      </button>
      <button
        type="button"
        disabled={!!busy}
        onClick={() => answer(true)}
        className="flex h-10 shrink-0 cursor-pointer items-center gap-2 rounded-full bg-white px-4 text-[14px] font-semibold text-ink transition-colors hover:bg-white/90 disabled:opacity-60"
        style={{ outline: "none" }}
      >
        {busy === "accept" ? <Loader2 className="size-4 animate-spin" /> : <Check className="size-4" strokeWidth={2.6} />}
        {tr("Accept")}
      </button>
    </Row>
  );
}

/** The FurrVI account's "Send as a gift" button, under an item's Install button. Nobody else sees it. */
export function SendGiftButton({ item }: { item: MarketItem }) {
  const admin = useMarket((s) => !!s.access?.admin);
  const [open, setOpen] = useState(false);
  if (!admin) return null;
  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="mt-2.5 flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-full bg-white/[0.07] text-[14px] font-semibold text-white ring-1 ring-inset ring-white/12 transition-colors hover:bg-white/[0.12]"
        style={{ outline: "none" }}
      >
        <Gift className="size-4" />
        {tr("Send as a gift")}
      </button>
      <GiftDialog item={item} open={open} onOpenChange={setOpen} />
    </>
  );
}

function GiftDialog({ item, open, onOpenChange }: { item: MarketItem; open: boolean; onOpenChange: (o: boolean) => void }) {
  const send = useMarket((s) => s.sendGift);
  const allSent = useMarket((s) => s.access?.sent ?? NO_SENT);
  const sent = useMemo(() => allSent.filter((g) => g.itemId === item.id), [allSent, item.id]);
  const friends = useSocial((s) => s.friends);
  const [to, setTo] = useState("");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => {
    if (open) (setTo(""), setNote(""), setResult(null));
  }, [open]);

  const submit = async () => {
    if (!to.trim() || busy) return;
    setBusy(true);
    setResult(null);
    try {
      await send(to, item.id, note);
      setResult({ ok: true, text: tr("Sent to {0}. It's waiting on their Marketplace page.", to.trim()) });
      setTo("");
      setNote("");
    } catch (e) {
      setResult({ ok: false, text: socialMessage(e) });
    } finally {
      setBusy(false);
    }
  };
  const field = "w-full rounded-xl bg-white/[0.06] px-3.5 text-[14px] text-white ring-1 ring-inset ring-white/10 placeholder:text-white/35 focus:ring-[color-mix(in_srgb,var(--accent-hi)_70%,transparent)]";
  const status = { pending: tr("Waiting"), accepted: tr("Accepted"), declined: tr("Declined") };

  return (
    <RDialog.Root open={open} onOpenChange={onOpenChange}>
      <AnimatePresence>
        {open && (
          <RDialog.Portal forceMount>
            <RDialog.Overlay asChild forceMount>
              <motion.div className="fixed inset-0 z-[60] bg-black/60 backdrop-blur-sm" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} />
            </RDialog.Overlay>
            <RDialog.Content asChild forceMount aria-describedby={undefined} onKeyDown={(e) => e.stopPropagation()}>
              <motion.div
                className="no-drag fixed left-1/2 top-1/2 z-[61] w-[min(440px,92vw)] -translate-x-1/2 -translate-y-1/2 overflow-hidden rounded-[24px] bg-[color-mix(in_srgb,var(--surface-1)_97%,transparent)] shadow-[0_40px_100px_-30px_rgb(0_0_0/0.95)] ring-1 ring-[var(--surface-line)]"
                initial={{ opacity: 0, scale: 0.96 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.97 }}
                transition={{ type: "spring", stiffness: 420, damping: 34 }}
                style={{ outline: "none" }}
              >
                <div className="relative aspect-[21/8]">
                  <Cover item={item} wide />
                  <div className="absolute inset-0 bg-[linear-gradient(180deg,transparent_30%,color-mix(in_srgb,var(--surface-1)_97%,transparent))]" />
                  <RDialog.Title className="absolute bottom-2 left-5 flex items-center gap-2 text-[18px] font-semibold text-white">
                    <Gift className="size-5 text-[var(--accent-hi)]" />
                    {tr("Gift {0}", item.name)}
                  </RDialog.Title>
                  <RDialog.Close
                    aria-label={tr("Close")}
                    className="absolute right-3 top-3 grid size-9 cursor-pointer place-items-center rounded-full bg-black/45 text-white/85 ring-1 ring-white/15 backdrop-blur-md hover:bg-black/65"
                    style={{ outline: "none" }}
                  >
                    <X className="size-4" />
                  </RDialog.Close>
                </div>
                <form
                  className="flex flex-col gap-3 px-5 pb-5 pt-3"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void submit();
                  }}
                >
                  <label className="flex flex-col gap-1.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-white/50">
                    {tr("To")}
                    <input value={to} onChange={(e) => setTo(e.target.value)} placeholder={tr("Username")} spellCheck={false} autoFocus className={cn(field, "h-11 normal-case tracking-normal")} style={{ outline: "none" }} />
                  </label>
                  {friends.length > 0 && (
                    <div className="flex flex-wrap gap-1.5">
                      {friends.slice(0, 8).map((f) => (
                        <button
                          key={f.id}
                          type="button"
                          onClick={() => setTo(f.username)}
                          className={cn(
                            "flex h-8 cursor-pointer items-center gap-1.5 rounded-full pl-1 pr-3 text-[12.5px] transition-colors",
                            to.trim().toLowerCase() === f.username.toLowerCase() ? "bg-white text-ink" : "bg-white/[0.07] text-white/80 hover:bg-white/[0.12]",
                          )}
                          style={{ outline: "none" }}
                        >
                          <Avatar p={f} size={24} dot={false} />
                          {f.displayName}
                        </button>
                      ))}
                    </div>
                  )}
                  <label className="flex flex-col gap-1.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-white/50">
                    {tr("Note (optional)")}
                    <textarea
                      value={note}
                      onChange={(e) => setNote(e.target.value.slice(0, 200))}
                      rows={2}
                      placeholder={tr("Enjoy!")}
                      className={cn(field, "resize-none py-2.5 normal-case tracking-normal")}
                      style={{ outline: "none" }}
                    />
                  </label>
                  {result && <p className={cn("text-[13px]", result.ok ? "text-emerald-300" : "text-red-300")}>{result.text}</p>}
                  <button
                    type="submit"
                    disabled={!to.trim() || busy}
                    className="flex h-11 cursor-pointer items-center justify-center gap-2 rounded-full bg-white text-[14px] font-semibold text-ink transition-colors hover:bg-white/90 disabled:cursor-default disabled:opacity-50"
                    style={{ outline: "none" }}
                  >
                    {busy ? <Loader2 className="size-4 animate-spin" /> : <Send className="size-4" />}
                    {tr("Send gift")}
                  </button>
                  {sent.length > 0 && (
                    <div className="mt-1 border-t border-white/[0.08] pt-3">
                      <h3 className="text-[11px] font-semibold uppercase tracking-[0.14em] text-white/45">{tr("Sent")}</h3>
                      <ul className="mt-1.5 flex max-h-[120px] flex-col gap-1 overflow-y-auto text-[13px]">
                        {sent.map((g) => (
                          <li key={g.id} className="flex items-center justify-between gap-3">
                            <span className="truncate text-white/80">{g.to.displayName}</span>
                            <span className={cn("shrink-0 text-[12px]", g.status === "accepted" ? "text-emerald-300" : g.status === "declined" ? "text-red-300" : "text-white/50")}>
                              {status[g.status]}
                            </span>
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}
                </form>
              </motion.div>
            </RDialog.Content>
          </RDialog.Portal>
        )}
      </AnimatePresence>
    </RDialog.Root>
  );
}
