// Themes made from the player's own pictures (Settings → Themes → Upload image). A custom theme keeps the Default
// colours and puts its picture behind the whole window. The picture is shrunk to WebP here and kept by the launcher
// in <config>\themes\<id>.txt; the list of themes and the one in use live in the settings (app.customThemes / customTheme).
import { useEffect } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "@/services/api";
import { useApp } from "@/stores/app";

/** loaded pictures, by theme id */
const useArt = create<Record<string, string>>(() => ({}));
const loading = new Set<string>();

function load(id: string) {
  if (useArt.getState()[id] || loading.has(id) || !isTauri) return;
  loading.add(id);
  invoke<string | null>("custom_theme_read", { id })
    .then((url) => url && useArt.setState({ [id]: url }))
    .catch(() => undefined)
    .finally(() => loading.delete(id));
}

/** The picture of custom theme `id` (loaded on first use; undefined until it is there). */
export function useCustomArt(id: string | null | undefined): string | undefined {
  const url = useArt((s) => (id ? s[id] : undefined));
  useEffect(() => void (id && load(id)), [id]);
  return url;
}

/** The picture of the custom theme in use, if one is. */
export function useActiveCustomArt(): string | undefined {
  return useCustomArt(useApp((s) => s.config?.app.customTheme ?? null));
}

/** Shrinks a picture to at most 2560 px wide, as WebP. */
async function shrink(bmp: ImageBitmap): Promise<string> {
  const scale = Math.min(1, 2560 / bmp.width);
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(bmp.width * scale);
  canvas.height = Math.round(bmp.height * scale);
  canvas.getContext("2d")!.drawImage(bmp, 0, 0, canvas.width, canvas.height);
  bmp.close();
  return canvas.toDataURL("image/webp", 0.88);
}

/** Keeps `url` as a theme named `name` and puts it in use. */
async function keep(url: string, name: string) {
  const id = `img-${Date.now().toString(36)}`;
  if (isTauri) await invoke("custom_theme_save", { id, image: url });
  useArt.setState({ [id]: url });
  useApp.getState().update((c) => {
    c.app.customThemes = [...(c.app.customThemes ?? []), { id, name }];
    c.app.customTheme = id;
    c.app.theme = "night";
  });
}

/** Makes a theme from `file` and puts it in use (the browser's own file input). */
export async function addCustomTheme(file: File) {
  const bmp = await createImageBitmap(file);
  await keep(await shrink(bmp), file.name.replace(/\.[^.]+$/, "").slice(0, 40) || "My image");
}

/** Makes a theme from a picture the file dialog picked (in the app the native dialog opens, not the webview's). */
export async function addCustomThemeFromPath(path: string) {
  const bytes = await invoke<ArrayBuffer>("read_image_bytes", { path });
  const ext = path.split(".").pop()?.toLowerCase();
  const type = ext === "png" ? "image/png" : ext === "jpg" || ext === "jpeg" ? "image/jpeg" : ext === "gif" ? "image/gif" : ext === "bmp" ? "image/bmp" : "image/webp";
  const bmp = await createImageBitmap(new Blob([bytes], { type }));
  const name = path.split(/[\\/]/).pop()!.replace(/\.[^.]+$/, "").slice(0, 40) || "My image";
  await keep(await shrink(bmp), name);
}

export async function deleteCustomTheme(id: string) {
  if (isTauri) await invoke("custom_theme_delete", { id }).catch(() => undefined);
  useArt.setState((s) => {
    const next = { ...s };
    delete next[id];
    return next;
  }, true);
  useApp.getState().update((c) => {
    c.app.customThemes = (c.app.customThemes ?? []).filter((t) => t.id !== id);
    if (c.app.customTheme === id) c.app.customTheme = null;
  });
}
