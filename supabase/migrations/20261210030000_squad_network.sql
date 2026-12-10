-- FurrVI squads, part 2 (2026-12-10): Tailscale in the lobby, and friends' squads for the friends panel.
--
-- A squad plays between its PCs over Tailscale, with the leader's PC as the host. Each launcher says how its own
-- Tailscale stands and whether it sees the leader's PC, so the lobby shows who still has to install it, switch it on
-- or be let onto the host's network; the leader can keep a Tailscale share link for their PC in the squad, which the
-- others get a button for. squad_state() also says which squad each of my friends is in.
--
-- Run after 20261210020000_squads.sql. Safe to run more than once. Launchers from before this are not affected: they
-- never send the new keys and ignore the new fields.
--
-- Privacy: only Tailscale addresses (100.x.y.z) are stored. Of those, only the leader's is given out, and only to
-- the players of that squad, like the share link (which gives access to the leader's PC on Tailscale: treat it like
-- a password; it is never shown to anyone outside the squad and stops being given out when the leader changes).

alter table public.squad_members
  -- the player's Tailscale: 'none' not installed, 'off' not connected, 'ok' connected; 'unknown' until their launcher says
  add column if not exists net text not null default 'unknown' check (net in ('unknown', 'none', 'off', 'ok')),
  -- their PC's Tailscale address while connected
  add column if not exists ts_ip text check (ts_ip is null or ts_ip ~ '^100\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}$'),
  -- whether their Tailscale lists the leader's PC (null: not known, or they are the leader)
  add column if not exists reach boolean;

alter table public.squads
  add column if not exists ts_invite text check (ts_invite is null or ts_invite ~ '^https://login\.tailscale\.com/[A-Za-z0-9/_?=&%.-]{1,200}$'),
  -- who put it there: it is only given out while they lead
  add column if not exists ts_invite_by uuid references auth.users (id) on delete set null;

-- Everything the Multiplayer page and the friends panel show: my squad (or null), invites to me, friends' squads I
-- could ask to join, and which squad each friend is in.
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
        -- the leader's PC on Tailscale (what the others check they can see), and the leader's share link for it
        'leaderIp', (select m.ts_ip from public.squad_members m where m.squad_id = s.id and m.user_id = s.leader),
        'tsInvite', case when s.ts_invite_by = s.leader then s.ts_invite end,
        'members', coalesce((
          select jsonb_agg(public.public_profile(p) || jsonb_build_object('character', m.character, 'ready', m.ready, 'joinedAt', m.joined_at,
                                                                        'net', m.net, 'reach', m.reach)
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
        and not exists (select 1 from public.squad_bans b where b.squad_id = s.id and b.user_id = me)), '[]'::jsonb),
    -- the squads my friends are in (not mine): for the friends panel. canAsk: I may ask to join (its leader is a friend).
    'friends', coalesce((
      select jsonb_agg(jsonb_build_object('id', m.user_id, 'squad', public.squad_brief(m.squad_id) || jsonb_build_object(
                         'requested', exists (select 1 from public.squad_invites i where i.squad_id = m.squad_id and i.user_id = me and i.kind = 'request'),
                         'canAsk', public.squad_are_friends(me, s.leader))))
      from public.squad_members m join public.squads s on s.id = m.squad_id
      where m.squad_id is distinct from sq
        and public.squad_are_friends(me, m.user_id)
        and not exists (select 1 from public.squad_bans b where b.squad_id = m.squad_id and b.user_id = me)), '[]'::jsonb)
  );
end;
$$;

-- Leader only: players limit, build, spawn point and the Tailscale share link (the keys present change).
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
  -- the leader's Tailscale share link for their PC (null or '' takes it away); only ever a login.tailscale.com link
  if patch ? 'tsInvite' then
    if coalesce(patch->>'tsInvite', '') = '' then
      update public.squads set ts_invite = null, ts_invite_by = null where id = sq;
    elsif patch->>'tsInvite' !~ '^https://login\.tailscale\.com/[A-Za-z0-9/_?=&%.-]{1,200}$' then
      raise exception 'FURRVI: That isn''t a Tailscale share link (it starts with https://login.tailscale.com/).';
    else
      update public.squads set ts_invite = patch->>'tsInvite', ts_invite_by = me where id = sq;
    end if;
  end if;
  perform public.squad_touch(sq);
end;
$$;

-- My own slot: character, ready, and my launcher's Tailscale report (the keys present change).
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
  -- the launcher's Tailscale report (it sends the three together)
  if patch ? 'net' then
    if patch->>'net' not in ('none', 'off', 'ok') then raise exception 'bad net'; end if;
    if patch->>'tsIp' is not null and patch->>'tsIp' !~ '^100\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}$' then raise exception 'bad address'; end if;
    update public.squad_members
       set net = patch->>'net',
           ts_ip = case when patch->>'net' = 'ok' then patch->>'tsIp' end,
           reach = case when patch->>'net' = 'ok' and jsonb_typeof(patch->'reach') = 'boolean' then (patch->>'reach')::boolean end
     where squad_id = sq and user_id = me;
  end if;
  perform public.squad_touch(sq);
end;
$$;

revoke all on function public.squad_state() from public, anon;
revoke all on function public.squad_set(jsonb) from public, anon;
revoke all on function public.squad_set_me(jsonb) from public, anon;
grant execute on function public.squad_state() to authenticated;
grant execute on function public.squad_set(jsonb) to authenticated;
grant execute on function public.squad_set_me(jsonb) to authenticated;
