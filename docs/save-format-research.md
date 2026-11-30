# GTA VI (Xbox / VIctory) save format: can FurrVI edit money and stats?

Research only, 2026-11-29. No save file, build, backup or `FurrVI\dist` was changed, and the game was not launched.
All work was done on copies in the session scratchpad. The game executable was only read, never patched or run.

## Verdict

**GO for the read-only Save Inspector (built). NO-GO for writing money or stats: the gate test failed, so the edited
save was not used.**

### Gate test result (2026-11-29)

**Setup:**
- Throwaway copy `victory-dev-v2\runs\mac-gate-test-20261129-073953` of the HIGH run.
- In SARC0015, a new `v243` was written from v242:
  - checking box `0x33894998` went 14,595 → 14,596;
  - the last checking-ledger entry went 999,870,769 → 999,870,770 (delta −15,000 → −14,999).
- The file was recompressed with LZ4, and the header checksum and blob 1 were recomputed.
- **The old MAC was kept.**
- It was launched once with the trainer off.

**Result:** the game's next autosave (`v244`, 07:45:54) holds checking **$999,885,769**, from ledger entry **#492**
(delta −3,330). That is neither the edit nor v242's state (entry #494, $999,870,769). It matches the older manual slots
SARC0001/0002.

- **What happened:** the game skipped the edited autosave, continued from an older valid slot, and then overwrote the
  autosave slot with that older state. It gave no message about the save.
- **Most likely cause:** the 32-byte MAC is enforced. Two other causes are not ruled out:
  - the unknown 8 bytes in blob 1;
  - something in the re-encoded LZ4 stream.

  An LZ4 stream re-encoded from unchanged data, with the original MAC, would tell these apart.
- **Confirmed by the player:** no save was picked in the menu. The game went straight in, so the fallback was the game's
  own choice.

**Consequence for a Save Editor:** a rejected edit is not just ignored. The game silently falls back to an older save and
then autosaves over the newer one, so progress is lost. Writing must stay off until the MAC algorithm and key are
recovered: trace the verifier from the ASAV reader at `0x1428d0450`, then rerun this test with a recomputed MAC.

### Before the test

**Conditional GO for a read-only Save Inspector now. NO-GO for writing money or stats until one in-game test passes.**

- **Solved, and checked against real files:**
  - the container;
  - the cipher (decryption works on every story save tried);
  - the compression;
  - the header checksum (recomputed correctly on 12 of 12 files);
  - where money lives. The decrypted data uses the same JSON layout as the PS5 saves.
- **One unknown blocks writing:** a 32-byte keyed MAC at the end of every story-save payload. It is not a plain SHA-256,
  SHA3 or BLAKE2s of any obvious region. The code that checks it has not been found. Nobody knows yet whether the game
  rejects a save whose MAC no longer matches, ignores it, or quietly resets the slot.
- **One in-game test settles it** (see "Gate test" below). It needs the user's go-ahead to launch the game with a
  throw-away profile copy.

## 1. Format

### Folder layout (this part comes from the VIctory emulator, not the game)

`saves\<user>\<container-uuid>\<Name>~<fnv1a64(Name)>\v<N>\{0,1,manifest}`. This layout comes from
`victory-hle\src\modules\xgamesave.rs`.

- **The folder suffix** is the 64-bit FNV-1a hash of the container name. Checked: `SARC0015` gives `f3ad35e1a05a7da0`
  and `Player` gives `333dc56ddffd8ea0`.
- **`v<N>`** is a committed version. The emulator writes `v<N>.new` (unchanged blobs are hard-linked), then renames it.
  Only the highest version that reads is used, and older versions are removed when the folder is next opened.
- **`manifest`** holds only names, each a u32 LE length followed by the bytes: the container name, the display name,
  then the blob names `Save Game Data` (blob `0`) and `Save Game Header` (blob `1`). **It holds no sizes and no
  hashes.** Its bytes are the same in MID v207 and HIGH v236 although their data differs. The emulator itself does not
  check integrity.

### Blob `0`: the `ASAV` container written by the game

| Offset | Meaning (checked on real files) |
|---|---|
| 0x00 | `ASAV` |
| 0x04 | 1 on SARC0001, 2 on the other SARC slots (meaning unknown) |
| 0x08, 0x0C | 1, 3 |
| 0x10 / 0x14 | 0x180 / 0x170. The payload starts at **0x170** |
| 0x18 | stored payload length counted from 0x20 (0 = stored plain). The file size is this rounded up to 16 |
| 0x1C | decompressed size, including the 0x170 header |
| 0x20 | Unix time of the save (for example 2026-11-29 for HIGH v236) |
| 0x28 | UTF-16 title, for example `(Autosave) Company Cars` |
| 0x128 | slot name, for example `SARC0015` |
| 0x150 | 0x10000 on autosave slot 15, 0 on manual slots |
| 0x154 | progress/mission id. The same value is mirrored in blob `1` |
| 0x158 | float, completion %. MID and HIGH are at 70.29; early saves show 0.99, 1.98 and 2.97 |
| 0x15C | slot index (0, 1, 2, 15) |
| **0x160** | **header checksum. It can be recomputed (see §2)** |
| 0x168 | file size |
| 0x170… | payload |

- **Settings and `Player`** are plain: SettingsProfile's payload is readable JSON.
- **Story saves (`SARC00xx`)** store the payload as `XOR(keystream, LZ4(JSAV) ‖ PKCS#7-style pad 1..16 ‖ MAC[32])`.
  - **Encryption:** a fixed-key, fixed-seed counter-mode stream, so every save shares the same keystream. Evidence:
    - all story saves share the same first 76 ciphertext bytes;
    - MID `SARC0015 v207` and `SARC0002 v1` (the same game state) differ by single bytes inside 16-byte blocks, which
      ECB or CBC could not produce;
    - the entropy is about 7.955 bits per byte.
  - **Keystream:** generated by an AES-like table function in `game_scarlett_master.exe` 1.0.2.1. The algorithm and
    RVAs are documented in the MIT-licensed OpenRAGE tree (`tools\asset-port\openrage\src\crates\io\or-io\src\gta6\save_crypto.rs`).
    I wrote an independent Python port that reads the tables from the user's own exe. Its reference block matches, and
    it decrypts HIGH v236, MID v207 and SARC0001 v1. In each case the pad is valid and LZ4 gives `JSAV` version 3,
    1,874,704 bytes, which is 0x1C − 0x170 exactly.
  - **Compression:** standard LZ4 block format.
  - **Plaintext:** `JSAV` v3 is the same container the PS5 editor reads. It has 82 sections (38 + 44), JSON text
    sections, and the same section ids: inventory `0xd3f59a5e`, stats `0x0635cbd9`, ledger `0x6296c122`, vehicles
    `0x7e56d644` (PS5 notes say a checksum protects this one) and version `0x029bbf82`.

### Blob `1`: the "Save Game Header" (296 bytes)

A summary for the load menu:

- `+0x00` = 6;
- `+0x04` = size of blob 0;
- `+0x08` = **8 unknown bytes**, different for every save;
- `+0x10` = timestamp;
- `+0x18` = progress id;
- `+0x1C` = stored length;
- `+0x20` = decompressed size;
- `+0x24` = UTF-16 title.

It copies fields from blob 0's header, so any edit that changes blob 0's size or lengths must update blob 1 to match.
The 8 bytes at +8 are not CRC32, joaat, FNV-1a 64, xxh64, MD5, SHA-1 or SHA-256 of blob 0 or of its parts. Whether the
game checks them is unknown.

### MID versus HIGH

- `SARC0000/0001/0002` and `SettingsProfileSettings` are byte-identical in the MID seed
  (`runs\fox-strong3-impressed-3436-sm-20261127-010748-873`) and in HIGH
  (`runs\trustno1-nvidia-1080p-sm-trainer-20261127-085159-106`).
- Only the autosave `SARC0015` (MID v207, HIGH v236) and `Player` (v45, v53) have moved on.
- The working tree holds 766 slot versions, 150 of them distinct. They all share one keystream (the same cipher prefix).

## 2. Integrity checks

| Check | Where | Can it be recomputed? |
|---|---|---|
| Header checksum @0x160 | blob 0 | **Yes.** The game's own code at `0x1428d0410` zeroes +0x160, then calls `0x144dd1900(hdr, 0x170, seed 0x4BF672ED)`. That function is RAGE joaat over **signed** bytes (`movsx`) with the seed as the starting value. OpenRAGE describes it as plain joaat, which fails on real files; with signed bytes it matches all 12 files in MID and HIGH. |
| Payload pad | inside the decrypted payload | Yes (trivial). |
| 32-byte MAC | the last 32 bytes of the decrypted payload | **No, not yet.** It is keyed: no plain SHA-256, SHA3-256 or BLAKE2s of the JSAV, the LZ4 stream, the body, the header plus body, or blob `1` matches. OpenRAGE's own encoder only reuses the old MAC or writes zeros, and its docs admit no real save was tested against it. The verifier and its key are not found. |
| 8 bytes at blob `1` +8 | header blob | Unknown. |
| Vehicle-record checksum | inside JSAV (PS5 note) | Unknown on Xbox. Stay away from section `0x7e56d644`. |
| Emulator manifest | `manifest` | None (names only). |

**Circumstantial clue (not proof):** the profile in use was imported from `check\saves-rar-449f2f07` and already holds
about $1,000,000,000 in checking (details in §3). That figure is far beyond normal play, which suggests an external edit
that the game accepted. Since then the game has loaded it, spent from it (the last ledger delta is −$15,000) and written
it again through 236 autosaves. If an outside tool made that save, either the MAC was recomputed or the game does not
enforce it. Who made the save, and how, is unknown.

## 3. Where money lives (read on decrypted copies of the user's saves)

The layout is the PS5 one; my notes came from save-garage's docs, and no GPL code was copied.

- **Inventory `0xd3f59a5e`** → `$0x7a47cb05/$0xd3f59a5e/$0x789bdd41[n]`, with 21 entries. Entries 0 and 1 are the two
  protagonists.
  - Each has a main list `$0xfc8f2620` plus sublists `$0x6ebbccb1`, `$0xc500ddf4`, `$0x9098d12e` and `$0x1085013f`.
  - Each list has parallel arrays wrapped as `{"$content":…, "$data":[…]}`:
    - Guids `$0xb4bfeab1`;
    - ParentGuidIndices `$0xc5730137`, which index into ParentGuids `$0xd558e4da`;
    - ItemIds `$0xbe8e255c`;
    - SlotIds `$0x12ae4287`;
    - Quantities `$0xe3fead7a`.
  - The Items registry is `$0xabb1e011`, with entries of the form `(row<<4)|1`.
- **Money** is item `currency_cash` (`0x7C407083`). It sits under a money box, and the box sits under an account.
  - **Account:** `bank_checking` (`0x33D93B8C`), found in the Xbox data.
  - **Boxes:** `0x26457C8E`, `0x33894998`, `0x00fc0216` and `0xdb44180c` were all found. The container slot `0x58DD14DA`
    was found too.
  - **The user's current save:** checking holds $356,175 in box 3 and **667 stacks in box 4** (`0xdb44180c`). Each stack
    holds $1,500,000 (one holds $499,999), for $999,499,999 in all.
  - **Family Savings:** 5k + 95k + 400k + 500k.
- **Checking ledger** is `$0x1e1e8a08` inside section `0x6296c122`.
  - It holds 100 entries, and the last one carries delta `$0xa662d8be` and balance `$0x818f6f6d`.
  - The balance in HIGH is 999,870,769, which is the only other place the bank figure appears.
  - The savings ledger `$0xf4a14422` holds 15 entries; the last balance is 600,000.
- **Stat mirrors 262/274/275:** at index 262/274/275 of the stats values array I found 0, and the balance appears
  nowhere in the stats section as a number. The Xbox mirror is therefore either indexed by stat id (not array position)
  or not kept. **This is unresolved**, and must be settled before writing money.

## 4. What a money edit would have to touch

1. **The JSAV inventory text, edited byte for byte, not re-serialised** (the PS5 notes say the game is sensitive to
   formatting):
   - change the `currency_cash` quantities under checking's own boxes;
   - add rows only together with an Items entry;
   - keep to box capacities, or the game cuts the amount back when it loads.
2. **The last entry of the checking ledger:** its balance, and its delta so the running total adds up.
3. **The stat mirrors** (262 checking, 274 cash + checking, 275 savings on PS5), once they are found on Xbox.
4. **The JSAV section table:** offsets and sizes, plus the trailer and padding.
5. **LZ4 recompression → pad → MAC → XOR.** The MAC is the blocker.
6. **The ASAV header:** +0x18 stored length, +0x1C size, +0x168 file size, then recompute +0x160.
7. **Blob `1`:** +0x04, +0x1C and +0x20, plus the unknown 8 bytes at +8.
8. **A new emulator version folder** `v<N+1>` holding a matching `manifest`. Older versions are kept until the emulator
   prunes them, so do not hand-edit `v<N>` in place.

Stats work the same way, through the stats section (`0x0635cbd9`). The PS5 editor marks most stats as safe, but the story,
heist, script-state and vehicle sections as dangerous.

## 5. Risk to a save

- **If the MAC is enforced:** the slot is refused, shown as corrupt, or (worst case) overwritten with defaults at the next
  autosave. Only a backup recovers it.
- **If the MAC is not enforced:** the main risk is logic. For example:
  - money above box capacity is cut back when the save loads;
  - stacks that show but cannot be spent (PS5 issues #3 and #8);
  - the game stalling on payments when there are many stacks (PS5 issue #21 saw this with 3,218 stacks).

  This save already has 667 stacks and works, by the user's own play.
- **Version lock:** the RVAs and tables are measured for `game_scarlett_master.exe` **1.0.2.1** only. The tool must
  check that the reference block matches and refuse on any other build.
- **Autosaves:** HIGH plays straight from its data folder and autosaves into SARC0015. An edit made while the game runs
  would be overwritten, or would race the game's own writes.

## 6. Recommended launcher Save Editor

Build it in two stages.

**Stage A: Save Inspector (read only, safe now).**
- Rust, in `src-tauri\src\saves`. Write it from the algorithm notes, not by copying GPL code; OpenRAGE is MIT, so its
  constants and algorithm can be credited.
- Steps: read the exe tables and refuse if the reference block does not match → decrypt → LZ4 → JSAV → show for each slot:
  - checking, savings and cash per protagonist;
  - the last ledger balances;
  - completion % and title.
- Reads files only, and writes nothing.

**Stage B: Money and Stats editor (behind the gate test).**
1. Refuse while the game or emulator is running, because HIGH autosaves into its data folder.
2. **Back up first**, using the existing `saves::backup`, so the whole container is backed up.
3. Copy the slot to a staging folder and make every edit in that copy.
4. Apply the edits byte for byte, then rebuild in this order: JSAV → LZ4 → pad → MAC → XOR → ASAV header → checksum →
   blob 1.
5. **Verify** before installing:
   - decrypt the staged file again and check it parses;
   - check that the new balances read back;
   - check that the ledger and mirrors agree;
   - check that the checksum matches;
   - check that every byte outside the edited values is unchanged.
6. Install it as a new `v<N+1>` through the same versioning rules as the emulator. Keep a one-click restore.
7. Limits:
   - keep checking inside its own boxes, adding stacks only in box 4 (which this save already uses);
   - cap the number of stacks;
   - keep cash ≤ 20,000.
   - Write nothing to the story, heist, script-state or vehicle sections.

**Gate test.** It needs the user's OK to launch the game, and must use a disposable profile copy, never the real one.

1. Take a copy of `SARC0002` (a manual slot) in a throw-away run folder.
2. Change one quantity by $1, recompute everything except the MAC, and keep the old MAC.
3. Load it.
   - **If it loads and shows the new balance:** the MAC is not enforced, and Stage B can go ahead.
   - **If it is refused or reset:** the MAC key must be found first, by tracing the "security singleton" that checks it
     (search outwards from the ASAV reader at `0x1428d0450`).

The same test also tells whether blob `1`'s +8 field matters: run it once with blob 1 updated and once left unchanged.

## Reproduction (scratchpad, not in the repo)

The scripts are in
`C:\Users\dev\AppData\Local\Temp\claude\77e11fc6474ed851\e7f8ff3c-d8fa-4db5-bcd8-831e38dc72c3\scratchpad\tools\`:

- `asav.py`: decrypt, LZ4 and JSAV. It writes only to the output folder you give it.
- `hck2.py`: checksum check.
- `money2.py`: balance reader.
- `cmp.py` and `diffb.py`: comparing ciphertexts.

The copies they ran on are in `…\scratchpad\{mid,high}\`. The scratchpad can be cleared, so move anything worth keeping.
