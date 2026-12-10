-- Marketplace: mods (pack format 3, launcher 1.0.60+), 2026-12-09.
--
-- Run only once launcher 1.0.60 is out and every pack below is uploaded to the private market-packs bucket as
-- <item id>/<file name> (FurrVI-dev\market\packs, made by make_mod_pack.py). Launchers before 1.0.60 don't know the
-- "mods" category and skip these items, so they never try a format-3 pack.
--
-- Mods change no game file: the launcher keeps them in its own folder and loads the ones turned on at each Play (MAX,
-- ASTRA and POTATO). Each is listed with its own author; the packs hold their licences (and the GPL ones their source).
-- Menyoo DX12's core may not be passed on, so its pack holds only FurrVI's settings: the launcher downloads the
-- official v3.5.0 release from its GitHub page on the player's PC, checked by SHA-256.
--
-- Covers ship inside the launcher (public/assets/marketplace/<item id>/1.webp), so they show from 1.0.60 on.

alter table public.market_items drop constraint if exists market_items_category_check;
alter table public.market_items add constraint market_items_category_check
  check (category in ('vehicles', 'emotes', 'clothing', 'mods'));

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, focus, zoom, sort,
   pack, pack_sha256, pack_size)
values
  ('kerosene', 'Kerosene', 'ACDevkit',
   'A story-mode menu: spawn, teleport, noclip, freecam and more.', 'mods',
   array['Menu', 'Trainer', 'Alpha'], '0.10.1-alpha', 3, '2026-12-09', 0, 'ACDevkit', array['#f97316', '#facc15'], 'KR',
   'Kerosene is a full story-mode menu on the ViceHook SDK: spawn cars and people, teleport, ghost mode, noclip, freecam, first person, bodyguards and more. Its keys are set on the Mods page (Page Up opens it); the ` key opens its console.',
   array['Kerosene menu (Page Up)', 'Ghost, noclip, first person and clean keys', 'ViceHook, which loads its addons'],
   array['MAX', 'ASTRA', 'POTATO'], false, array['/assets/marketplace/kerosene/1.webp'], null, null, 200,
   'kerosene/kerosene-0.10.1-alpha.fvpack', 'aa69076172c60fef709e619d02ab34a3a9e94ac0b9bc1636dddc1dc0ebe64ec5', 2522395),

  ('spotify-radio', 'Spotify Radio', 'Yannam-Builds',
   'Your PC''s music on the car radio.', 'mods',
   array['Kerosene addon', 'Music'], '0.7', 1, '2026-12-09', 0, 'Yannam-Builds', array['#1db954', '#0f172a'], 'SR',
   'Switch the car radio off and whatever plays on Windows takes over: Spotify, a browser tab, VLC, anything in Windows'' media controls, with a player card on screen. A Kerosene addon: needs Kerosene installed and on. Its settings are in Kerosene''s menu.',
   array['Music from any Windows player', 'Player card with cover and progress', 'Needs Kerosene'],
   array['MAX', 'ASTRA', 'POTATO'], false, array['/assets/marketplace/spotify-radio/1.webp'], null, null, 210,
   'spotify-radio/spotify-radio-0.7.fvpack', '7ad778843900906a6931943470a3c387a6b79065f46ffc28aeef2667ead81e07', 134877),

  ('protagonist-swap', 'Protagonist Swap', 'Sweet-Victory',
   'Lucia or Jason plays as a side character.', 'mods',
   array['Characters', 'Alpha'], 'alpha-2.1-furrvi1', 1, '2026-12-09', 0, 'Sweet-Victory', array['#ec4899', '#6366f1'], 'PS',
   'Pick who Lucia and Jason play as, from the game''s side characters, with their outfits. Opens on F5 (set another key on the Mods page). FurrVI''s build only adds that key setting. Don''t use it with Menyoo''s Wear Appearance mode.',
   array['Swap menu (F5, or RB + D-pad Right)', 'Side characters and their outfits', 'Source included (GPL-3)'],
   array['MAX', 'ASTRA', 'POTATO'], false, array['/assets/marketplace/protagonist-swap/1.webp'], null, null, 220,
   'protagonist-swap/protagonist-swap-alpha-2.1-furrvi1.fvpack', '532f39f42f4040cdb252ffa93428a360ec2fe289e8f8ea32f8473d262eedd26a', 310213),

  ('open-all-interiors', 'Open All Interiors', 'AvixWinner',
   'Walk into locked buildings and interiors.', 'mods',
   array['World', 'VISE script'], '1', 3, '2026-12-09', 0, 'AvixWinner', array['#0ea5e9', '#a855f7'], 'OAI',
   'Opens the game''s locked doors and interiors, with teleports to each. A Luau script on the VISE script runtime (included): open VISE''s menu (Home, set on the Mods page), then Extensions, Open Access.',
   array['Hundreds of interiors opened', 'Teleports in the VISE menu', 'VISE 0.3.2 runtime'],
   array['MAX', 'ASTRA', 'POTATO'], false, array['/assets/marketplace/open-all-interiors/1.webp'], null, null, 230,
   'open-all-interiors/open-all-interiors-1.fvpack', '107e2fb1d382cd9b0c6ca4114ae1a062b1c74132ef6d5b49b257ca43083ba95a', 3030677),

  ('ai-npcs', 'AI NPCs', 'AvixWinner',
   'Talk to anyone on the street and they answer.', 'mods',
   array['AI', 'Voice', 'VISE script'], '1', 33, '2026-12-09', 0, 'AvixWinner', array['#22d3ee', '#f43f5e'], 'AI',
   'Walk up to someone, hold the talk key and speak: they answer in their own voice and can follow you or put their hands up. Uses your own Gemini key (and an ElevenLabs key for voices), set on the Mods page and kept on your PC. The helper starts and stops with the game.',
   array['Voice chat with people on the street', 'Your own Gemini / ElevenLabs keys', 'VISE 0.3.2 runtime'],
   array['MAX', 'ASTRA', 'POTATO'], false, array['/assets/marketplace/ai-npcs/1.webp'], null, null, 240,
   'ai-npcs/ai-npcs-1.fvpack', 'a6dc5ba9b410152d278f61f0f002c72f72a09754442492a113d1c15109ca2a2d', 33415943),

  ('menyoo-dx12', 'Menyoo DX12', 'joeplenty',
   'The classic trainer and spooner, with co-op.', 'mods',
   array['Menu', 'Trainer', 'Spooner'], '3.5.0', 80, '2026-12-09', 0, 'joeplenty', array['#8b5cf6', '#14b8a6'], 'MY',
   'Menyoo''s menu for GTA VI: player, vehicle, weapons, teleport, world, an object spooner and its own online co-op. Downloaded from its official release page by the launcher. Opens on Page Down (set on the Mods page, with the mode and the Chaos & Fun Pack).',
   array['Trainer, Online co-op or both', 'Object spooner', 'Optional Chaos & Fun Pack'],
   array['MAX', 'ASTRA', 'POTATO'], false, array['/assets/marketplace/menyoo-dx12/1.webp'], null, null, 250,
   'menyoo-dx12/menyoo-dx12-3.5.0.fvpack', '70792b8919d6cbc63ea0de54855b2834be23f52208303d5ef46955c79cfd8811', 902)
on conflict (id) do update set
  name = excluded.name, brand = excluded.brand, tagline = excluded.tagline, category = excluded.category,
  tags = excluded.tags, version = excluded.version, size_mb = excluded.size_mb, updated = excluded.updated,
  author = excluded.author, colors = excluded.colors, monogram = excluded.monogram,
  description = excluded.description, includes = excluded.includes, builds = excluded.builds,
  featured = excluded.featured, images = excluded.images, focus = excluded.focus, zoom = excluded.zoom,
  sort = excluded.sort, pack = excluded.pack, pack_sha256 = excluded.pack_sha256, pack_size = excluded.pack_size;
