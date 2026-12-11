import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { ArrowLeft, ArrowRight, FileText, Lock, Mail, ShieldCheck, User } from "lucide-react";
import { LogoMark, Wordmark } from "@/components/layout/brand";
import { GlassWindowControls, LOGO_CORNER, WINDOW_CORNER } from "@/components/layout/TitleBar";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/dialog";
import { Callout, Panel, Spinner } from "@/components/ui/primitives";
import { authMessage, useAuth } from "@/stores/auth";
import { LEGAL, type LegalDoc } from "@/lib/legal";
import { AUTH_UNAVAILABLE } from "@/lib/supabase";
import { assertEmailUsable, useEmailCheck, type EmailCheck } from "@/lib/email";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

const ART = "/assets/furrvi-loader-bg.webp";
const USERNAME = /^[A-Za-z0-9_]{3,20}$/;

const S = {
  edge: "px-[clamp(28px,4.4vw,64px)]",
  h1: "text-[length:clamp(28px,3.6vh,42px)] font-semibold leading-[1.08] tracking-[-0.025em] text-white",
  lead: "text-[length:clamp(14px,1.5vh,16px)] leading-relaxed text-white/60",
  pill: "h-[clamp(42px,4.6vh,50px)] w-full text-[length:clamp(14px,1.45vh,16px)]",
  link: "cursor-pointer font-medium text-white/70 underline-offset-4 transition-colors hover:text-white hover:underline",
};

type View = "signin" | "register" | "confirm" | "forgot" | "reset";

/**
 * The sign-in screen. Until someone signs in (with the current Terms of Service and Privacy Policy accepted) or
 * continues as a guest, App shows this instead of setup and the launcher. The session is kept on this computer,
 * so it only shows again after signing out or when the session can't be renewed.
 */
export function Auth() {
  const status = useAuth((s) => s.status);
  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-base">
      <div className="pointer-events-none absolute inset-0" aria-hidden>
        <img src={ART} alt="" draggable={false} className="absolute inset-0 h-full w-full select-none object-cover object-bottom" />
        {/* shaded evenly around the centred column, darkest behind it */}
        <div
          className="absolute inset-0"
          style={{ background: "radial-gradient(ellipse 60% 75% at 50% 50%, rgb(var(--shade) / 0.88) 0%, rgb(var(--shade) / 0.62) 60%, rgb(var(--shade) / 0.4) 100%)" }}
        />
      </div>
      <header data-tauri-drag-region className={cn("drag-region relative z-20 flex h-[clamp(64px,7.4vh,84px)] shrink-0", S.edge)}>
        <div data-tauri-drag-region className={LOGO_CORNER}>
          <LogoMark className="h-9 w-9" />
        </div>
        <GlassWindowControls className={WINDOW_CORNER} />
      </header>
      <main className={cn("relative z-10 flex min-h-0 flex-1 overflow-y-auto pb-[clamp(20px,3vh,40px)]", S.edge)}>
        <div className="m-auto w-full max-w-[440px] py-4 [&_h1]:text-center [&_h1+p]:text-center">
          {status === "loading" && <div className="flex justify-center"><Spinner label={tr("Checking your account…")} /></div>}
          {status === "unavailable" ? (
            <Unavailable />
          ) : status === "loading" ? null : status === "terms" ? (
            <UpdatedTerms />
          ) : (
            <Forms />
          )}
        </div>
      </main>
    </div>
  );
}

function Heading({ title, lead }: { title: ReactNode; lead?: ReactNode }) {
  return (
    <>
      <h1 className={S.h1}>{title}</h1>
      {lead && <p className={cn("mt-3", S.lead)}>{lead}</p>}
    </>
  );
}

function Unavailable() {
  return (
    <>
      <Heading title={tr("Sign-in unavailable")} />
      <Callout tone="bad" className="mt-6">{tr(AUTH_UNAVAILABLE ?? "")}{" "}{tr("Download FurrVI from its official releases to sign in.")}</Callout>
      <GuestOption />
    </>
  );
}

function Field({
  icon,
  label,
  type = "text",
  value,
  onChange,
  autoComplete,
  hint,
  note,
}: {
  icon: ReactNode;
  label: string;
  type?: string;
  value: string;
  onChange: (v: string) => void;
  autoComplete?: string;
  hint?: string;
  /** shown in place of the hint (e.g. the username check) */
  note?: ReactNode;
}) {
  return (
    <label className="block">
      <span className="text-[length:clamp(12.5px,1.3vh,14px)] font-medium text-white/70">{tr(label)}</span>
      <div className="mt-1.5 flex items-center gap-2.5 rounded-xl bg-white/[0.06] px-3.5 ring-1 ring-inset ring-white/[0.12] transition focus-within:bg-white/[0.09] focus-within:ring-white/40">
        <span className="text-white/45 [&>svg]:h-4 [&>svg]:w-4">{icon}</span>
        <input
          type={type}
          value={value}
          autoComplete={autoComplete}
          spellCheck={false}
          onChange={(e) => onChange(e.target.value)}
          className="h-[clamp(40px,4.4vh,46px)] min-w-0 flex-1 bg-transparent text-[length:clamp(14px,1.45vh,15.5px)] text-white outline-none placeholder:text-white/30"
        />
      </div>
      {note ? (
        <span className="mt-1 block text-[length:clamp(11.5px,1.2vh,13px)]">{note}</span>
      ) : (
        hint && <span className="mt-1 block text-[length:clamp(11.5px,1.2vh,13px)] text-white/40">{tr(hint)}</span>
      )}
    </label>
  );
}

/** A form with one busy/error state: `run` reports its error under the fields. */
function useRun() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(authMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, setError, run };
}

function Forms() {
  const [view, setView] = useState<View>("signin");
  const [email, setEmail] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const go = (v: View, n: string | null = null) => {
    setNotice(n);
    setView(v);
  };
  return (
    <>
      {view === "signin" && <SignIn email={email} setEmail={setEmail} notice={notice} go={go} />}
      {view === "register" && <Register email={email} setEmail={setEmail} go={go} />}
      {view === "confirm" && <Confirm email={email} go={go} />}
      {view === "forgot" && <Forgot email={email} setEmail={setEmail} go={go} />}
      {view === "reset" && <Reset email={email} go={go} />}
    </>
  );
}

type FormProps = { email: string; setEmail: (v: string) => void; go: (v: View, notice?: string | null) => void };

function SignIn({ email, setEmail, notice, go }: FormProps & { notice: string | null }) {
  const signIn = useAuth((s) => s.signIn);
  const [password, setPassword] = useState("");
  const { busy, error, run } = useRun();
  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      try {
        await signIn(email, password);
      } catch (err) {
        // signed up but never confirmed: straight to the code
        if ((err as { code?: string })?.code === "email_not_confirmed") go("confirm", "Enter the code from your sign-up email.");
        throw err;
      }
    });
  };
  return (
    <form onSubmit={submit}>
      <div className="mt-3">
        <Heading title={<>{tr("Sign in to")}{" "}<Wordmark size="lg" className="ml-[0.08em] [&>img]:h-[0.8em]" /></>} lead={tr("Sign in for the Marketplace, multiplayer and friends.")} />
      </div>
      <Panel className="mt-6 space-y-4">
        {notice && <Callout tone="ok">{tr(notice)}</Callout>}
        <Field icon={<Mail />} label="Email" type="email" value={email} onChange={setEmail} autoComplete="email" />
        <Field icon={<Lock />} label="Password" type="password" value={password} onChange={setPassword} autoComplete="current-password" />
        <div className="flex justify-end">
          <button type="button" className={cn(S.link, "text-[length:clamp(12.5px,1.3vh,14px)]")} onClick={() => go("forgot")}>{tr("Forgot password?")}</button>
        </div>
        {error && <Callout tone="bad">{tr(error)}</Callout>}
        <Button type="submit" variant="primary" className={S.pill} loading={busy} disabled={!email || !password}>{tr("Sign in")}</Button>
      </Panel>
      <p className={cn("mt-5 text-center", S.lead)}>
        {tr("New to FurrVI?")}{" "}
        <button type="button" className={S.link} onClick={() => go("register")}>{tr("Create an account")}</button>
      </p>
      <GuestOption />
    </form>
  );
}

/**
 * "Continue as guest": the launcher without an account. Playing, graphics, the menu, saves and tools all work; the
 * Marketplace, multiplayer, friends and account settings ask to sign in (App, GuestLocked).
 */
function GuestOption() {
  const continueAsGuest = useAuth((s) => s.continueAsGuest);
  const [doc, setDoc] = useState<LegalDoc | null>(null);
  return (
    <div className="mt-6 border-t border-white/10 pt-5 text-center">
      <Button type="button" variant="ghost" className={S.pill} onClick={continueAsGuest}>{tr("Continue as guest")}</Button>
      <p className="mt-3 text-[length:clamp(12.5px,1.3vh,14px)] leading-snug text-white/55">
        {tr("No Marketplace, multiplayer or friends without an account. You can sign in any time.")}{" "}
        {tr("By continuing you agree to the")}{" "}
        <button type="button" className={S.link} onClick={() => setDoc("terms")}>{tr(LEGAL.terms.title)}</button>
        {"."}
      </p>
      <LegalDialog doc={doc} onClose={() => setDoc(null)} />
    </div>
  );
}

/**
 * Whether a username is free, asked of the server a moment after typing stops. "taken" blocks creating the account;
 * the database's unique index has the final say either way (two people racing for one name).
 */
export function useUsernameCheck(username: string): "short" | "checking" | "free" | "taken" | "unknown" {
  const available = useAuth((s) => s.usernameAvailable);
  const name = username.trim();
  const valid = USERNAME.test(name);
  const [result, setResult] = useState<{ name: string; free: boolean | null } | null>(null);
  useEffect(() => {
    if (!valid) return;
    let live = true;
    const t = setTimeout(() => {
      void available(name).then((free) => live && setResult({ name, free }));
    }, 400);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [name, valid, available]);
  if (!valid) return "short";
  if (result?.name !== name) return "checking";
  return result.free === null ? "unknown" : result.free ? "free" : "taken";
}

export function UsernameNote({ check }: { check: ReturnType<typeof useUsernameCheck> }) {
  if (check === "checking") return <span className="text-white/40">{tr("Checking the name…")}</span>;
  if (check === "free") return <span className="text-ok">{tr("This username is free.")}</span>;
  if (check === "taken") return <span className="text-bad">{tr("This username is already taken.")}</span>;
  return null;
}

/** Under the email field: what's wrong with it, with the likely fix as a button ("Did you mean …"). */
function EmailNote({ check, onFix }: { check: EmailCheck; onFix: (v: string) => void }) {
  if (check.state === "checking") return <span className="text-white/40">{tr("Checking the address…")}</span>;
  if (check.state !== "bad") return null;
  if (check.suggestion) {
    return (
      <span className="text-bad">
        {tr("Did you mean")}{" "}
        <button type="button" className="cursor-pointer font-semibold text-white underline underline-offset-2" onClick={() => onFix(check.suggestion!)}>
          {check.suggestion}
        </button>
        ?
      </span>
    );
  }
  return <span className="text-bad">{tr(check.message ?? "")}</span>;
}

function Register({ email, setEmail, go }: FormProps) {
  const signUp = useAuth((s) => s.signUp);
  const available = useAuth((s) => s.usernameAvailable);
  const [username, setUsername] = useState("");
  const check = useUsernameCheck(username);
  const mail = useEmailCheck(email);
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [terms, setTerms] = useState(false);
  const [privacy, setPrivacy] = useState(false);
  const [doc, setDoc] = useState<LegalDoc | null>(null);
  const { busy, error, setError, run } = useRun();
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!USERNAME.test(username.trim())) return setError("Usernames are 3 to 20 letters, numbers or underscores.");
    if (password.length < 8) return setError("Passwords need at least 8 characters.");
    if (password !== again) return setError("The passwords don't match.");
    if (!terms || !privacy) return setError("Accept the Terms of Service and the Privacy Policy to create an account.");
    if (check === "taken") return setError("That username is already taken. Try another.");
    if (mail.state === "bad") return setError(mail.message ?? "That email address can't be used.");
    void run(async () => {
      // the address's form, throwaway domains, typos, and whether its domain takes mail (src/lib/email.ts)
      await assertEmailUsable(email);
      // asked once more right before signing up, in case it was taken since
      if ((await available(username)) === false) throw new Error("That username is already taken. Try another.");
      const r = await signUp(email, password, username);
      if (r === "confirm") go("confirm", null);
    });
  };
  return (
    <form onSubmit={submit}>
      <div className="mt-3">
        <Heading title={tr("Create your account")} lead={tr("One account for the FurrVI launcher.")} />
      </div>
      <Panel className="mt-6 space-y-4">
        <Field icon={<User />} label="Username" value={username} onChange={setUsername} autoComplete="username" hint="3 to 20 letters, numbers or underscores." note={<UsernameNote check={check} />} />
        <Field icon={<Mail />} label="Email" type="email" value={email} onChange={setEmail} autoComplete="email" note={<EmailNote check={mail} onFix={setEmail} />} />
        <Field icon={<Lock />} label="Password" type="password" value={password} onChange={setPassword} autoComplete="new-password" hint="At least 8 characters." />
        <Field icon={<Lock />} label="Repeat password" type="password" value={again} onChange={setAgain} autoComplete="new-password" />
        <div className="space-y-3 pt-1">
          <Agree checked={terms} onChange={setTerms} doc="terms" onRead={setDoc} />
          <Agree checked={privacy} onChange={setPrivacy} doc="privacy" onRead={setDoc} />
        </div>
        {error && <Callout tone="bad">{tr(error)}</Callout>}
        <Button type="submit" variant="primary" className={S.pill} loading={busy} disabled={!username || check === "taken" || !email || mail.state === "bad" || !password || !again || !terms || !privacy}>{tr("Create account")}</Button>
      </Panel>
      <p className={cn("mt-5 text-center", S.lead)}>
        {tr("Already have an account?")}{" "}
        <button type="button" className={S.link} onClick={() => go("signin")}>{tr("Sign in")}</button>
      </p>
      <LegalDialog doc={doc} onClose={() => setDoc(null)} />
    </form>
  );
}

function Agree({ checked, onChange, doc, onRead }: { checked: boolean; onChange: (v: boolean) => void; doc: LegalDoc; onRead: (d: LegalDoc) => void }) {
  const title = LEGAL[doc].title;
  return (
    <div className="flex items-start gap-3">
      <Checkbox checked={checked} onChange={onChange} label={`I agree to the ${title}`} />
      <p className="pt-0.5 text-[length:clamp(13px,1.35vh,14.5px)] leading-snug text-white/75">
        {tr("I have read and agree to the")}{" "}
        <button type="button" className={S.link} onClick={() => onRead(doc)}>{tr(title)}</button>
      </p>
    </div>
  );
}

/** A document, readable in full before agreeing (Register, the updated-terms screen, Settings → Account). */
export function LegalDialog({ doc, onClose }: { doc: LegalDoc | null; onClose: () => void }) {
  const d = doc ? LEGAL[doc] : null;
  return (
    <Dialog open={!!d} onOpenChange={(o) => !o && onClose()} title={d?.title ?? ""} description={d ? `Version ${d.version}` : undefined} wide>
      <div className="selectable max-h-[60vh] overflow-y-auto pr-2">
        {d && <Markdown text={d.text} />}
      </div>
    </Dialog>
  );
}

/** The documents' small markdown: # headings, ## sections, - lists, **bold**, paragraphs. */
function Markdown({ text }: { text: string }) {
  const bold = (s: string) => s.split(/(\*\*[^*]+\*\*)/).map((p, i) => (p.startsWith("**") ? <strong key={i} className="font-semibold text-white">{p.slice(2, -2)}</strong> : p));
  const out: ReactNode[] = [];
  let list: string[] = [];
  const flush = () => {
    if (list.length) out.push(<ul key={out.length} className="my-2 list-disc space-y-1 pl-5">{list.map((l, i) => <li key={i}>{bold(l)}</li>)}</ul>);
    list = [];
  };
  for (const line of text.split(/\r?\n/)) {
    if (line.startsWith("- ")) {
      list.push(line.slice(2));
      continue;
    }
    flush();
    if (line.startsWith("# ")) continue; // the dialog's title says it
    if (line.startsWith("## ")) out.push(<h3 key={out.length} className="mt-5 text-[15px] font-semibold text-white">{line.slice(3)}</h3>);
    else if (line.trim()) out.push(<p key={out.length} className="my-2">{bold(line)}</p>);
  }
  flush();
  return <div className="text-sm leading-relaxed text-white/70">{out}</div>;
}

function Confirm({ email, go }: { email: string; go: FormProps["go"] }) {
  const confirm = useAuth((s) => s.confirmSignUp);
  const resend = useAuth((s) => s.resendSignUp);
  const [code, setCode] = useState("");
  const [sent, setSent] = useState(false);
  const { busy, error, run } = useRun();
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void run(() => confirm(email, code));
      }}
    >
      <div className="mt-3">
        <Heading title={tr("Check your email")} lead={<>{tr("We sent a code to")}{" "}<span className="text-white">{email}</span>{tr(". Enter it to finish creating your account.")}</>} />
      </div>
      <Panel className="mt-6 space-y-4">
        <Field icon={<ShieldCheck />} label="Code" value={code} onChange={(v) => setCode(v.replace(/\D/g, "").slice(0, 10))} autoComplete="one-time-code" />
        {sent && <Callout tone="ok">{tr("A new code is on its way.")}</Callout>}
        {error && <Callout tone="bad">{tr(error)}</Callout>}
        <Button type="submit" variant="primary" className={S.pill} loading={busy} disabled={code.length < 6}>{tr("Confirm")}</Button>
        <div className="flex justify-between text-[length:clamp(12.5px,1.3vh,14px)]">
          <button type="button" className={cn(S.link, "flex items-center gap-1.5")} onClick={() => go("signin")}><ArrowLeft className="h-3.5 w-3.5" />{tr("Back to sign in")}</button>
          <button type="button" className={S.link} onClick={() => void run(async () => { await resend(email); setSent(true); })}>{tr("Send a new code")}</button>
        </div>
      </Panel>
    </form>
  );
}

function Forgot({ email, setEmail, go }: FormProps) {
  const send = useAuth((s) => s.sendResetCode);
  const { busy, error, run } = useRun();
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void run(async () => {
          await send(email);
          go("reset");
        });
      }}
    >
      <div className="mt-3">
        <Heading title={tr("Reset your password")} lead={tr("We'll email you a code to set a new one.")} />
      </div>
      <Panel className="mt-6 space-y-4">
        <Field icon={<Mail />} label="Email" type="email" value={email} onChange={setEmail} autoComplete="email" />
        {error && <Callout tone="bad">{tr(error)}</Callout>}
        <Button type="submit" variant="primary" className={S.pill} loading={busy} disabled={!email}>{tr("Send code")}{" "}<ArrowRight className="h-4 w-4" /></Button>
        <button type="button" className={cn(S.link, "flex items-center gap-1.5 text-[length:clamp(12.5px,1.3vh,14px)]")} onClick={() => go("signin")}><ArrowLeft className="h-3.5 w-3.5" />{tr("Back to sign in")}</button>
      </Panel>
    </form>
  );
}

function Reset({ email, go }: { email: string; go: FormProps["go"] }) {
  const reset = useAuth((s) => s.resetPassword);
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const { busy, error, setError, run } = useRun();
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (password.length < 8) return setError("Passwords need at least 8 characters.");
        if (password !== again) return setError("The passwords don't match.");
        // verifying the code signs in; the new password is then set on that session
        void run(() => reset(email, code, password));
      }}
    >
      <div className="mt-3">
        <Heading title={tr("Set a new password")} lead={<>{tr("Enter the code we sent to")}{" "}<span className="text-white">{email}</span>.</>} />
      </div>
      <Panel className="mt-6 space-y-4">
        <Field icon={<ShieldCheck />} label="Code" value={code} onChange={(v) => setCode(v.replace(/\D/g, "").slice(0, 10))} autoComplete="one-time-code" />
        <Field icon={<Lock />} label="New password" type="password" value={password} onChange={setPassword} autoComplete="new-password" hint="At least 8 characters." />
        <Field icon={<Lock />} label="Repeat password" type="password" value={again} onChange={setAgain} autoComplete="new-password" />
        {error && <Callout tone="bad">{tr(error)}</Callout>}
        <Button type="submit" variant="primary" className={S.pill} loading={busy} disabled={code.length < 6 || !password || !again}>{tr("Set password and sign in")}</Button>
        <button type="button" className={cn(S.link, "flex items-center gap-1.5 text-[length:clamp(12.5px,1.3vh,14px)]")} onClick={() => go("forgot")}><ArrowLeft className="h-3.5 w-3.5" />{tr("Send another code")}</button>
      </Panel>
    </form>
  );
}

/** Signed in, but the documents changed since this account accepted them. */
function UpdatedTerms() {
  const accept = useAuth((s) => s.acceptTerms);
  const signOut = useAuth((s) => s.signOut);
  const [terms, setTerms] = useState(false);
  const [privacy, setPrivacy] = useState(false);
  const [doc, setDoc] = useState<LegalDoc | null>(null);
  const { busy, error, run } = useRun();
  return (
    <>
      <div className="mt-3">
        <Heading title={tr("Our terms have changed")} lead={tr("Read and accept the updated documents to keep using FurrVI.")} />
      </div>
      <Panel className="mt-6 space-y-4">
        <div className="flex items-center gap-2 text-white/60"><FileText className="h-4 w-4" />{tr("Updated")}{" "}{LEGAL.terms.version}</div>
        <Agree checked={terms} onChange={setTerms} doc="terms" onRead={setDoc} />
        <Agree checked={privacy} onChange={setPrivacy} doc="privacy" onRead={setDoc} />
        {error && <Callout tone="bad">{tr(error)}</Callout>}
        <Button variant="primary" className={S.pill} loading={busy} disabled={!terms || !privacy} onClick={() => void run(accept)}>{tr("Accept and continue")}</Button>
        <Button variant="ghost" className="w-full" onClick={() => void signOut()}>{tr("Sign out")}</Button>
      </Panel>
      <LegalDialog doc={doc} onClose={() => setDoc(null)} />
    </>
  );
}
