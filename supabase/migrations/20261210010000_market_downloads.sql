-- Marketplace: real download counts, 2026-12-10. Run after 20261207030000_market_packs.sql. Safe to run more than once.
--
-- market_items.downloads used to be a number typed into the catalog. It is now how many accounts have installed the
-- item: the launcher calls count_market_download for each item it has installed (after an install, and when it starts,
-- so installs made before this count too), and each account counts once per item however often it installs.
-- Only an account that owns the item (or the FurrVI account) is counted. Running this file again recounts from the
-- table, so the column always matches it.

create table if not exists public.market_downloads (
  user_id  uuid not null references auth.users (id) on delete cascade,
  item_id  text not null references public.market_items (id) on delete cascade,
  first_at timestamptz not null default now(),
  primary key (user_id, item_id)
);
alter table public.market_downloads enable row level security;
revoke all on public.market_downloads from anon, authenticated;   -- only the function below writes or reads it

-- the typed-in numbers go: every item's count is what the table holds (0 until the launchers report)
update public.market_items i
   set downloads = (select count(*) from public.market_downloads d where d.item_id = i.id)
 where downloads is distinct from (select count(*) from public.market_downloads d where d.item_id = i.id);

-- Counts the calling account's install of `item` once. Returns the item's count.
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

revoke all on function public.count_market_download(text) from public, anon;
grant execute on function public.count_market_download(text) to authenticated;
