-- FurrVI social: profiles you can show (display name, avatar, banner), friends and friend requests, and presence
-- (online / in the launcher / playing which build) with playtime. Safe to run more than once.
--
-- Everything a client reads or writes goes through the functions below (security definer), which only ever act for
-- auth.uid() and only show another account's public profile fields (never its email). Tables stay closed by RLS.

-- ---- profile fields -------------------------------------------------------------------------------------------
alter table public.profiles add column if not exists display_name text;
alter table public.profiles add column if not exists avatar_url text;
alter table public.profiles add column if not exists banner text;
-- presence: the launcher's heartbeat (every minute while it is open)
alter table public.profiles add column if not exists status text not null default 'offline';
alter table public.profiles add column if not exists activity text;
alter table public.profiles add column if not exists last_seen timestamptz;
alter table public.profiles add column if not exists playtime_seconds bigint not null default 0;

do $$ begin
  alter table public.profiles add constraint display_name_len check (display_name is null or char_length(display_name) between 1 and 32);
exception when duplicate_object then null; end $$;
do $$ begin
  alter table public.profiles add constraint status_kind check (status in ('offline', 'online', 'launcher', 'playing'));
exception when duplicate_object then null; end $$;

-- ---- friends ----------------------------------------------------------------------------------------------------
create table if not exists public.friendships (
  id          bigint generated always as identity primary key,
  requester   uuid not null references auth.users (id) on delete cascade,
  addressee   uuid not null references auth.users (id) on delete cascade,
  status      text not null default 'pending' check (status in ('pending', 'accepted')),
  created_at  timestamptz not null default now(),
  accepted_at timestamptz,
  check (requester <> addressee)
);
-- one row per pair, whichever way round
create unique index if not exists friendships_pair on public.friendships (least(requester, addressee), greatest(requester, addressee));
create index if not exists friendships_addressee on public.friendships (addressee);

alter table public.friendships enable row level security;
drop policy if exists "friendships: see own" on public.friendships;
create policy "friendships: see own" on public.friendships
  for select to authenticated using ((select auth.uid()) in (requester, addressee));

-- ---- avatars (Storage) ------------------------------------------------------------------------------------------
-- public pictures, each user writing only <their id>/...
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('avatars', 'avatars', true, 2097152, array['image/png', 'image/jpeg', 'image/webp'])
on conflict (id) do update set public = true, file_size_limit = 2097152, allowed_mime_types = array['image/png', 'image/jpeg', 'image/webp'];

drop policy if exists "avatars: upload own" on storage.objects;
create policy "avatars: upload own" on storage.objects for insert to authenticated
  with check (bucket_id = 'avatars' and (storage.foldername(name))[1] = (select auth.uid())::text);
drop policy if exists "avatars: replace own" on storage.objects;
create policy "avatars: replace own" on storage.objects for update to authenticated
  using (bucket_id = 'avatars' and (storage.foldername(name))[1] = (select auth.uid())::text);
drop policy if exists "avatars: delete own" on storage.objects;
create policy "avatars: delete own" on storage.objects for delete to authenticated
  using (bucket_id = 'avatars' and (storage.foldername(name))[1] = (select auth.uid())::text);

-- ---- what others may see of a profile ---------------------------------------------------------------------------
-- online = a heartbeat in the last 150 s; otherwise offline whatever was last sent
create or replace function public.public_profile(p public.profiles)
returns jsonb
language sql
stable
set search_path = ''
as $$
  select jsonb_build_object(
    'id', p.id,
    'username', p.username,
    'displayName', coalesce(p.display_name, p.username),
    'avatarUrl', p.avatar_url,
    'banner', p.banner,
    'status', case when p.last_seen > now() - interval '150 seconds' then p.status else 'offline' end,
    'activity', case when p.last_seen > now() - interval '150 seconds' then p.activity end,
    'lastSeen', p.last_seen,
    'playtimeSeconds', p.playtime_seconds,
    'memberSince', p.created_at,
    'friends', (select count(*) from public.friendships f
                where f.status = 'accepted' and p.id in (f.requester, f.addressee))
  );
$$;
revoke all on function public.public_profile(public.profiles) from public, anon, authenticated;

-- ---- the launcher's calls ---------------------------------------------------------------------------------------

-- Everything the friends drawer shows, in one call: me, my friends, requests to me and from me.
create or replace function public.social_state()
returns jsonb
language plpgsql
stable
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
begin
  if me is null then raise exception 'not signed in'; end if;
  return jsonb_build_object(
    'me', (select public.public_profile(p) from public.profiles p where p.id = me),
    'friends', coalesce((
      select jsonb_agg(public.public_profile(p) || jsonb_build_object('friendshipId', f.id, 'since', f.accepted_at)
                       order by p.last_seen desc nulls last)
      from public.friendships f
      join public.profiles p on p.id = case when f.requester = me then f.addressee else f.requester end
      where f.status = 'accepted' and me in (f.requester, f.addressee)), '[]'::jsonb),
    'incoming', coalesce((
      select jsonb_agg(public.public_profile(p) || jsonb_build_object('friendshipId', f.id, 'sentAt', f.created_at)
                       order by f.created_at desc)
      from public.friendships f join public.profiles p on p.id = f.requester
      where f.status = 'pending' and f.addressee = me), '[]'::jsonb),
    'outgoing', coalesce((
      select jsonb_agg(public.public_profile(p) || jsonb_build_object('friendshipId', f.id, 'sentAt', f.created_at)
                       order by f.created_at desc)
      from public.friendships f join public.profiles p on p.id = f.addressee
      where f.status = 'pending' and f.requester = me), '[]'::jsonb)
  );
end;
$$;

-- Sends a request to a username; if they already asked me, it makes us friends instead.
create or replace function public.send_friend_request(target text)
returns text
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
  them uuid;
  existing public.friendships;
begin
  if me is null then raise exception 'not signed in'; end if;
  select id into them from public.profiles where lower(username) = lower(trim(target));
  if them is null then raise exception 'FURRVI: No one has that username.'; end if;
  if them = me then raise exception 'FURRVI: That''s you.'; end if;
  select * into existing from public.friendships
   where least(requester, addressee) = least(me, them) and greatest(requester, addressee) = greatest(me, them);
  if existing.id is not null then
    if existing.status = 'accepted' then raise exception 'FURRVI: You''re already friends.'; end if;
    if existing.requester = me then raise exception 'FURRVI: Request already sent.'; end if;
    update public.friendships set status = 'accepted', accepted_at = now() where id = existing.id;
    return 'accepted';
  end if;
  if (select count(*) from public.friendships where requester = me and status = 'pending') >= 50 then
    raise exception 'FURRVI: Too many requests waiting. Wait for some answers first.';
  end if;
  insert into public.friendships (requester, addressee) values (me, them);
  return 'sent';
end;
$$;

-- Accepts or declines a request sent to me.
create or replace function public.respond_friend_request(request_id bigint, accept boolean)
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
begin
  if me is null then raise exception 'not signed in'; end if;
  if accept then
    update public.friendships set status = 'accepted', accepted_at = now()
     where id = request_id and addressee = me and status = 'pending';
  else
    delete from public.friendships where id = request_id and addressee = me and status = 'pending';
  end if;
end;
$$;

-- Removes a friend, or cancels a request I sent.
create or replace function public.remove_friendship(friendship_id bigint)
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
begin
  if me is null then raise exception 'not signed in'; end if;
  delete from public.friendships
   where id = friendship_id
     and (me in (requester, addressee) and status = 'accepted' or requester = me and status = 'pending');
end;
$$;

-- The launcher's heartbeat: what I'm doing now. Time spent playing between two beats (at most 3 minutes, so a
-- sleeping PC doesn't count) is added to my playtime.
create or replace function public.heartbeat(new_status text, new_activity text)
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
begin
  if me is null then raise exception 'not signed in'; end if;
  if new_status not in ('online', 'launcher', 'playing', 'offline') then raise exception 'bad status'; end if;
  update public.profiles
     set playtime_seconds = playtime_seconds + case
           when status = 'playing' and new_status = 'playing' and last_seen is not null
             then least(extract(epoch from now() - last_seen), 180)::bigint
           else 0 end,
         status = new_status,
         activity = left(new_activity, 64),
         last_seen = case when new_status = 'offline' then now() - interval '1 hour' else now() end
   where id = me;
end;
$$;

-- Edits my profile's public fields (null keeps a field as it is; '' clears the display name / avatar / banner).
create or replace function public.update_profile(new_display_name text, new_avatar_url text, new_banner text)
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
begin
  if me is null then raise exception 'not signed in'; end if;
  -- an avatar must be one of my own uploads in this project's avatars bucket
  if new_avatar_url is not null and new_avatar_url <> ''
     and new_avatar_url not like '%/storage/v1/object/public/avatars/' || me::text || '/%' then
    raise exception 'FURRVI: That picture can''t be used.';
  end if;
  if new_banner is not null and new_banner <> '' and new_banner !~ '^[a-z0-9-]{1,32}$' then
    raise exception 'FURRVI: Unknown banner.';
  end if;
  update public.profiles
     set display_name = case when new_display_name is null then display_name else nullif(trim(new_display_name), '') end,
         avatar_url = case when new_avatar_url is null then avatar_url else nullif(new_avatar_url, '') end,
         banner = case when new_banner is null then banner else nullif(new_banner, '') end,
         updated_at = now()
   where id = me;
end;
$$;

-- Changes my username (same rules as at sign-up: 3-20 letters, digits or _, unique whatever the case), at most once a
-- day, and keeps the account's metadata in step.
alter table public.profiles add column if not exists username_changed_at timestamptz;

create or replace function public.change_username(new_username text)
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  me uuid := auth.uid();
  name text := trim(new_username);
  changed timestamptz;
begin
  if me is null then raise exception 'not signed in'; end if;
  if name !~ '^[A-Za-z0-9_]{3,20}$' then
    raise exception 'FURRVI: Use 3-20 letters, numbers or underscores.';
  end if;
  select username_changed_at into changed from public.profiles where id = me;
  if changed > now() - interval '1 day' then
    raise exception 'FURRVI: You can change your username once a day.';
  end if;
  if exists (select 1 from public.profiles where lower(username) = lower(name) and id <> me) then
    raise exception 'FURRVI: That username is already taken. Try another.';
  end if;
  update public.profiles set username = name, username_changed_at = now(), updated_at = now() where id = me;
  update auth.users set raw_user_meta_data = coalesce(raw_user_meta_data, '{}'::jsonb) || jsonb_build_object('username', name)
   where id = me;
end;
$$;

do $$
declare f text;
begin
  foreach f in array array['social_state()', 'send_friend_request(text)', 'respond_friend_request(bigint, boolean)',
                           'remove_friendship(bigint)', 'heartbeat(text, text)', 'update_profile(text, text, text)',
                           'change_username(text)'] loop
    execute format('revoke all on function public.%s from public, anon', f);
    execute format('grant execute on function public.%s to authenticated', f);
  end loop;
end $$;
