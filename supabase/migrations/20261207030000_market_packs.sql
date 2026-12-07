-- Marketplace downloads. Run after 20261207020000_market_gifts.sql. Safe to run more than once.
--
-- An item's pack (what the launcher downloads and patches the game with) lives in the PRIVATE storage bucket
-- market-packs, as <item id>/<file>. Nobody can list or read it except through the policy below: an account may read
-- (and so get a signed download URL for) only the packs of items it owns; the FurrVI account all of them. Upload packs
-- from the dashboard (Storage > market-packs); the launcher never writes there.

alter table public.market_items add column if not exists pack text;          -- path in market-packs, null = no download yet
alter table public.market_items add column if not exists pack_sha256 text;   -- the launcher checks the download against it
alter table public.market_items add column if not exists pack_size bigint;

insert into storage.buckets (id, name, public, file_size_limit)
values ('market-packs', 'market-packs', false, 104857600)
on conflict (id) do update set public = false;

drop policy if exists "market packs: owners read" on storage.objects;
create policy "market packs: owners read" on storage.objects
  for select to authenticated
  using (
    bucket_id = 'market-packs'
    and (
      public.is_market_admin()
      or exists (
        select 1 from public.market_entitlements e
         where e.user_id = (select auth.uid()) and e.item_id = (storage.foldername(name))[1]
      )
    )
  );

-- The Mbappé shirt (2.9 MB pack: data.rpf records + the jersey texture in decorations_0_3.ttpf).
update public.market_items
   set pack = 'real-madrid-mbappe-shirt/real-madrid-mbappe-shirt-1.0.fvpack',
       pack_sha256 = 'badd9019b561f8f6515919ba7a040c20d0b2c2061d401f6945c97dd2f0ddd507',
       pack_size = 2970145,
       size_mb = 3
 where id = 'real-madrid-mbappe-shirt';
