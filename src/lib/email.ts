import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "@/services/api";
import { supabase } from "@/lib/supabase";

/**
 * Strict email checks for creating an account or changing its email, in order:
 *   1. the form: one @, a sensible local part, a real-looking domain with a letter TLD (no IPs, quotes or comments);
 *   2. throwaway inboxes: a list of disposable-mail domains (the server keeps its own list and refuses them too);
 *   3. typos of the big providers ("gmial.com", "hotmial.com"): refused with the fix suggested;
 *   4. the domain takes mail: its MX records, asked of Windows' DNS on this PC (src-tauri/src/email_check.rs).
 * Whether the mailbox itself exists only the emailed confirmation code proves.
 */

const LOCAL = /^[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+(\.[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+)*$/;
const LABEL = /^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/;

/** The big providers people mistype. */
const POPULAR = [
  "gmail.com", "googlemail.com", "yahoo.com", "hotmail.com", "outlook.com", "live.com", "icloud.com", "aol.com",
  "protonmail.com", "proton.me", "msn.com", "yandex.com", "gmx.com", "mail.com", "hotmail.co.uk", "yahoo.co.uk",
  "outlook.fr", "hotmail.fr", "yahoo.fr", "orange.fr", "web.de", "gmx.de", "comcast.net", "verizon.net", "att.net",
];
/** Real providers that sit close to a popular one: never "corrected". */
const LEGIT_NEAR = new Set([
  "mail.com", "gmx.com", "gmx.de", "gmx.net", "ymail.com", "me.com", "mac.com", "live.co.uk", "live.fr", "pm.me",
  "aol.co.uk", "yahoo.de", "yahoo.es", "yahoo.it", "yahoo.ca", "yahoo.in", "hotmail.de", "hotmail.es", "hotmail.it",
  "outlook.de", "outlook.es", "outlook.it", "mail.ru", "inbox.ru", "list.ru", "bk.ru", "ya.ru", "yandex.ru", "qq.com",
  "163.com", "126.com", "zoho.com", "tutanota.com", "tuta.io", "fastmail.com", "hey.com", "email.com", "gmail.com",
  "bol.com.br", "uol.com.br", "naver.com", "daum.net", "aim.com", "mail.de", "live.de", "live.it", "live.nl",
]);
/** Slips of the top-level domain. */
const TLD_TYPOS: Record<string, string[]> = {
  com: ["co", "cm", "om", "con", "comm", "cpm", "vom", "xom", "cim", "ocm", "coom", "cmo"],
  net: ["ne", "nt", "nett", "met", "bet"],
  me: ["mee"],
};
/** Typos seen often enough to name outright. */
const KNOWN_TYPOS: Record<string, string> = {
  "gmial.com": "gmail.com", "gamil.com": "gmail.com", "gmal.com": "gmail.com", "gmaill.com": "gmail.com",
  "gmail.co": "gmail.com", "gmail.cm": "gmail.com", "gmail.om": "gmail.com", "gmail.con": "gmail.com",
  "gmail.comm": "gmail.com", "gnail.com": "gmail.com", "gmali.com": "gmail.com", "gmai.com": "gmail.com",
  "hotmial.com": "hotmail.com", "hotmal.com": "hotmail.com", "hotmai.com": "hotmail.com", "hotmail.co": "hotmail.com",
  "hotmail.con": "hotmail.com", "hitmail.com": "hotmail.com", "outlok.com": "outlook.com", "outloo.com": "outlook.com",
  "outlook.co": "outlook.com", "outlook.con": "outlook.com", "yaho.com": "yahoo.com", "yahooo.com": "yahoo.com",
  "yahoo.co": "yahoo.com", "yahoo.con": "yahoo.com", "icloud.con": "icloud.com", "iclod.com": "icloud.com",
  "icoud.com": "icloud.com", "protonmail.co": "protonmail.com", "protonmal.com": "protonmail.com",
};

/** Throwaway inboxes (kept in step with supabase/migrations/20261206040000_email_rules.sql). */
export const DISPOSABLE = new Set([
  "mailinator.com", "mailinator.net", "mailinator2.com", "guerrillamail.com", "guerrillamail.net", "guerrillamail.org",
  "guerrillamail.biz", "guerrillamail.de", "guerrillamailblock.com", "sharklasers.com", "grr.la", "pokemail.net",
  "spam4.me", "10minutemail.com", "10minutemail.net", "10minemail.com", "20minutemail.com", "temp-mail.org",
  "temp-mail.io", "tempmail.com", "tempmail.net", "tempmail.dev", "tempmailo.com", "tempmail.plus", "tempr.email",
  "temporary-mail.net", "tempinbox.com", "throwawaymail.com", "trashmail.com", "trashmail.net", "trashmail.de",
  "trashmail.io", "yopmail.com", "yopmail.net", "yopmail.fr", "cool.fr.nf", "jetable.fr.nf", "nospam.ze.tc",
  "nomail.xl.cx", "mega.zik.dj", "speed.1s.fr", "courriel.fr.nf", "moncourrier.fr.nf", "monemail.fr.nf",
  "monmail.fr.nf", "getnada.com", "nada.email", "dispostable.com", "maildrop.cc", "mailnesia.com", "mailcatch.com",
  "mintemail.com", "mohmal.com", "mytemp.email", "emailondeck.com", "fakeinbox.com", "fakemail.net", "fake-mail.net",
  "spamgourmet.com", "spambox.us", "spamdecoy.net", "mailnull.com", "incognitomail.org", "anonbox.net",
  "discard.email", "discardmail.com", "discardmail.de", "burnermail.io", "33mail.com", "mailpoof.com", "inboxkitten.com",
  "harakirimail.com", "emailfake.com", "email-fake.com", "fakemailgenerator.com", "armyspy.com", "cuvox.de",
  "dayrep.com", "einrot.com", "fleckens.hu", "gustr.com", "jourrapide.com", "rhyta.com", "superrito.com", "teleworm.us",
  "mail.tm", "mail.gw", "tmail.ws", "tmpmail.net", "tmpmail.org", "tmpeml.com", "1secmail.com", "1secmail.net",
  "1secmail.org", "esiix.com", "wwjmp.com", "xojxe.com", "yoggm.com", "kzccv.com", "qiott.com", "vjuum.com",
  "laafd.com", "txcct.com", "rteet.com", "dpptd.com", "mailto.plus", "fexpost.com", "fexbox.org", "fexbox.ru",
  "mailbox.in.ua", "rover.info", "inpwa.com", "intopwa.com", "tofeat.com", "chitthi.in", "minutemail.co",
  "mail-temp.com", "luxusmail.org", "emltmp.com", "spymail.one", "dropmail.me", "10mail.org", "zeroe.ml", "yomail.info",
  "linshiyouxiang.net", "bccto.me", "chacuo.net", "027168.com", "guerrillamail.info", "mvrht.com", "mvrht.net",
  "crazymailing.com", "tempail.com", "tempmailaddress.com", "emailtemporanea.net", "correotemporal.org",
  "wegwerfmail.de", "wegwerfmail.net", "wegwerfemail.de", "einmalmail.de", "trash-mail.com", "byom.de",
  "mailtemp.info", "getairmail.com", "airmail.cc", "mailforspam.com", "spamex.com", "mytrashmail.com",
  "jetable.org", "mail-temporaire.fr", "haltospam.com", "trbvm.com", "boximail.com", "inboxbear.com", "mailsac.com",
  "tempmail.us.com", "smashmail.de", "emailtmp.com", "vomoto.com", "givmail.com", "zetmail.com", "nwytg.net",
  "nwytg.com", "pepmail.com", "hidemail.de", "dodgit.com", "mailexpire.com", "mailzilla.com", "spambog.com",
  "spambog.de", "spambog.ru", "trashymail.com", "kasmail.com", "tempomail.fr", "owlymail.com", "eyepaste.com",
]);

const dist = (a: string, b: string) => {
  const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++) {
      d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d[i][j] = Math.min(d[i][j], d[i - 2][j - 2] + 1);
    }
  return d[a.length][b.length];
};

export interface EmailVerdict {
  ok: boolean;
  /** why not, for the person typing */
  problem?: string;
  /** "Did you mean …" */
  suggestion?: string;
}

/** The checks that need nothing but the text (1-3). */
export function checkEmailText(raw: string): EmailVerdict {
  const email = raw.trim();
  if (!email) return { ok: false, problem: "Enter your email address." };
  if (email.length > 254) return { ok: false, problem: "That email address is too long." };
  const at = email.lastIndexOf("@");
  if (at < 1 || email.indexOf("@") !== at) return { ok: false, problem: "That isn't a valid email address." };
  const local = email.slice(0, at);
  const domain = email.slice(at + 1).toLowerCase();
  if (local.length > 64 || !LOCAL.test(local)) return { ok: false, problem: "The part before the @ isn't valid." };
  const labels = domain.split(".");
  const tld = labels[labels.length - 1];
  if (labels.length < 2 || !labels.every((l) => LABEL.test(l)) || !/^[a-z]{2,24}$/.test(tld)) {
    return { ok: false, problem: "The part after the @ isn't a valid domain." };
  }
  const base = labels.slice(-2).join(".");
  if (DISPOSABLE.has(domain) || DISPOSABLE.has(base)) {
    return { ok: false, problem: "Temporary or disposable email addresses can't be used. Use your own email." };
  }
  if (/^(example|test|invalid|localhost)\.|\.(test|invalid|example|localhost|local)$/.test(domain) || /^example\.(com|net|org)$/.test(domain)) {
    return { ok: false, problem: "That's an example address. Use your own email." };
  }
  const fix = KNOWN_TYPOS[domain] ?? typoOf(domain);
  if (fix) return { ok: false, problem: `Did you mean ${local}@${fix}?`, suggestion: `${local}@${fix}` };
  return { ok: true };
}

/** "gmial.com" → gmail.com, "gmail.con" → gmail.com; a real country domain ("hotmail.be") is left alone. */
function typoOf(domain: string): string | null {
  if (POPULAR.includes(domain) || LEGIT_NEAR.has(domain)) return null;
  const cut = domain.lastIndexOf(".");
  const name = domain.slice(0, cut);
  const tld = domain.slice(cut + 1);
  for (const p of POPULAR) {
    const pc = p.lastIndexOf(".");
    const pname = p.slice(0, pc);
    const ptld = p.slice(pc + 1);
    const tldSlip = (TLD_TYPOS[ptld] ?? []).includes(tld);
    if (name === pname) {
      if (tldSlip) return p;
      continue;
    }
    // the name mistyped (one slip for short names, two for long ones), the ending right or slipped too
    if ((tld === ptld || tldSlip) && dist(name, pname) <= (pname.length >= 7 ? 2 : 1)) return p;
  }
  return null;
}

/** The domain takes mail (4): true / false, or null when it can't be asked (the browser preview, offline). */
export async function emailDomainTakesMail(email: string): Promise<boolean | null> {
  if (!isTauri) return null;
  const domain = email.trim().slice(email.trim().lastIndexOf("@") + 1);
  return invoke<boolean | null>("email_domain_check", { domain }).catch(() => null);
}

/** The server's own rules (its list of throwaway domains), when it can say. */
async function serverAllows(email: string): Promise<boolean | null> {
  if (!supabase) return null;
  const { data, error } = await supabase.rpc("email_allowed", { addr: email.trim() });
  return error || typeof data !== "boolean" ? null : data;
}

/** All of it, for the moment the form is sent. Throws the reason an address can't be used. */
export async function assertEmailUsable(email: string): Promise<void> {
  const v = checkEmailText(email);
  if (!v.ok) throw new Error(v.problem);
  const [mail, server] = await Promise.all([emailDomainTakesMail(email), serverAllows(email)]);
  if (mail === false) throw new Error("That email's domain doesn't exist or doesn't take email. Check the address.");
  if (server === false) throw new Error("This email address can't be used. Use your own, non-temporary email.");
}

export type EmailCheck = { state: "empty" | "checking" | "ok" | "bad"; message?: string; suggestion?: string };

/** The live note under an email field: the text checks at once, the domain a moment after typing stops. */
export function useEmailCheck(email: string): EmailCheck {
  const value = email.trim();
  const text = value ? checkEmailText(value) : null;
  const [dns, setDns] = useState<{ value: string; takes: boolean | null } | null>(null);
  const textOk = !!text?.ok;
  useEffect(() => {
    if (!textOk) return;
    let live = true;
    const t = setTimeout(() => void emailDomainTakesMail(value).then((takes) => live && setDns({ value, takes })), 500);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [value, textOk]);
  if (!value) return { state: "empty" };
  if (!text!.ok) return { state: "bad", message: text!.problem, suggestion: text!.suggestion };
  if (!isTauri) return { state: "ok" };
  if (dns?.value !== value) return { state: "checking" };
  if (dns.takes === false) return { state: "bad", message: "That email's domain doesn't exist or doesn't take email." };
  return { state: "ok" };
}
