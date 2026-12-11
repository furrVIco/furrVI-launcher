-- Marketplace: free items, 2026-12-10. Run after 20261210010000_market_downloads.sql. Safe to run more than once.
--
-- An item with free = true is unlocked for every signed-in account without a gift: it is in market_state's `owned`,
-- its pack can be downloaded, and its install counts. Every item in the "mods" category starts free (Open All
-- Interiors, the menu, the radio and the rest); vehicles, emotes and clothing stay locked until FurrVI gifts them.
-- No launcher update needed: the launcher already unlocks whatever `owned` lists.

alter table public.market_items add column if not exists free boolean not null default false;

update public.market_items set free = true where category = 'mods' and not free;

-- True when `item` is a published free item.
create or replace function public.market_item_free(item text)
returns boolean
language sql
stable
security definer
set search_path = ''
as $$
  select exists (select 1 from public.market_items i where i.id = item and i.free and i.published);
$$;
revoke all on function public.market_item_free(text) from public, anon;
grant execute on function public.market_item_free(text) to authenticated;

-- What I can install and what's waiting for me: `owned` = my gifted items plus every free one.
create or replace function public.market_state()
returns jsonb
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
  admin boolean := public.is_market_admin();
begin
  if me is null then raise exception 'not signed in'; end if;
  return jsonb_build_object(
    'admin', admin,
    'owned', coalesce((
      select jsonb_agg(o.item_id)
        from (select e.item_id from public.market_entitlements e where e.user_id = me
              union
              select i.id from public.market_items i where i.free and i.published) o), '[]'::jsonb),
    'gifts', coalesce((
      select jsonb_agg(jsonb_build_object(
               'id', g.id, 'itemId', g.item_id, 'note', g.note, 'sentAt', g.created_at,
               'from', jsonb_build_object('id', p.id, 'username', p.username,
                                          'displayName', coalesce(p.display_name, p.username), 'avatarUrl', p.avatar_url))
             order by g.created_at desc)
        from public.market_gifts g join public.profiles p on p.id = g.sender
       where g.recipient = me and g.status = 'pending'), '[]'::jsonb),
    'sent', case when admin then coalesce((
      select jsonb_agg(jsonb_build_object(
               'id', g.id, 'itemId', g.item_id, 'status', g.status, 'sentAt', g.created_at,
               'to', jsonb_build_object('id', p.id, 'username', p.username, 'displayName', coalesce(p.display_name, p.username)))
             order by g.created_at desc)
        from (select * from public.market_gifts where sender = me order by created_at desc limit 50) g
        join public.profiles p on p.id = g.recipient), '[]'::jsonb)
    else '[]'::jsonb end
  );
end;
$$;

-- Packs: owners read, the FurrVI account reads all, and every signed-in account reads a free item's pack.
drop policy if exists "market packs: owners read" on storage.objects;
create policy "market packs: owners read" on storage.objects
  for select to authenticated
  using (
    bucket_id = 'market-packs'
    and (
      public.is_market_admin()
      or public.market_item_free((storage.foldername(name))[1])
      or exists (
        select 1 from public.market_entitlements e
         where e.user_id = (select auth.uid()) and e.item_id = (storage.foldername(name))[1]
      )
    )
  );

-- Counts the calling account's install of `item` once (free items included). Returns the item's count.
create or replace function public.count_market_download(item text)
returns integer
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
  n integer;
begin
  if me is null then
    raise exception 'Sign in first.';
  end if;
  if not (public.is_market_admin()
          or public.market_item_free(item)
          or exists (select 1 from public.market_entitlements e where e.user_id = me and e.item_id = item)) then
    raise exception 'This account doesn''t own that item.';
  end if;
  insert into public.market_downloads (user_id, item_id) values (me, item) on conflict do nothing;
  if found then
    update public.market_items set downloads = downloads + 1 where id = item returning downloads into n;
  else
    select downloads into n from public.market_items where id = item;
  end if;
  return n;
end;
$$;
