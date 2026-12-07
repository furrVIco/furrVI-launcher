-- FurrVI accounts: one profile per auth user, with the username and the Terms of Service / Privacy Policy versions
-- the user accepted. Run in the Supabase SQL editor (or `supabase db push`). Safe to read: no secrets in here.

create table if not exists public.profiles (
  id                uuid primary key references auth.users (id) on delete cascade,
  username          text not null,
  terms_version     text,
  privacy_version   text,
  terms_accepted_at timestamptz,
  created_at        timestamptz not null default now(),
  updated_at        timestamptz not null default now(),
  constraint username_format check (username ~ '^[A-Za-z0-9_]{3,20}$')
);

-- usernames are unique whatever their case
create unique index if not exists profiles_username_lower on public.profiles (lower(username));

-- Row Level Security: the launcher's publishable key can only reach rows the signed-in user owns.
alter table public.profiles enable row level security;

drop policy if exists "profiles: read own" on public.profiles;
create policy "profiles: read own" on public.profiles
  for select to authenticated using ((select auth.uid()) = id);

-- No insert/update/delete policies: rows are written only by the triggers below (security definer), from the
-- account's metadata, so a client can't forge its acceptance record or take someone else's username.

-- A new account: its profile, from the sign-up metadata (username + accepted versions). A username that is taken
-- or malformed makes the sign-up fail ("Database error saving new user"), which the launcher reports as such.
create or replace function public.handle_new_user()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
begin
  insert into public.profiles (id, username, terms_version, privacy_version, terms_accepted_at)
  values (
    new.id,
    new.raw_user_meta_data ->> 'username',
    new.raw_user_meta_data ->> 'terms_version',
    new.raw_user_meta_data ->> 'privacy_version',
    nullif(new.raw_user_meta_data ->> 'terms_accepted_at', '')::timestamptz
  );
  return new;
end;
$$;

drop trigger if exists on_auth_user_created on auth.users;
create trigger on_auth_user_created
  after insert on auth.users
  for each row execute function public.handle_new_user();

-- Accepting updated documents (the launcher's "Our terms have changed" screen) updates the metadata; copy it.
-- The server sets the time, not the client.
create or replace function public.handle_user_terms()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
begin
  if (new.raw_user_meta_data ->> 'terms_version') is distinct from (old.raw_user_meta_data ->> 'terms_version')
     or (new.raw_user_meta_data ->> 'privacy_version') is distinct from (old.raw_user_meta_data ->> 'privacy_version') then
    update public.profiles
       set terms_version = new.raw_user_meta_data ->> 'terms_version',
           privacy_version = new.raw_user_meta_data ->> 'privacy_version',
           terms_accepted_at = now(),
           updated_at = now()
     where id = new.id;
  end if;
  return new;
end;
$$;

drop trigger if exists on_auth_user_terms on auth.users;
create trigger on_auth_user_terms
  after update of raw_user_meta_data on auth.users
  for each row execute function public.handle_user_terms();
