import { KV } from "@/components/ui/primitives";
import type { HardwareSummary } from "@/types/api";

const tones = { pass: "ok", warn: "warn", fail: "bad", unknown: "muted" } as const;

export function ShaderModelRow({ hw }: { hw: HardwareSummary }) {
  const { gpu, os } = hw.report;
  const status = hw.requirements.find((check) => check.id === "sm66")?.status ?? "unknown";
  const isWindows10 = !os.wine && os.build != null && os.build >= 10240 && os.build < 22000;
  const label = gpu?.shaderModelFromAgility
    ? "Shader model (HIGH)"
    : isWindows10 ? "Shader model (Windows)" : "Shader model";

  return <KV k={label} v={gpu?.highestShaderModel ?? "Unknown"} tone={tones[status]} />;
}
