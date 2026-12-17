-- Marketplace, 2026-12-17: the Honda Civic Coupe '94 (format-2 pack, its own rows of levels.rpf). Run after the pack
-- is uploaded to market-packs as honda-civic-coupe-94/honda-civic-coupe-94-1.0.fvpack. Safe to rerun.

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('honda-civic-coupe-94', 'Honda Civic Coupe ''94', 'Honda', 'The ''94 Civic coupe.', 'vehicles', array['JDM', 'Coupe', 'New'], '1.0', 11, '2026-12-17', 0, 'FurrVI',
   array['#dc2626', '#f97316'], 'EG',
   'Honda Civic Coupe ''94, inside and out. It replaces the Karin Futo and keeps its handling, lights and damage.',
   array['Body, interior and wheels'], array['HIGH', 'MAX', 'ASTRA'], false, '{}', 26)
on conflict (id) do nothing;
update public.market_items set pack = 'honda-civic-coupe-94/honda-civic-coupe-94-1.0.fvpack', pack_sha256 = 'b4d3973d93e3ae8965614e96464e1b883ffcc10835c283131f738788e0cd1c4b', pack_size = 11272447, size_mb = 11, published = true
 where id = 'honda-civic-coupe-94';
