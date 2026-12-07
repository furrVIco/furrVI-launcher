-- Usernames are unique, whatever their case ("Fox" and "fox" are the same name). Safe to run more than once.
--
-- 1. The rule itself: a unique index on lower(username). The sign-up trigger (20261206000000_profiles.sql) inserts
--    the profile in the same transaction as the account, so a taken name makes the whole sign-up fail and no
--    account is left behind, even when two people pick the same name at the same moment.
-- 2. A check the launcher can ask before signing up, to say "taken" while the name is typed. Profiles stay
--    unreadable to others (RLS); this only answers yes or no for one name.

create unique index if not exists profiles_username_lower on public.profiles (lower(username));

create or replace function public.username_available(name text)
returns boolean
language sql
stable
security definer
set search_path = ''
as $$
  select name ~ '^[A-Za-z0-9_]{3,20}$'
     and not exists (select 1 from public.profiles p where lower(p.username) = lower(name));
$$;

revoke all on function public.username_available(text) from public;
grant execute on function public.username_available(text) to anon, authenticated;
