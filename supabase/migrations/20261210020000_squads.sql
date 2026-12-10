-- FurrVI squads (2026-12-10): the Multiplayer page's Host / Join. A squad is 2 to 4 players in all (the leader
-- included), each playing as Lucia or Jason; the leader sets the limit, the build and the spawn point (a pin on the
-- map) and starts everyone's game: the leader's PC hosts over Tailscale (only its 100.x address is ever stored).
-- Safe to run more than once.
--
-- Like social.sql, everything goes through the functions below (security definer, acting only for auth.uid()) and the
-- tables stay closed by RLS. The one table a client reads directly is squad_signals: one row per user, touched
-- whenever something in their squad (or an invite to them) changes, so the launcher hears it over Realtime and reads
-- squad_state() again.

-- ---- tables -----------------------------------------------------------------------------------------------------
create table if not exists public.squads (
  id           uuid primary key default gen_random_uuid(),
  leader       uuid not null references auth.users (id) on delete cascade,
  max_players  int not null default 4 check (max_players between 2 and 4),
  -- the build everyone plays: the launcher's id ("max", "mid", "high", "custom:<id>") and what it's called
  build        text not null default 'max' check (char_length(build) between 1 and 64),
  build_label  text not null default 'MAX' check (char_length(build_label) between 1 and 40),
  spawn_x      double precision,
  spawn_y      double precision,
  -- -10000 = on the ground there
  spawn_z      double precision,
  spawn_label  text check (spawn_label is null or char_length(spawn_label) <= 80),
  phase        text not null default 'lobby' check (phase in ('lobby', 'ingame')),
  -- the leader's server while in game: a Tailscale address (100.x.y.z:port) only
  host_addr    text check (host_addr is null or host_addr ~ '^100\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}:[0-9]{1,5}$'),
  started_at   timestamptz,
  created_at   timestamptz not null default now()
);

create table if not exists public.squad_members (
  squad_id   uuid not null references public.squads (id) on delete cascade,
  user_id    uuid not null references auth.users (id) on delete cascade,
  character  text not null default 'lucia' check (character in ('lucia', 'jason')),
  ready      boolean not null default false,
  joined_at  timestamptz not null default now(),
  primary key (squad_id, user_id)
);
-- one squad at a time
create unique index if not exists squad_members_one on public.squad_members (user_id);

-- an invite (someone in the squad asked user_id) or a request (user_id asked to join): one per squad and user
create table if not exists public.squad_invites (
  id          bigint generated always as identity primary key,
  squad_id    uuid not null references public.squads (id) on delete cascade,
  user_id     uuid not null references auth.users (id) on delete cascade,
  kind        text not null check (kind in ('invite', 'request')),
  by_user     uuid not null references auth.users (id) on delete cascade,
  created_at  timestamptz not null default now(),
  unique (squad_id, user_id)
);
create index if not exists squad_invites_user on public.squad_invites (user_id);

create table if not exists public.squad_bans (
  squad_id  uuid not null references public.squads (id) on delete cascade,
  user_id   uuid not null references auth.users (id) on delete cascade,
  primary key (squad_id, user_id)
);

create table if not exists public.squad_signals (
  user_id  uuid primary key references auth.users (id) on delete cascade,
  at       timestamptz not null default now()
);

alter table public.squads enable row level security;
alter table public.squad_members enable row level security;
alter table public.squad_invites enable row level security;
alter table public.squad_bans enable row level security;
alter table public.squad_signals enable row level security;
drop policy if exists "squad_signals: see own" on public.squad_signals;
create policy "squad_signals: see own" on public.squad_signals
  for select to authenticated using ((select auth.uid()) = user_id);
grant select on public.squad_signals to authenticated;

do $$ begin
  alter publication supabase_realtime add table public.squad_signals;
exception when duplicate_object then null; when undefined_object then null; end $$;

-- ---- helpers (not callable by clients) --------------------------------------------------------------------------

-- tells everyone in a squad, and everyone it invited or who asked to join, to read again
create or replace function public.squad_touch(sq uuid)
returns void language sql security definer set search_path = '' as $$
  insert into public.squad_signals (user_id, at)
  select u, now() from (
    select user_id as u from public.squad_members where squad_id = sq
    union select user_id from public.squad_invites where squad_id = sq) x
  on conflict (user_id) do update set at = now();
$$;

create or replace function public.squad_touch_user(u uuid)
returns void language sql security definer set search_path = '' as $$
  insert into public.squad_signals (user_id, at) values (u, now())
  on conflict (user_id) do update set at = now();
$$;

create or replace function public.squad_are_friends(a uuid, b uuid)
returns boolean language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.friendships f
                 where f.status = 'accepted' and least(f.requester, f.addressee) = least(a, b)
                   and greatest(f.requester, f.addressee) = greatest(a, b));
$$;

-- takes u out of their squad: a leader who leaves hands the squad to a random member; an empty squad is deleted
create or replace function public.squad_drop(u uuid)
returns void language plpgsql security definer set search_path = '' as $$
declare
  sq uuid;
  lead uuid;
  heir uuid;
begin
  select m.squad_id, s.leader into sq, lead
  from public.squad_members m join public.squads s on s.id = m.squad_id where m.user_id = u;
  if sq is null then return; end if;
  perform public.squad_touch(sq);
  delete from public.squad_members where squad_id = sq and user_id = u;
  if not exists (select 1 from public.squad_members where squad_id = sq) then
    -- invites go with it: tell those people first
    perform public.squad_touch(sq);
    delete from public.squads where id = sq;
    return;
  end if;
  if lead = u then
    select user_id into heir from public.squad_members where squad_id = sq order by random() limit 1;
    -- the old leader's PC was the server: back to the lobby
    update public.squads set leader = heir, phase = 'lobby', host_addr = null, started_at = null where id = sq;
  end if;
  perform public.squad_touch(sq);
end;
$$;

-- my squad, made (with me leading) when I have none
create or replace function public.squad_ensure(u uuid)
returns uuid language plpgsql security definer set search_path = '' as $$
declare
  sq uuid;
begin
  select squad_id into sq from public.squad_members where user_id = u;
  if sq is not null then return sq; end if;
  insert into public.squads (leader) values (u) returning id into sq;
  insert into public.squad_members (squad_id, user_id) values (sq, u);
  return sq;
end;
$$;

-- puts u into squad sq (leaving their own first), if there's room and they aren't banned
create or replace function public.squad_put(sq uuid, u uuid)
returns void language plpgsql security definer set search_path = '' as $$
declare
  cap int;
begin
  if exists (select 1 from public.squad_bans where squad_id = sq and user_id = u) then
    raise exception 'FURRVI: You can''t join this squad.';
  end if;
  select max_players into cap from public.squads where id = sq for update;
  if cap is null then raise exception 'FURRVI: That squad doesn''t exist anymore.'; end if;
  if exists (select 1 from public.squad_members where squad_id = sq and user_id = u) then return; end if;
  if (select count(*) from public.squad_members where squad_id = sq) >= cap then
    raise exception 'FURRVI: That squad is full.';
  end if;
  perform public.squad_drop(u);
  insert into public.squad_members (squad_id, user_id) values (sq, u);
  delete from public.squad_invites where squad_id = sq and user_id = u;
  perform public.squad_touch(sq);
  perform public.squad_touch_user(u);
end;
$$;

-- a squad as others see it in a list: who leads, how full, what and where
create or replace function public.squad_brief(sq uuid)
returns jsonb language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'id', s.id,
    'leader', (select public.public_profile(p) from public.profiles p where p.id = s.leader),
    'players', (select count(*) from public.squad_members m where m.squad_id = s.id),
    'maxPlayers', s.max_players,
    'buildLabel', s.build_label,
    'spawnLabel', s.spawn_label,
    'phase', s.phase)
  from public.squads s where s.id = sq;
$$;

revoke all on function public.squad_touch(uuid) from public, anon, authenticated;
revoke all on function public.squad_touch_user(uuid) from public, anon, authenticated;
revoke all on function public.squad_are_friends(uuid, uuid) from public, anon, authenticated;
revoke all on function public.squad_drop(uuid) from public, anon, authenticated;
revoke all on function public.squad_ensure(uuid) from public, anon, authenticated;
revoke all on function public.squad_put(uuid, uuid) from public, anon, authenticated;
revoke all on function public.squad_brief(uuid) from public, anon, authenticated;

-- ---- the launcher's calls ---------------------------------------------------------------------------------------

-- Everything the Multiplayer page shows: my squad (or null), invites to me, and friends' squads I could ask to join.
create or replace function public.squad_state()
returns jsonb language plpgsql stable security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  select squad_id into sq from public.squad_members where user_id = me;
  return jsonb_build_object(
    'squad', (
      select jsonb_build_object(
        'id', s.id, 'leader', s.leader, 'maxPlayers', s.max_players, 'build', s.build, 'buildLabel', s.build_label,
        'spawn', case when s.spawn_x is null then null
                      else jsonb_build_object('x', s.spawn_x, 'y', s.spawn_y, 'z', s.spawn_z, 'label', s.spawn_label) end,
        'phase', s.phase, 'hostAddr', s.host_addr, 'startedAt', s.started_at,
        'members', coalesce((
          select jsonb_agg(public.public_profile(p) || jsonb_build_object('character', m.character, 'ready', m.ready, 'joinedAt', m.joined_at)
                           order by m.joined_at)
          from public.squad_members m join public.profiles p on p.id = m.user_id where m.squad_id = s.id), '[]'::jsonb),
        'invites', coalesce((
          select jsonb_agg(jsonb_build_object('id', i.id, 'kind', i.kind, 'byUser', i.by_user, 'at', i.created_at, 'profile', public.public_profile(p))
                           order by i.created_at)
          from public.squad_invites i join public.profiles p on p.id = i.user_id where i.squad_id = s.id), '[]'::jsonb))
      from public.squads s where s.id = sq),
    'incoming', coalesce((
      select jsonb_agg(jsonb_build_object('id', i.id, 'at', i.created_at,
                                          'from', (select public.public_profile(p) from public.profiles p where p.id = i.by_user),
                                          'squad', public.squad_brief(i.squad_id))
                       order by i.created_at desc)
      from public.squad_invites i where i.user_id = me and i.kind = 'invite' and i.squad_id is distinct from sq), '[]'::jsonb),
    'hosting', coalesce((
      select jsonb_agg(public.squad_brief(s.id) || jsonb_build_object(
                         'requested', exists (select 1 from public.squad_invites i where i.squad_id = s.id and i.user_id = me and i.kind = 'request')))
      from public.squads s join public.profiles lp on lp.id = s.leader
      where s.id is distinct from sq
        and public.squad_are_friends(me, s.leader)
        and lp.last_seen > now() - interval '150 seconds'
        and not exists (select 1 from public.squad_bans b where b.squad_id = s.id and b.user_id = me)), '[]'::jsonb)
  );
end;
$$;

-- Invites a friend into my squad (made if I have none). Anyone in the squad can invite. If they had asked to join,
-- they're in at once.
create or replace function public.squad_invite(target uuid)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  if target = me then raise exception 'FURRVI: That''s you.'; end if;
  if not public.squad_are_friends(me, target) then raise exception 'FURRVI: You can only invite friends.'; end if;
  sq := public.squad_ensure(me);
  if exists (select 1 from public.squad_bans where squad_id = sq and user_id = target) then
    raise exception 'FURRVI: That player is banned from this squad.';
  end if;
  if exists (select 1 from public.squad_members where squad_id = sq and user_id = target) then return; end if;
  if (select count(*) from public.squad_members where squad_id = sq) >= (select max_players from public.squads where id = sq) then
    raise exception 'FURRVI: Your squad is full.';
  end if;
  if exists (select 1 from public.squad_invites where squad_id = sq and user_id = target and kind = 'request') then
    perform public.squad_put(sq, target);
    return;
  end if;
  insert into public.squad_invites (squad_id, user_id, kind, by_user) values (sq, target, 'invite', me)
  on conflict (squad_id, user_id) do update set kind = 'invite', by_user = me, created_at = now();
  perform public.squad_touch(sq);
end;
$$;

-- Accepts or declines an invite to me.
create or replace function public.squad_respond(invite_id bigint, accept boolean)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  select squad_id into sq from public.squad_invites where id = invite_id and user_id = me and kind = 'invite';
  if sq is null then raise exception 'FURRVI: That invite isn''t there anymore.'; end if;
  if accept then
    perform public.squad_put(sq, me);
  else
    perform public.squad_touch(sq);
    delete from public.squad_invites where id = invite_id;
  end if;
end;
$$;

-- Asks to join a friend's squad (its leader must be a friend). If they had invited me, I'm in at once.
create or replace function public.squad_request(squad uuid)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  lead uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  select leader into lead from public.squads where id = squad;
  if lead is null then raise exception 'FURRVI: That squad doesn''t exist anymore.'; end if;
  if not public.squad_are_friends(me, lead) then raise exception 'FURRVI: You can only join friends.'; end if;
  if exists (select 1 from public.squad_bans where squad_id = squad and user_id = me) then
    raise exception 'FURRVI: You can''t join this squad.';
  end if;
  if exists (select 1 from public.squad_invites where squad_id = squad and user_id = me and kind = 'invite') then
    perform public.squad_put(squad, me);
    return;
  end if;
  insert into public.squad_invites (squad_id, user_id, kind, by_user) values (squad, me, 'request', me)
  on conflict (squad_id, user_id) do nothing;
  perform public.squad_touch(squad);
end;
$$;

-- The leader lets someone in who asked, or says no. Also takes back an invite (the leader, or whoever sent it).
create or replace function public.squad_answer(invite_id bigint, accept boolean)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  i public.squad_invites;
  lead uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  select * into i from public.squad_invites where id = invite_id;
  if i.id is null then return; end if;
  select leader into lead from public.squads where id = i.squad_id;
  if i.kind = 'request' then
    if lead <> me then raise exception 'FURRVI: Only the squad leader can do that.'; end if;
    if accept then perform public.squad_put(i.squad_id, i.user_id); return; end if;
  elsif not (lead = me or i.by_user = me) then
    raise exception 'FURRVI: Only the squad leader can do that.';
  end if;
  perform public.squad_touch(i.squad_id);
  delete from public.squad_invites where id = invite_id;
end;
$$;

-- Leaves my squad (a leader's squad goes to a random member).
create or replace function public.squad_leave()
returns void language plpgsql security definer set search_path = '' as $$
begin
  if auth.uid() is null then raise exception 'not signed in'; end if;
  perform public.squad_drop(auth.uid());
end;
$$;

-- Leader only: takes someone out of the squad; with ban, they can't be invited or ask again.
create or replace function public.squad_kick(target uuid, ban boolean)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  select id into sq from public.squads where leader = me;
  if sq is null then raise exception 'FURRVI: Only the squad leader can do that.'; end if;
  if target = me then raise exception 'FURRVI: Use Leave to leave your squad.'; end if;
  perform public.squad_touch(sq);
  perform public.squad_touch_user(target);
  delete from public.squad_members where squad_id = sq and user_id = target;
  if ban then
    insert into public.squad_bans (squad_id, user_id) values (sq, target) on conflict do nothing;
    delete from public.squad_invites where squad_id = sq and user_id = target;
  end if;
end;
$$;

-- Leader only: hands the squad to another member (the lobby restarts: the server was the old leader's PC).
create or replace function public.squad_make_leader(target uuid)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  select id into sq from public.squads where leader = me;
  if sq is null then raise exception 'FURRVI: Only the squad leader can do that.'; end if;
  if not exists (select 1 from public.squad_members where squad_id = sq and user_id = target) then
    raise exception 'FURRVI: That player isn''t in your squad.';
  end if;
  update public.squads set leader = target, phase = 'lobby', host_addr = null, started_at = null where id = sq;
  perform public.squad_touch(sq);
end;
$$;

-- Leader only (the squad is made if I have none): the keys present in patch change.
--   maxPlayers 2..4 (not below who's in), build + buildLabel, spawn {x, y, z, label} or null to clear it
create or replace function public.squad_set(patch jsonb)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
  n int;
begin
  if me is null then raise exception 'not signed in'; end if;
  sq := public.squad_ensure(me);
  if (select leader from public.squads where id = sq) <> me then
    raise exception 'FURRVI: Only the squad leader can change that.';
  end if;
  if patch ? 'maxPlayers' then
    n := (patch->>'maxPlayers')::int;
    if n < 2 or n > 4 then raise exception 'FURRVI: A squad is 2 to 4 players.'; end if;
    if n < (select count(*) from public.squad_members where squad_id = sq) then
      raise exception 'FURRVI: There are already more players than that.';
    end if;
    update public.squads set max_players = n where id = sq;
  end if;
  if patch ? 'build' then
    update public.squads set build = patch->>'build', build_label = coalesce(nullif(patch->>'buildLabel', ''), patch->>'build') where id = sq;
  end if;
  if patch ? 'spawn' then
    if jsonb_typeof(patch->'spawn') = 'object' then
      update public.squads set spawn_x = (patch->'spawn'->>'x')::float8, spawn_y = (patch->'spawn'->>'y')::float8,
             spawn_z = coalesce((patch->'spawn'->>'z')::float8, -10000), spawn_label = left(patch->'spawn'->>'label', 80)
      where id = sq;
    else
      update public.squads set spawn_x = null, spawn_y = null, spawn_z = null, spawn_label = null where id = sq;
    end if;
  end if;
  perform public.squad_touch(sq);
end;
$$;

-- My own slot: character ("lucia" / "jason") and ready (the keys present change; the squad is made if I have none).
create or replace function public.squad_set_me(patch jsonb)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  sq := public.squad_ensure(me);
  if patch ? 'character' then
    if patch->>'character' not in ('lucia', 'jason') then raise exception 'FURRVI: Pick Lucia or Jason.'; end if;
    update public.squad_members set character = patch->>'character' where squad_id = sq and user_id = me;
  end if;
  if patch ? 'ready' then
    update public.squad_members set ready = (patch->>'ready')::boolean where squad_id = sq and user_id = me;
  end if;
  perform public.squad_touch(sq);
end;
$$;

-- Leader only: everyone's game starts and joins my server at addr (a Tailscale address); null ends the session.
create or replace function public.squad_start(addr text)
returns void language plpgsql security definer set search_path = '' as $$
declare
  me uuid := auth.uid();
  sq uuid;
begin
  if me is null then raise exception 'not signed in'; end if;
  select id into sq from public.squads where leader = me;
  if sq is null then raise exception 'FURRVI: Only the squad leader can start.'; end if;
  if addr is null then
    update public.squads set phase = 'lobby', host_addr = null, started_at = null where id = sq;
    update public.squad_members set ready = false where squad_id = sq;
  else
    update public.squads set phase = 'ingame', host_addr = addr, started_at = now() where id = sq;
  end if;
  perform public.squad_touch(sq);
end;
$$;

revoke all on function public.squad_state() from public, anon;
revoke all on function public.squad_invite(uuid) from public, anon;
revoke all on function public.squad_respond(bigint, boolean) from public, anon;
revoke all on function public.squad_request(uuid) from public, anon;
revoke all on function public.squad_answer(bigint, boolean) from public, anon;
revoke all on function public.squad_leave() from public, anon;
revoke all on function public.squad_kick(uuid, boolean) from public, anon;
revoke all on function public.squad_make_leader(uuid) from public, anon;
revoke all on function public.squad_set(jsonb) from public, anon;
revoke all on function public.squad_set_me(jsonb) from public, anon;
revoke all on function public.squad_start(text) from public, anon;
grant execute on function public.squad_state() to authenticated;
grant execute on function public.squad_invite(uuid) to authenticated;
grant execute on function public.squad_respond(bigint, boolean) to authenticated;
grant execute on function public.squad_request(uuid) to authenticated;
grant execute on function public.squad_answer(bigint, boolean) to authenticated;
grant execute on function public.squad_leave() to authenticated;
grant execute on function public.squad_kick(uuid, boolean) to authenticated;
grant execute on function public.squad_make_leader(uuid) to authenticated;
grant execute on function public.squad_set(jsonb) to authenticated;
grant execute on function public.squad_set_me(jsonb) to authenticated;
grant execute on function public.squad_start(text) to authenticated;
