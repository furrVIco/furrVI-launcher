-- Marketplace, 2026-12-13: the Ford Mustang GT (format-2 pack, its own rows of levels.rpf; launcher 1.0.58+) and the
-- "mods" category taken off the store. Run after the pack is uploaded to the private market-packs bucket as
-- ford-mustang-gt/ford-mustang-gt-1.0.fvpack. Safe to run more than once.

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('ford-mustang-gt', 'Ford Mustang GT', 'Ford',
   'The S650 Mustang GT, with its body kit.', 'vehicles',
   array['Muscle', 'V8', 'New'], '1.0', 9, '2026-12-13', 0, 'FurrVI', array['#1f2937', '#ef4444'], 'GT',
   'The Ford Mustang GT, inside and out. It replaces the Bravado Banshee and keeps its handling, lights and damage.',
   array['Body, interior and wheels', 'Body kit', 'Mustang lights and grille pony'],
   array['HIGH', 'MAX', 'ASTRA'], true, '{}', 5)
on conflict (id) do nothing;

update public.market_items set pack = 'ford-mustang-gt/ford-mustang-gt-1.0.fvpack',
       pack_sha256 = '291096337769ad5395e636a53b3cc5d0ccbfdd2fa4b4f26e87ab7c34ebadcde6', pack_size = 9196276, size_mb = 9,
       published = true, images = array['/assets/marketplace/mustang/1.webp'], focus = '46% 72%', zoom = 1.6
 where id = 'ford-mustang-gt';

-- Mods off the store (owner's call): unpublished, not deleted, so gifts and installs stay on record and
-- `update public.market_items set published = true where category = 'mods';` brings them back.
update public.market_items set published = false where category = 'mods';
