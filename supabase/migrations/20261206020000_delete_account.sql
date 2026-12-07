-- Settings -> Account -> Delete account: a signed-in user deletes their own account. Safe to run more than once.
--
-- It runs with the database owner's rights (security definer) but only ever on auth.uid(), the account whose session
-- made the call, so nobody can delete anyone else, and no secret key is needed in the launcher. Deleting the auth
-- user removes its profile (on delete cascade) and its sessions and refresh tokens, so it is signed out everywhere.
-- The launcher asks for the password again first.

create or replace function public.delete_my_account()
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  uid uuid := auth.uid();
begin
  if uid is null then
    raise exception 'not signed in';
  end if;
  delete from auth.users where id = uid;
end;
$$;

revoke all on function public.delete_my_account() from public, anon;
grant execute on function public.delete_my_account() to authenticated;
