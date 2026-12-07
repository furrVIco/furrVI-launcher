-- The Marketplace catalog: every item the launcher lists, read by anyone (signed in or not), written only from the
-- dashboard / SQL editor (no insert, update or delete policy, so the launcher can't change it). Safe to run more than
-- once: the items below are upserted by id, so running it again puts them back as written here.
--
-- images: in-game shots, the first one the cover. A path starting with / is a picture shipped inside the launcher
-- (public/assets/...); a full https:// URL (a public Storage bucket, a GitHub release) works too.
-- focus / zoom: the cover's framing. focus is the item's middle in the cover shot ("x% y%" of the picture), which the
-- cover centres on; zoom > 1 zooms in, so a car small in its shot fills more of the card with the scene still around it.
-- sort: the featured carousel's order (low first). published = false hides an item without deleting it.

create table if not exists public.market_items (
  id          text primary key check (id ~ '^[a-z0-9][a-z0-9-]{1,63}$'),
  name        text not null,
  tagline     text not null default '',
  category    text not null check (category in ('vehicles', 'emotes', 'clothing')),
  brand       text not null default '',
  tags        text[] not null default '{}',
  version     text not null default '1.0',
  size_mb     integer not null default 0 check (size_mb >= 0),
  updated     date not null default current_date,
  downloads   integer not null default 0 check (downloads >= 0),
  author      text not null default 'FurrVI',
  colors      text[] not null default array['#7c5cff', '#b221aa'] check (array_length(colors, 1) = 2),
  monogram    text not null default '',
  description text not null default '',
  includes    text[] not null default '{}',
  builds      text[] not null default array['HIGH', 'MAX', 'ASTRA'],
  featured    boolean not null default false,
  images      text[] not null default '{}',
  focus       text,
  zoom        real check (zoom is null or zoom between 1 and 3),
  sort        integer not null default 100,
  published   boolean not null default true,
  created_at  timestamptz not null default now()
);

alter table public.market_items add column if not exists zoom real check (zoom is null or zoom between 1 and 3);

alter table public.market_items enable row level security;

drop policy if exists "market items: read published" on public.market_items;
create policy "market items: read published" on public.market_items
  for select to anon, authenticated using (published);

revoke all on public.market_items from anon, authenticated;
grant select on public.market_items to anon, authenticated;

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, focus, zoom, sort)
values
  ('lamborghini-aventador-svj', 'Lamborghini Aventador SVJ', 'Lamborghini',
   'The V12 flagship in white and carbon, with its full aero kit.', 'vehicles',
   array['Supercar', 'Carbon aero', 'New'], '1.0', 884, '2026-12-07', 1260, 'FurrVI', array['#e5e7eb', '#ef4444'], 'SVJ',
   'The Aventador SVJ in white with carbon aero: the rear wing, the louvred engine cover, the diffuser fins and the Y-shaped lights, inside and out. It keeps the replaced car''s handling, lights and damage.',
   array['Body, interior and wheels', 'Carbon wing, diffuser and engine cover', 'Y-shaped head and tail lights', 'SVJ livery'],
   array['HIGH', 'MAX', 'ASTRA'], true,
   array['/assets/marketplace/svj/4.webp', '/assets/marketplace/svj/5.webp', '/assets/marketplace/svj/2.webp', '/assets/marketplace/svj/1.webp', '/assets/marketplace/svj/3.webp'],
   '51% 64%', 1.7, 10),

  ('real-madrid-mbappe-shirt', 'Mbappé Real Madrid Shirt', 'Real Madrid',
   'The white home shirt with MBAPPÉ 10 on the back.', 'clothing',
   array['Football', 'Shirt', 'New'], '1.0', 3, '2026-12-07', 2140, 'FurrVI', array['#f8fafc', '#ec4899'], 'MBAPPÉ 10',
   'Real Madrid''s white home shirt with the crest, the Emirates FLY BETTER sponsor, the pink and green trim, and MBAPPÉ 10 printed on the back. Put it on from the FurrVI menu: it takes the place of the shirt you''re wearing.',
   array['Home shirt with crest and sponsor', 'MBAPPÉ 10 on the back', 'Wear it from the FurrVI menu'],
   array['HIGH', 'MAX', 'ASTRA', 'POTATO'], true,
   array['/assets/marketplace/rm-mbappe/1.webp', '/assets/marketplace/rm-mbappe/2.webp'],
   '39% 52%', 1.8, 20),

  ('dodge-charger-hellcat', 'Dodge Charger SRT Hellcat', 'Dodge',
   'Supercharged muscle with a full light and sound setup.', 'vehicles',
   array['Muscle', 'Custom lights'], '1.0', 912, '2026-12-05', 4820, 'FurrVI', array['#e11d2e', '#ff4d4d'], 'HELLCAT',
   'The Charger SRT Hellcat with its own lights, interior and exhaust. It replaces a muscle car in the game, keeps the game''s handling model and works with every livery slot.',
   array['Body, interior and wheels', 'Working tail and brake lights', 'Four liveries', 'Handling tuned for the replaced car'],
   array['HIGH', 'MAX', 'ASTRA'], true,
   array['/assets/marketplace/hellcat/1.webp', '/assets/marketplace/hellcat/2.webp'],
   '46% 66%', 1.3, 30),

  ('dodge-charger-hellcat-sound', '2020 Dodge Charger Hellcat Sound Mod', 'Dodge',
   'The supercharged HEMI V8''s whine and roar.', 'vehicles',
   array['Sound mod', 'Supercharged V8', 'New'], '1.0', 38, '2026-12-07', 1890, 'FurrVI', array['#e11d2e', '#f97316'], 'HEMI',
   'The sound of the 2020 Charger SRT Hellcat''s supercharged 6.2-litre HEMI V8: the supercharger whine, the cold-start bark, the crackle off the throttle and the exhaust from idle to redline.',
   array['Idle, rev and redline sounds', 'Supercharger whine', 'Pops and crackles off the throttle', 'Made for the Dodge Charger SRT Hellcat'],
   array['HIGH', 'MAX', 'ASTRA', 'POTATO'], false,
   array['/assets/marketplace/hellcat-sound/1.webp'],
   '45% 55%', null, 35),

  ('porsche-911-gt3-rs', 'Porsche 911 GT3 RS', 'Porsche',
   'Track-focused 911 with the full aero kit.', 'vehicles',
   array['Sports', 'Aero'], '1.0', 756, '2026-12-03', 6310, 'FurrVI', array['#ff7a1a', '#ffb547'], 'GT3 RS',
   'The 911 GT3 RS with its swan-neck wing, louvred arches and a detailed cabin. It replaces a sports car and keeps its handling, lights and damage.',
   array['Body, interior and wheels', 'Wing and aero parts', 'Three liveries', 'Working lights'],
   array['HIGH', 'MAX', 'ASTRA'], true,
   array['/assets/marketplace/gt3rs/1.webp', '/assets/marketplace/gt3rs/2.webp', '/assets/marketplace/gt3rs/3.webp', '/assets/marketplace/gt3rs/4.webp'],
   '39% 66%', 1.5, 40),

  ('nissan-gt-r', 'Nissan GT-R', 'Nissan',
   'The widebody R35 in satin black and the FurrVI livery.', 'vehicles',
   array['Sports', 'Widebody', 'FurrVI livery'], '1.1', 688, '2026-12-06', 7240, 'FurrVI', array['#b221aa', '#7c5cff'], 'GT-R',
   'The R35 GT-R on a widebody kit with a big GT wing, in satin black with the purple FurrVI livery. It replaces a sports car and keeps its handling, lights and damage.',
   array['Body, interior and wheels', 'Widebody kit and GT wing', 'FurrVI livery', 'Working lights'],
   array['HIGH', 'MAX', 'ASTRA'], false,
   array['/assets/marketplace/gtr/1.webp', '/assets/marketplace/gtr/2.webp', '/assets/marketplace/gtr/3.webp'],
   '46% 67%', 2.2, 50),

  ('mercedes-amg-gt63s', 'Mercedes-AMG GT63 S Coupé', 'Mercedes-AMG',
   'Four-door grand tourer with native lighting.', 'vehicles',
   array['Grand tourer', 'Native lights'], '1.0', 842, '2026-11-30', 3975, 'FurrVI', array['#2dd4bf', '#93c5fd'], 'GT63 S',
   'The AMG GT63 S four-door coupé, lit by the game''s own lights so it sits naturally in every scene. It replaces a sedan and keeps the game''s handling.',
   array['Body, interior and wheels', 'Native head and tail lights', 'Two liveries'],
   array['HIGH', 'MAX', 'ASTRA'], false,
   array['/assets/marketplace/gt63/1.webp', '/assets/marketplace/gt63/2.webp'],
   '38% 64%', 1.4, 60),

  ('fortnite-emotes', 'Fortnite Emotes Pack', 'Emotes',
   'Dance on the streets with a wheel of emotes.', 'emotes',
   array['Animations', 'Emote wheel'], '1.0', 214, '2026-12-06', 9120, 'FurrVI', array['#38bdf8', '#f472b6'], 'EMOTES',
   'A pack of emotes for your character, played from an emote wheel in the FurrVI menu. Emotes stop as soon as you move, so they never get in the way.',
   array['30 emotes', 'Emote wheel in the FurrVI menu', 'Bind any emote to a key'],
   array['HIGH', 'MAX', 'ASTRA', 'POTATO'], true,
   array['/assets/marketplace/emotes/1.webp', '/assets/marketplace/emotes/2.webp', '/assets/marketplace/emotes/3.webp', '/assets/marketplace/emotes/4.webp', '/assets/marketplace/emotes/5.webp'],
   '48% 66%', 1.3, 70)
on conflict (id) do update set
  name = excluded.name, brand = excluded.brand, tagline = excluded.tagline, category = excluded.category,
  tags = excluded.tags, version = excluded.version, size_mb = excluded.size_mb, updated = excluded.updated,
  downloads = excluded.downloads, author = excluded.author, colors = excluded.colors, monogram = excluded.monogram,
  description = excluded.description, includes = excluded.includes, builds = excluded.builds,
  featured = excluded.featured, images = excluded.images, focus = excluded.focus,
  zoom = excluded.zoom, sort = excluded.sort;
