// The launcher's languages. English is the source: every piece of text in the code is English and is
// looked up as-is in the chosen language's table; anything without a translation stays English.
//
// The tables are plain text files in src/locales/: keys.txt holds every English string (one per line,
// "\n" for a line break) and each <lang>.txt holds that string's translation on the same line. Words
// like {0} are placeholders: the translation keeps them, wherever the language puts them.
import { createElement, Fragment, type ReactNode } from "react";
import KEYS from "@/locales/keys.txt?raw";
import FR from "@/locales/fr.txt?raw";
import ES from "@/locales/es.txt?raw";
import AR from "@/locales/ar.txt?raw";
import PT_BR from "@/locales/pt-BR.txt?raw";
import CKB from "@/locales/ckb.txt?raw";
import DE from "@/locales/de.txt?raw";
import LB from "@/locales/lb.txt?raw";
import IT from "@/locales/it.txt?raw";
import RU from "@/locales/ru.txt?raw";

export type Lang = "en" | "fr" | "es" | "ar" | "pt-BR" | "ckb" | "de" | "lb" | "it" | "ru";

export interface LangInfo {
  id: Lang;
  /** the language's name in English */
  english: string;
  /** its own name, as its speakers write it */
  native: string;
  rtl?: boolean;
}

export const LANGS: LangInfo[] = [
  { id: "en", english: "English", native: "English" },
  { id: "fr", english: "French", native: "Français" },
  { id: "es", english: "Spanish", native: "Español" },
  { id: "it", english: "Italian", native: "Italiano" },
  { id: "pt-BR", english: "Portuguese (Brazil)", native: "Português (Brasil)" },
  { id: "de", english: "German", native: "Deutsch" },
  { id: "lb", english: "Luxembourgish", native: "Lëtzebuergesch" },
  { id: "ru", english: "Russian", native: "Русский" },
  { id: "ar", english: "Arabic", native: "العربية", rtl: true },
  { id: "ckb", english: "Kurdish (Sorani)", native: "کوردی (سۆرانی)", rtl: true },
];

const SOURCES: Record<Exclude<Lang, "en">, string> = { fr: FR, es: ES, ar: AR, "pt-BR": PT_BR, ckb: CKB, de: DE, lb: LB, it: IT, ru: RU };

const lines = (text: string) => text.replace(/\r/g, "").split("\n").map((l) => l.replace(/\\n/g, "\n"));
const KEY_LINES = lines(KEYS);
const tables = new Map<Lang, Map<string, string>>();

function table(lang: Lang): Map<string, string> {
  let m = tables.get(lang);
  if (m) return m;
  m = new Map();
  if (lang !== "en") {
    const values = lines(SOURCES[lang]);
    KEY_LINES.forEach((k, i) => {
      const v = values[i];
      if (k && v) m!.set(k, v);
    });
  }
  tables.set(lang, m);
  return m;
}

export const isLang = (x: unknown): x is Lang => LANGS.some((l) => l.id === x);

const STORE_KEY = "furrvi.language";
/** the last language, kept in the window's storage so the loading screen (before the settings load) uses it */
export function rememberedLanguage(): Lang {
  try {
    const l = localStorage.getItem(STORE_KEY);
    return isLang(l) ? l : "en";
  } catch {
    return "en";
  }
}

let current: Lang = rememberedLanguage();
let dict = table(current);

export function language(): Lang {
  return current;
}

/** Switches the language for everything drawn from now on (the app re-draws itself after a change). */
export function setLanguage(lang: Lang) {
  current = lang;
  dict = table(lang);
  const info = LANGS.find((l) => l.id === lang)!;
  document.documentElement.lang = lang;
  document.documentElement.dir = info.rtl ? "rtl" : "ltr";
  try {
    localStorage.setItem(STORE_KEY, lang);
  } catch {
    /* storage off: the loading screen falls back to English */
  }
}

const show = (v: unknown) => (v == null || typeof v === "boolean" ? "" : String(v));

/**
 * The text in the current language. `{0}`, `{1}`… in it are filled with `args`; if one of them is a
 * React element, the result is a fragment (so it can only go where elements can). Anything that isn't a
 * string comes back as it was, so a value that may or may not be text can be passed safely.
 */
export function tr(text: string, ...args: unknown[]): string;
export function tr<T>(text: T): T;
export function tr(text: unknown, ...args: unknown[]): unknown {
  if (typeof text !== "string") return text;
  const out = dict.get(text) ?? text;
  if (!args.length) return out;
  const parts = out.split(/\{(\d+)\}/);
  if (args.every((a) => a == null || typeof a !== "object")) return parts.map((p, i) => (i % 2 ? show(args[+p]) : p)).join("");
  return createElement(Fragment, null, ...parts.map((p, i) => (i % 2 ? ((args[+p] ?? null) as ReactNode) : p)));
}
