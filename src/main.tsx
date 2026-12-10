import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// the reference launcher's look: Montserrat (geometric, heavy capitals), every weight in one variable file
import "@fontsource-variable/montserrat";
import App from "./App";
import { rememberedTheme } from "@/lib/themes";
import { rememberedLanguage, setLanguage } from "@/lib/i18n";
import { useAuth } from "@/stores/auth";
import { initSocial } from "@/stores/social";
import { initSquad } from "@/stores/squad";
import "./index.css";

// read the saved account session while the splash plays
useAuth.getState().init();
// friends and presence while signed in
initSocial();
initSquad();

// The desktop app has its own menus; suppress the webview's context menu outside text fields.
window.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement | null;
  if (!t?.closest("input, textarea, .selectable")) e.preventDefault();
});

// the last theme, before the first frame, so the loading screen never flashes the default colours
document.documentElement.dataset.theme = rememberedTheme();
document.documentElement.classList.toggle("dark", rememberedTheme() !== "frost");
// and the last language (its direction too), so the loading screen reads in it from the start
setLanguage(rememberedLanguage());

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
