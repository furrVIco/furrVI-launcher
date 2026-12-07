-- Marketplace access and gifts. Safe to run more than once.
--
-- Every item is locked: an account can install an item only once it owns it, and it owns it by accepting a gift.
-- The FurrVI account (contact@furrvi.co, email confirmed) owns everything and is the only one that can send gifts.
-- A gift waits on the other account's Marketplace page until they accept it (they own the item) or decline it.
--
-- As with the social tables, the launcher reads and writes all of this only through the functions below (security
-- definer): each one acts for auth.uid() only, so nobody can give themselves an item, accept someone else's gift or
-- send gifts as FurrVI. The tables' own policies only let an account read its own rows.

-- ---- who owns what ----------------------------------------------------------------------------------------------
create table if not exists public.market_entitlements (
  user_id    uuid not null references auth.users (id) on delete cascade,
  item_id    text not null references public.market_items (id) on delete cascade,
  gift_id    bigint,
  granted_at timestamptz not null default now(),
  primary key (user_id, item_id)
);
alter table public.market_entitlements enable row level security;
drop policy if exists "market entitlements: read own" on public.market_entitlements;
create policy "market entitlements: read own" on public.market_entitlements
  for select to authenticated using (user_id = (select auth.uid()));
revoke all on public.market_entitlements from anon, authenticated;
grant select on public.market_entitlements to authenticated;

-- ---- gifts ------------------------------------------------------------------------------------------------------
create table if not exists public.market_gifts (
  id           bigint generated always as identity primary key,
  item_id      text not null references public.market_items (id) on delete cascade,
  sender       uuid not null references auth.users (id) on delete cascade,
  recipient    uuid not null references auth.users (id) on delete cascade,
  note         text check (note is null or char_length(note) <= 200),
  status       text not null default 'pending' check (status in ('pending', 'accepted', 'declined')),
  created_at   timestamptz not null default now(),
  responded_at timestamptz
);
-- one waiting gift of an item per account
create unique index if not exists market_gifts_one_pending on public.market_gifts (item_id, recipient) where status = 'pending';
create index if not exists market_gifts_recipient on public.market_gifts (recipient, status);
alter table public.market_gifts enable row level security;
drop policy if exists "market gifts: see own" on public.market_gifts;
create policy "market gifts: see own" on public.market_gifts
  for select to authenticated using ((select auth.uid()) in (sender, recipient));
revoke all on public.market_gifts from anon, authenticated;
grant select on public.market_gifts to authenticated;

-- ---- the FurrVI account -----------------------------------------------------------------------------------------
create or replace function public.is_market_admin()
returns boolean
language sql
stable
security definer
set search_path = ''
as $$
  select exists (
    select 1 from auth.users u
     where u.id = auth.uid() and lower(u.email) = 'contact@furrvi.co' and u.email_confirmed_at is not null
  );
$$;

-- ---- the launcher's calls ---------------------------------------------------------------------------------------
-- What I can install and what's waiting for me: { admin, owned: [item ids], gifts: [waiting gifts], sent: [the
-- FurrVI account's last 50 gifts] }.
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
    'owned', coalesce((select jsonb_agg(e.item_id) from public.market_entitlements e where e.user_id = me), '[]'::jsonb),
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

-- Sends an item to an account (by username), with an optional note. The FurrVI account only.
create or replace function public.send_market_gift(target text, item text, note text)
returns bigint
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
  them uuid;
  gid bigint;
begin
  if me is null then raise exception 'not signed in'; end if;
  if not public.is_market_admin() then raise exception 'FURRVI: Only FurrVI can send gifts.'; end if;
  select id into them from public.profiles where lower(username) = lower(trim(target));
  if them is null then raise exception 'FURRVI: No one has that username.'; end if;
  if them = me then raise exception 'FURRVI: You already have every item.'; end if;
  if not exists (select 1 from public.market_items where id = item and published) then
    raise exception 'FURRVI: That item isn''t in the Marketplace.';
  end if;
  if exists (select 1 from public.market_entitlements where user_id = them and item_id = item) then
    raise exception 'FURRVI: They already have it.';
  end if;
  if exists (select 1 from public.market_gifts where recipient = them and item_id = item and status = 'pending') then
    raise exception 'FURRVI: This gift is already waiting for them.';
  end if;
  insert into public.market_gifts (item_id, sender, recipient, note)
  values (item, me, them, nullif(left(trim(coalesce(note, '')), 200), ''))
  returning id into gid;
  return gid;
end;
$$;

-- Accepts (the item becomes mine) or declines a gift sent to me.
create or replace function public.respond_market_gift(gift_id bigint, accept boolean)
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
  it text;
begin
  if me is null then raise exception 'not signed in'; end if;
  update public.market_gifts
     set status = case when accept then 'accepted' else 'declined' end, responded_at = now()
   where id = gift_id and recipient = me and status = 'pending'
  returning item_id into it;
  if it is null then raise exception 'FURRVI: That gift isn''t waiting any more.'; end if;
  if accept then
    insert into public.market_entitlements (user_id, item_id, gift_id) values (me, it, gift_id)
    on conflict (user_id, item_id) do nothing;
  end if;
end;
$$;

do $$
declare f text;
begin
  foreach f in array array['is_market_admin()', 'market_state()', 'send_market_gift(text, text, text)',
                           'respond_market_gift(bigint, boolean)'] loop
    execute format('revoke all on function public.%s from public, anon', f);
    execute format('grant execute on function public.%s to authenticated', f);
  end loop;
end $$;
