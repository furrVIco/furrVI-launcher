-- Avatars: let a signed-in user see their own files in the avatars bucket. Safe to run more than once.
--
-- The upload uses upsert, which Storage runs as INSERT ... ON CONFLICT DO UPDATE: Postgres checks the SELECT policy
-- for that too, and there was none, so every upload failed with "new row violates row-level security policy".
-- The same SELECT policy is what lets the launcher list and remove the older pictures in the user's own folder.
-- Anyone can still view the pictures through their public URLs (the bucket is public); this only covers the API.

drop policy if exists "avatars: read own" on storage.objects;
create policy "avatars: read own" on storage.objects for select to authenticated
  using (bucket_id = 'avatars' and (storage.foldername(name))[1] = (select auth.uid())::text);

-- the update policy, now with an explicit check that the file stays in the user's own folder
drop policy if exists "avatars: replace own" on storage.objects;
create policy "avatars: replace own" on storage.objects for update to authenticated
  using (bucket_id = 'avatars' and (storage.foldername(name))[1] = (select auth.uid())::text)
  with check (bucket_id = 'avatars' and (storage.foldername(name))[1] = (select auth.uid())::text);
