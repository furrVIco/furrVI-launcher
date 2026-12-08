-- Marketplace: the ported cars, the Hellcat sound and the shirt as format-2 packs (launcher 1.0.58+), 2026-12-07.
--
-- Run only once launcher 1.0.58 is out and every pack below is uploaded to the private market-packs bucket as
-- <item id>/<file name>. Older launchers refuse a format-2 pack with "This pack needs a newer launcher".
-- Format 2 lets items share game files: the cars all change their own rows of levels.rpf, the Hellcat and the
-- shirt both change data.rpf, the GT-R and the SVJ both change ttdb_vehicles.ttpf.

update public.market_items set pack = 'nissan-gt-r/nissan-gt-r-1.0.fvpack',
       pack_sha256 = 'ce3ecd0fee73f1adfb11b550183ff5865ea1c319cce7e6a434086ef582818747', pack_size = 7188906, size_mb = 7
 where id = 'nissan-gt-r';

update public.market_items set pack = 'porsche-911-gt3-rs/porsche-911-gt3-rs-1.0.fvpack',
       pack_sha256 = '175e6500ce23f6c6f7b6c8e29886e0a9b71664ad7b7e0b4183c845fa39d9897a', pack_size = 14721997, size_mb = 15
 where id = 'porsche-911-gt3-rs';

update public.market_items set pack = 'mercedes-amg-gt63s/mercedes-amg-gt63s-1.0.fvpack',
       pack_sha256 = '96ac51aa24010eeeec37cdd842210ffd4149c3fe8f71f0d2a223151748e1487c', pack_size = 9840454, size_mb = 10
 where id = 'mercedes-amg-gt63s';

update public.market_items set pack = 'dodge-charger-hellcat/dodge-charger-hellcat-1.0.fvpack',
       pack_sha256 = '1311e3188ea6605d7f45991640ee2e79513a9eaa9805fa8afd312a06760da0e1', pack_size = 11870079, size_mb = 12
 where id = 'dodge-charger-hellcat';

update public.market_items set pack = 'dodge-charger-hellcat-sound/dodge-charger-hellcat-sound-1.0.fvpack',
       pack_sha256 = '58bc6e085b9363dad26420f9147ff98c6da5bcd988ba9e724745714a3818ba55', pack_size = 783388, size_mb = 1
 where id = 'dodge-charger-hellcat-sound';

update public.market_items set pack = 'lamborghini-aventador-svj/lamborghini-aventador-svj-1.0.fvpack',
       pack_sha256 = '4840c0527f8c5e16ccb02e6ba57aeb0bffec81fb3eddb682f6a9df78e226e833', pack_size = 9012698, size_mb = 9
 where id = 'lamborghini-aventador-svj';

-- The shirt moves to its format-2 pack (data.rpf ranges + one decoration texture), so it installs beside the Hellcat.
-- A player who installed 1.0 keeps it; Remove + Install moves them to 1.1.
update public.market_items set pack = 'real-madrid-mbappe-shirt/real-madrid-mbappe-shirt-1.1.fvpack',
       pack_sha256 = '77c28cf3538a8cffa0493d4539034c9a1e9b168ea11b984641a9b1898e17b693', pack_size = 2883094, size_mb = 3
 where id = 'real-madrid-mbappe-shirt';

-- The emotes: the six ported emotes launchers before 1.0.58 put into every game. Players who had them keep them (the
-- launcher takes them in as this item, installed); everyone else gets them from the Marketplace. The text says what
-- the pack really holds (it promised 30 emotes, a wheel and key binds, which don't exist).
update public.market_items set pack = 'fortnite-emotes/fortnite-emotes-1.0.fvpack',
       pack_sha256 = 'b1483987a24ec6a9dc0bdb48a87aeec2ff4f800bce83f698b63be9d649c24e97', pack_size = 1804970, size_mb = 2,
       tagline = 'Six dance emotes for your character.',
       description = 'Take the L, Billy Bounce, Twerk, Flippin'' Sexy, Flippin'' Incredible and Behold, ported to GTA VI and played from the Animations page of the FurrVI menu. Turn Loop on to keep one going.',
       includes = array['6 emotes', 'In the FurrVI menu: Animations', 'Loop any emote'],
       tags = array['Animations', 'Dances']
 where id = 'fortnite-emotes';
