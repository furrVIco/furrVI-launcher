import { useRef, useState, type ReactNode } from "react";
import { Camera, Eye, EyeOff, KeyRound, Trash2, UserRound } from "lucide-react";
import { Avatar } from "@/components/social/parts";
import { BANNERS, bannerCss, socialMessage, useSocial } from "@/stores/social";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Callout, KV, Panel } from "@/components/ui/primitives";
import { authMessage, useAuth } from "@/stores/auth";
import { tr } from "@/lib/i18n";
import { UsernameNote, useUsernameCheck } from "@/pages/Auth";

/** Settings → Account: profile, password, who is signed in, and deleting the account. */
export function AccountPanel() {
  const session = useAuth((s) => s.session);
  const [deleting, setDeleting] = useState(false);
  const user = session?.user;
  const meta = (user?.user_metadata ?? {}) as Record<string, string | undefined>;
  const joined = user?.created_at ? new Date(user.created_at).toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" }) : "?";
  return (
    <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
      <ProfilePanel />
      <div className="grid gap-[clamp(16px,1.8vh,24px)]">
        <PasswordPanel />
      </div>
      <Panel>
        <KV k="Username" v={meta.username ?? "?"} />
        <KV k="Email" v={<HiddenEmail email={user?.email ?? "?"} />} />
        <KV k="Date joined" v={joined} />
      </Panel>
      <Panel>
        <div className="flex items-center gap-2 text-[clamp(14px,1.5vh,16px)] font-medium text-strong">
          <Trash2 className="h-4 w-4 text-bad" /> {tr("Delete account")}
        </div>
        <p className="mt-2 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">{tr("Deletes your FurrVI account and its data for good: your username, email and the record of the documents you accepted. Your game, builds and launcher settings on this PC stay. This can't be undone.")}</p>
        <div className="mt-4">
          <Button variant="danger" size="sm" onClick={() => setDeleting(true)}>
            <Trash2 className="h-3.5 w-3.5" /> {tr("Delete my account")}
          </Button>
        </div>
      </Panel>
      <DeleteAccountDialog open={deleting} onOpenChange={setDeleting} username={meta.username} />
    </div>
  );
}

/** The email as one * per character before the @ until the eye is clicked (screenshots and streams don't show it by accident). */
function HiddenEmail({ email }: { email: string }) {
  const [shown, setShown] = useState(false);
  return (
    <span className="inline-flex items-center gap-2">
      <span className={shown ? "selectable" : "tracking-[0.2em]"}>{shown ? email : "*".repeat(Math.max(1, email.split("@")[0].length))}</span>
      <button
        type="button"
        onClick={() => setShown((s) => !s)}
        className="cursor-pointer text-muted transition-colors hover:text-white"
        aria-label={tr(shown ? "Hide email" : "Show email")}
        title={tr(shown ? "Hide email" : "Show email")}
      >
        {shown ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
      </button>
    </span>
  );
}
const input =
  "h-10 w-full rounded-xl bg-white/[0.06] px-3.5 text-sm text-white outline-none ring-1 ring-inset ring-white/[0.12] placeholder:text-muted focus:ring-white/40";
const hint = "text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted";

function PanelHead({ icon, title }: { icon: ReactNode; title: string }) {
  return (
    <div className="mb-4 flex items-center gap-2 text-[clamp(14px,1.5vh,16px)] font-medium text-strong">
      {icon} {tr(title)}
    </div>
  );
}

function Status({ msg }: { msg: { ok: boolean; text: string } | null }) {
  return msg ? <p className={`mt-3 text-sm ${msg.ok ? "text-ok" : "text-bad"}`}>{tr(msg.text)}</p> : null;
}

/** Picture, display name, banner and username: what friends see. */
function ProfilePanel() {
  const me = useSocial((s) => s.me);
  const ready = useSocial((s) => s.ready);
  const socialError = useSocial((s) => s.error);
  const { updateProfile, uploadAvatar, changeUsername } = useSocial();
  const [name, setName] = useState<string | null>(null);
  const [username, setUsername] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const file = useRef<HTMLInputElement>(null);
  // a new name must be free before Change works (a different case of your own name is yours already)
  const editingUser = username != null && username.trim() !== (me?.username ?? "");
  const ownName = editingUser && username.trim().toLowerCase() === (me?.username ?? "").toLowerCase();
  const userCheck = useUsernameCheck(editingUser && !ownName ? username : "");
  if (!me) {
    return (
      <Panel>
        <PanelHead icon={<UserRound className="h-4 w-4" />} title="Profile" />
        <p className={hint}>{ready ? tr(socialError ?? "Your profile couldn't be read.") : tr("Loading your profile…")}</p>
      </Panel>
    );
  }
  const shownName = name ?? me.displayName;
  const shownUser = username ?? me.username;
  const run = async (what: string, f: () => Promise<unknown>, ok: string) => {
    setBusy(what);
    setMsg(null);
    try {
      await f();
      setMsg({ ok: true, text: ok });
      return true;
    } catch (e) {
      setMsg({ ok: false, text: socialMessage(e) });
      return false;
    } finally {
      setBusy(null);
    }
  };
  return (
    <Panel>
      <PanelHead icon={<UserRound className="h-4 w-4" />} title="Profile" />
      <div className="overflow-hidden rounded-2xl ring-1 ring-white/[0.08]">
        <div className="h-20" style={{ background: bannerCss(me.banner) }} />
        <div className="-mt-9 flex items-end gap-4 px-4 pb-4">
          <Avatar p={me} size={72} dot={false} className="rounded-full ring-4 ring-[#0b1220]" />
          <div className="flex flex-wrap gap-2 pb-1">
            <Button size="sm" loading={busy === "avatar"} onClick={() => file.current?.click()}>
              <Camera className="h-3.5 w-3.5" /> {tr("Change Avatar")}
            </Button>
            {me.avatarUrl && (
              <Button variant="ghost" size="sm" disabled={!!busy} onClick={() => run("avatar", () => updateProfile({ avatarUrl: "" }), "Picture removed.")}>
                {tr("Remove")}
              </Button>
            )}
          </div>
          <input
            ref={file}
            type="file"
            accept="image/png,image/jpeg,image/webp"
            hidden
            onChange={(e) => {
              const f = e.target.files?.[0];
              e.target.value = "";
              if (f) void run("avatar", () => uploadAvatar(f), "Picture updated.");
            }}
          />
        </div>
      </div>

      <label className="mt-4 block text-sm">
        <span className="text-white/70">{tr("Display name")}</span>
        <div className="mt-1.5 flex gap-2">
          <input className={input} value={shownName} maxLength={32} onChange={(e) => setName(e.target.value)} />
          <Button
            size="sm"
            className="!h-10"
            loading={busy === "name"}
            disabled={name == null || name.trim() === me.displayName}
            onClick={async () => (await run("name", () => updateProfile({ displayName: name ?? "" }), "Display name saved.")) && setName(null)}
          >
            {tr("Save")}
          </Button>
        </div>
      </label>

      <label className="mt-4 block text-sm">
        <span className="text-white/70">{tr("Username")}</span>
        <div className="mt-1.5 flex gap-2">
          <input className={input} value={shownUser} maxLength={20} spellCheck={false} onChange={(e) => setUsername(e.target.value)} />
          <Button
            size="sm"
            className="!h-10"
            loading={busy === "user"}
            disabled={username == null || username.trim() === me.username || (!ownName && userCheck !== "free" && userCheck !== "unknown")}
            onClick={async () => (await run("user", () => changeUsername(username ?? ""), "Username changed.")) && setUsername(null)}
          >
            {tr("Change")}
          </Button>
        </div>
        <span className={`mt-1.5 block ${hint}`}>
          {editingUser && !ownName && userCheck !== "short" ? <UsernameNote check={userCheck} /> : tr("Friends add you by it. 3-20 letters, numbers or _; once a day.")}
        </span>
      </label>

      <div className="mt-4 text-sm text-white/70">{tr("Banner")}</div>
      <div className="mt-1.5 flex flex-wrap gap-2">
        {BANNERS.map((b) => (
          <button
            key={b.id}
            type="button"
            title={tr(b.label)}
            aria-label={tr(b.label)}
            disabled={!!busy}
            onClick={() => b.id !== me.banner && void run("banner", () => updateProfile({ banner: b.id }), "Banner saved.")}
            className={`h-9 w-14 cursor-pointer rounded-lg ring-2 transition ${(me.banner ?? "vice") === b.id ? "ring-white" : "ring-transparent hover:ring-white/40"}`}
            style={{ background: b.css }}
          />
        ))}
      </div>
      <Status msg={msg} />
    </Panel>
  );
}

function PasswordPanel() {
  const changePassword = useAuth((s) => s.changePassword);
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [again, setAgain] = useState("");
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const mismatch = again.length > 0 && again !== next;
  const type = show ? "text" : "password";
  return (
    <Panel>
      <div className="flex items-center justify-between">
        <PanelHead icon={<KeyRound className="h-4 w-4" />} title="Password" />
        <button type="button" className="mb-4 cursor-pointer text-muted hover:text-white" onClick={() => setShow((s) => !s)} aria-label={tr(show ? "Hide passwords" : "Show passwords")}>
          {show ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
        </button>
      </div>
      <div className="grid gap-2">
        <input className={input} type={type} autoComplete="current-password" placeholder={tr("Current password")} value={current} onChange={(e) => setCurrent(e.target.value)} />
        <input className={input} type={type} autoComplete="new-password" placeholder={tr("New password (8+ characters)")} value={next} onChange={(e) => setNext(e.target.value)} />
        <input className={input} type={type} autoComplete="new-password" placeholder={tr("New password again")} value={again} onChange={(e) => setAgain(e.target.value)} />
      </div>
      {mismatch && <p className="mt-2 text-xs text-bad">{tr("The new passwords don't match.")}</p>}
      <div className="mt-3">
        <Button
          size="sm"
          loading={busy}
          disabled={!current || next.length < 8 || next !== again}
          onClick={async () => {
            setBusy(true);
            setMsg(null);
            try {
              await changePassword(current, next);
              setCurrent("");
              setNext("");
              setAgain("");
              setMsg({ ok: true, text: "Password changed." });
            } catch (e) {
              setMsg({ ok: false, text: authMessage(e) });
            } finally {
              setBusy(false);
            }
          }}
        >
          {tr("Change password")}
        </Button>
      </div>
      <Status msg={msg} />
    </Panel>
  );
}

/** Asks for the password once more, then deletes the account; the sign-in screen follows. */
function DeleteAccountDialog({ open, onOpenChange, username }: { open: boolean; onOpenChange: (o: boolean) => void; username?: string }) {
  const deleteAccount = useAuth((s) => s.deleteAccount);
  const [password, setPassword] = useState("");
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const word = "DELETE";
  const close = (o: boolean) => {
    if (busy) return;
    if (!o) {
      setPassword("");
      setTyped("");
      setError(null);
    }
    onOpenChange(o);
  };
  const input =
    "h-10 w-full rounded-xl bg-white/[0.06] px-3.5 text-sm text-white outline-none ring-1 ring-inset ring-white/[0.12] focus:ring-white/40";
  return (
    <Dialog
      open={open}
      onOpenChange={close}
      title="Delete your account?"
      description={username ? `${username} and everything on it are deleted for good.` : "Your account is deleted for good."}
      footer={
        <>
          <Button variant="ghost" onClick={() => close(false)} disabled={busy}>{tr("Cancel")}</Button>
          <Button
            variant="danger"
            loading={busy}
            disabled={!password || typed !== word}
            onClick={async () => {
              setBusy(true);
              setError(null);
              try {
                await deleteAccount(password);
              } catch (e) {
                setError(authMessage(e));
                setBusy(false);
              }
            }}
          >
            {tr("Delete account")}
          </Button>
        </>
      }
    >
      <div className="space-y-3 text-sm text-soft">
        <label className="block">
          <span className="text-white/70">{tr("Your password")}</span>
          <input type="password" autoComplete="current-password" className={`mt-1.5 ${input}`} value={password} onChange={(e) => setPassword(e.target.value)} />
        </label>
        <label className="block">
          <span className="text-white/70">{tr("Type")} <span className="font-mono text-white">{word}</span> {tr("to confirm")}</span>
          <input className={`mt-1.5 ${input}`} value={typed} spellCheck={false} onChange={(e) => setTyped(e.target.value)} />
        </label>
        {error && <Callout tone="bad">{tr(error)}</Callout>}
      </div>
    </Dialog>
  );
}
