# Tier launcher parameters (APPLIED 2026-11-28)

At the user's request, both tier scripts gained optional parameters whose **defaults are the
values they always hard-coded**, so a launch without arguments (`FurrVI\Launch.ps1`, a manual
run) behaves exactly as before. Originals are kept next to each script as
`*.bak-before-furrvi-params`.

FurrVI reads each script's `param()` block and passes a parameter only when the script declares
it and reads it on the normal launch path; with an older script it falls back to reporting what
the script sets itself.

## MID — `cool_fox-release\strong3\Launch-Impressed-3436-SM-Frozen-1F30.ps1`

| Parameter | Default | Sets | FurrVI setting |
|---|---|---|---|
| `-TextureRoomPercent` 40–95 | 88 | `VICTORY_TEXTURE_ROOM_PERCENT` | Hardware → Texture memory |
| `-Ccd far\|off` | far | `VICTORY_CCD=far`, or unset (= off in `cores.rs`) | Hardware → CCD placement |
| `-LaneCore 0\|1` | 1 | `VICTORY_LANE_CORE` | Hardware → Lane core |
| `-WindowsBarMB` 0–4096 | 1024 | `VICTORY_WINDOWS_BAR_MB` | Hardware → ReBAR windows |
| `-WindowsBarPct` 0–100 | 95 | `VICTORY_WINDOWS_BAR_PCT` | Hardware → ReBAR windows |
| `-CardStepsMB 8\|16\|32` | 16 | `VICTORY_CARD_STEPS_MB` | Hardware → Card-step buffer (snapped to 8/16/32) |
| `-SubmitFrames 1\|2` | 2 | `VICTORY_SUBMIT_FRAMES` | Graphics → Frames in flight |
| `-Osd 0\|1` | '0' | `FURRVI_OSD` | Mod Menu → Performance OSD |

Already there before: `-AmbientMode`, `-AmbientFloor` (applied), `-BakeSources`, `-HideFurrVI`
(read only in the candidate branches, so no effect on the frozen build). The launch note now
records a `Tuning:` line. Not parameterized: resolution, upscaler, frame generation, RT, console.

The frozen build is pinned by the script's `$expect` SHA-256. FurrVI verifies the same full hash,
so switching builds (e.g. to `ab-notitle2-005F5C3B64DD`) is followed when the script is edited
and never accepted otherwise.

## HIGH — `victory-dev-v2\Launch-TrustNo1-1080p-SM-Trainer.ps1`

| Parameter | Default | Sets | FurrVI setting |
|---|---|---|---|
| `-DisplayMode 1280x720\|1920x1080\|2560x1440` | 1920x1080 | `VICTORY_DISPLAY_MODE` (settings file) | Graphics → Resolution |
| `-Dlss quality\|balanced\|performance` | quality | `--dlss` and `VICTORY_MENU_DLSS` | Graphics → Upscaler |
| `-TextureRoomPercent` 40–95 | 94 | env + settings file | Hardware → Texture memory (HIGH) |

The host name (`victory-fox-strong3-rt.exe`) and the other arguments
(`play <viper> --series-s … --no-framegen-ready`) are unchanged. Series X, frame generation and
ray tracing are deliberately not parameterized: they are experimental or stall in these builds.
