-- Marketplace, 2026-12-13: six more ported cars (format-2 packs, each its own rows of levels.rpf; the M4 and Huracan also
-- one ttdb_vehicles texture each). Run after the packs are uploaded to market-packs as <id>/<id>-1.0.fvpack. Safe to rerun.

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('bmw-m4-f82', 'BMW M4 F82', 'BMW', 'The F82 M4 coupe.', 'vehicles', array['Sport', 'Coupe', 'New'], '1.0', 7, '2026-12-13', 0, 'FurrVI',
   array['#1e3a8a', '#38bdf8'], 'M4',
   'BMW M4 F82, inside and out. It replaces the Willard and keeps its handling, lights and damage.',
   array['Body, interior and wheels'], array['HIGH', 'MAX', 'ASTRA'], false, '{}', 20)
on conflict (id) do nothing;
update public.market_items set pack = 'bmw-m4-f82/bmw-m4-f82-1.0.fvpack', pack_sha256 = 'd2aa01f32cf2f63e4819ec55321310fb884cd7efbdda060867ca26a40262c231', pack_size = 7351072, size_mb = 7, published = true
 where id = 'bmw-m4-f82';

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('bmw-m3-e46', 'BMW M3 E46', 'BMW', 'The classic E46 M3.', 'vehicles', array['Classic', 'Coupe', 'New'], '1.0', 10, '2026-12-13', 0, 'FurrVI',
   array['#334155', '#60a5fa'], 'M3',
   'BMW M3 E46, inside and out. It replaces the Karin Sultan and keeps its handling, lights and damage.',
   array['Body, interior and wheels'], array['HIGH', 'MAX', 'ASTRA'], false, '{}', 21)
on conflict (id) do nothing;
update public.market_items set pack = 'bmw-m3-e46/bmw-m3-e46-1.0.fvpack', pack_sha256 = 'a6142c9936e64023d0b3889c49a5f3a0cea6bdcbfd625c1b21eb69112756a2f4', pack_size = 10070781, size_mb = 10, published = true
 where id = 'bmw-m3-e46';

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('lamborghini-huracan-performante', 'Lamborghini Huracan Performante', 'Lamborghini', 'The track-focused Huracan.', 'vehicles', array['Supercar', 'V10', 'New'], '1.0', 9, '2026-12-13', 0, 'FurrVI',
   array['#65a30d', '#facc15'], 'HP',
   'Lamborghini Huracan Performante, inside and out. It replaces the Grotti Itali RSX and keeps its handling, lights and damage.',
   array['Body, interior and wheels'], array['HIGH', 'MAX', 'ASTRA'], false, '{}', 22)
on conflict (id) do nothing;
update public.market_items set pack = 'lamborghini-huracan-performante/lamborghini-huracan-performante-1.0.fvpack', pack_sha256 = '1b81ddeec20c0987f1d838fab4d30e63c8b11887d110826cd59fbba9d1329542', pack_size = 8630564, size_mb = 9, published = true
 where id = 'lamborghini-huracan-performante';

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('koenigsegg-regera', 'Koenigsegg Regera', 'Koenigsegg', 'The Swedish megacar.', 'vehicles', array['Hypercar', 'New'], '1.0', 7, '2026-12-13', 0, 'FurrVI',
   array['#111827', '#f97316'], 'RG',
   'Koenigsegg Regera, inside and out. It replaces the Truffade Thrax and keeps its handling, lights and damage.',
   array['Body, interior and wheels'], array['HIGH', 'MAX', 'ASTRA'], false, '{}', 23)
on conflict (id) do nothing;
update public.market_items set pack = 'koenigsegg-regera/koenigsegg-regera-1.0.fvpack', pack_sha256 = '5150b0b15f2f010aa0f1c18bc1f2bc0e638595d81ded2c1491313dee3b2b06fd', pack_size = 6916017, size_mb = 7, published = true
 where id = 'koenigsegg-regera';

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('chevrolet-corvette-c7', 'Chevrolet Corvette C7', 'Chevrolet', 'The C7 Corvette.', 'vehicles', array['Sport', 'V8', 'New'], '1.0', 9, '2026-12-13', 0, 'FurrVI',
   array['#7f1d1d', '#ef4444'], 'C7',
   'Chevrolet Corvette C7, inside and out. It replaces the Grotti Carbonizzare and keeps its handling, lights and damage.',
   array['Body, interior and wheels'], array['HIGH', 'MAX', 'ASTRA'], false, '{}', 24)
on conflict (id) do nothing;
update public.market_items set pack = 'chevrolet-corvette-c7/chevrolet-corvette-c7-1.0.fvpack', pack_sha256 = '7cf66bf864000ee626996a8c76c0f371a7540baf3450954154d098b0436debee', pack_size = 9042109, size_mb = 9, published = true
 where id = 'chevrolet-corvette-c7';

insert into public.market_items
  (id, name, brand, tagline, category, tags, version, size_mb, updated, downloads, author, colors, monogram,
   description, includes, builds, featured, images, sort)
values
  ('toyota-supra', 'Toyota GR Supra', 'Toyota', 'The fifth-generation Supra.', 'vehicles', array['JDM', 'Sport', 'New'], '1.0', 10, '2026-12-13', 0, 'FurrVI',
   array['#9a3412', '#fb923c'], 'GR',
   'Toyota GR Supra, inside and out. It replaces the Pfister Comet Retro and keeps its handling, lights and damage.',
   array['Body, interior and wheels'], array['HIGH', 'MAX', 'ASTRA'], false, '{}', 25)
on conflict (id) do nothing;
update public.market_items set pack = 'toyota-supra/toyota-supra-1.0.fvpack', pack_sha256 = 'dc635571f08d7f1d82e52a532611dfb8872f4814b81d22be742e196abb396861', pack_size = 10170008, size_mb = 10, published = true
 where id = 'toyota-supra';
