-- FurrVI: strict emails, on the server too (the launcher checks first: src/lib/email.ts; this stops anyone who skips
-- it and calls the account server directly). Refuses throwaway-inbox domains and malformed addresses when an
-- account is created and when its email changes. Safe to run more than once.
--
-- Whether a mailbox really exists only the confirmation email proves: turn "Confirm email" back on (Authentication →
-- Sign In / Providers → Email) once custom SMTP is set up.

create table if not exists public.blocked_email_domains (
  domain text primary key check (domain = lower(domain))
);
alter table public.blocked_email_domains enable row level security;
-- no policies: only the functions below read it

-- the launcher's list (src/lib/email.ts DISPOSABLE); add more any time with
--   insert into public.blocked_email_domains values ('example-throwaway.com') on conflict do nothing;
insert into public.blocked_email_domains (domain) values
  ('mailinator.com'),
  ('mailinator.net'),
  ('mailinator2.com'),
  ('guerrillamail.com'),
  ('guerrillamail.net'),
  ('guerrillamail.org'),
  ('guerrillamail.biz'),
  ('guerrillamail.de'),
  ('guerrillamailblock.com'),
  ('sharklasers.com'),
  ('grr.la'),
  ('pokemail.net'),
  ('spam4.me'),
  ('10minutemail.com'),
  ('10minutemail.net'),
  ('10minemail.com'),
  ('20minutemail.com'),
  ('temp-mail.org'),
  ('temp-mail.io'),
  ('tempmail.com'),
  ('tempmail.net'),
  ('tempmail.dev'),
  ('tempmailo.com'),
  ('tempmail.plus'),
  ('tempr.email'),
  ('temporary-mail.net'),
  ('tempinbox.com'),
  ('throwawaymail.com'),
  ('trashmail.com'),
  ('trashmail.net'),
  ('trashmail.de'),
  ('trashmail.io'),
  ('yopmail.com'),
  ('yopmail.net'),
  ('yopmail.fr'),
  ('cool.fr.nf'),
  ('jetable.fr.nf'),
  ('nospam.ze.tc'),
  ('nomail.xl.cx'),
  ('mega.zik.dj'),
  ('speed.1s.fr'),
  ('courriel.fr.nf'),
  ('moncourrier.fr.nf'),
  ('monemail.fr.nf'),
  ('monmail.fr.nf'),
  ('getnada.com'),
  ('nada.email'),
  ('dispostable.com'),
  ('maildrop.cc'),
  ('mailnesia.com'),
  ('mailcatch.com'),
  ('mintemail.com'),
  ('mohmal.com'),
  ('mytemp.email'),
  ('emailondeck.com'),
  ('fakeinbox.com'),
  ('fakemail.net'),
  ('fake-mail.net'),
  ('spamgourmet.com'),
  ('spambox.us'),
  ('spamdecoy.net'),
  ('mailnull.com'),
  ('incognitomail.org'),
  ('anonbox.net'),
  ('discard.email'),
  ('discardmail.com'),
  ('discardmail.de'),
  ('burnermail.io'),
  ('33mail.com'),
  ('mailpoof.com'),
  ('inboxkitten.com'),
  ('harakirimail.com'),
  ('emailfake.com'),
  ('email-fake.com'),
  ('fakemailgenerator.com'),
  ('armyspy.com'),
  ('cuvox.de'),
  ('dayrep.com'),
  ('einrot.com'),
  ('fleckens.hu'),
  ('gustr.com'),
  ('jourrapide.com'),
  ('rhyta.com'),
  ('superrito.com'),
  ('teleworm.us'),
  ('mail.tm'),
  ('mail.gw'),
  ('tmail.ws'),
  ('tmpmail.net'),
  ('tmpmail.org'),
  ('tmpeml.com'),
  ('1secmail.com'),
  ('1secmail.net'),
  ('1secmail.org'),
  ('esiix.com'),
  ('wwjmp.com'),
  ('xojxe.com'),
  ('yoggm.com'),
  ('kzccv.com'),
  ('qiott.com'),
  ('vjuum.com'),
  ('laafd.com'),
  ('txcct.com'),
  ('rteet.com'),
  ('dpptd.com'),
  ('mailto.plus'),
  ('fexpost.com'),
  ('fexbox.org'),
  ('fexbox.ru'),
  ('mailbox.in.ua'),
  ('rover.info'),
  ('inpwa.com'),
  ('intopwa.com'),
  ('tofeat.com'),
  ('chitthi.in'),
  ('minutemail.co'),
  ('mail-temp.com'),
  ('luxusmail.org'),
  ('emltmp.com'),
  ('spymail.one'),
  ('dropmail.me'),
  ('10mail.org'),
  ('zeroe.ml'),
  ('yomail.info'),
  ('linshiyouxiang.net'),
  ('bccto.me'),
  ('chacuo.net'),
  ('027168.com'),
  ('guerrillamail.info'),
  ('mvrht.com'),
  ('mvrht.net'),
  ('crazymailing.com'),
  ('tempail.com'),
  ('tempmailaddress.com'),
  ('emailtemporanea.net'),
  ('correotemporal.org'),
  ('wegwerfmail.de'),
  ('wegwerfmail.net'),
  ('wegwerfemail.de'),
  ('einmalmail.de'),
  ('trash-mail.com'),
  ('byom.de'),
  ('mailtemp.info'),
  ('getairmail.com'),
  ('airmail.cc'),
  ('mailforspam.com'),
  ('spamex.com'),
  ('mytrashmail.com'),
  ('jetable.org'),
  ('mail-temporaire.fr'),
  ('haltospam.com'),
  ('trbvm.com'),
  ('boximail.com'),
  ('inboxbear.com'),
  ('mailsac.com'),
  ('tempmail.us.com'),
  ('smashmail.de'),
  ('emailtmp.com'),
  ('vomoto.com'),
  ('givmail.com'),
  ('zetmail.com'),
  ('nwytg.net'),
  ('nwytg.com'),
  ('pepmail.com'),
  ('hidemail.de'),
  ('dodgit.com'),
  ('mailexpire.com'),
  ('mailzilla.com'),
  ('spambog.com'),
  ('spambog.de'),
  ('spambog.ru'),
  ('trashymail.com'),
  ('kasmail.com'),
  ('tempomail.fr'),
  ('owlymail.com'),
  ('eyepaste.com')
on conflict do nothing;

-- the form, and the domain (or the domain it is a subdomain of) not on the list
create or replace function public.email_allowed(addr text)
returns boolean
language sql
stable
security definer
set search_path = ''
as $$
  select coalesce(
    length(addr) <= 254
    and addr ~ '^[A-Za-z0-9!#$%&''*+/=?^_`{|}~-]+(\.[A-Za-z0-9!#$%&''*+/=?^_`{|}~-]+)*@([A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?\.)+[A-Za-z]{2,24}$'
    and not exists (
      select 1 from public.blocked_email_domains b
       where lower(split_part(addr, '@', 2)) = b.domain
          or lower(split_part(addr, '@', 2)) like '%.' || b.domain
    ),
    false);
$$;
revoke all on function public.email_allowed(text) from public;
grant execute on function public.email_allowed(text) to anon, authenticated;

-- the backstop on auth.users: a new account, or an email being changed to (email_change) or confirmed (email)
create or replace function public.enforce_email_rules()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
begin
  if new.email is not null and (tg_op = 'INSERT' or new.email is distinct from old.email) and not public.email_allowed(new.email) then
    raise exception 'FURRVI: This email address can''t be used.';
  end if;
  if tg_op = 'UPDATE' and coalesce(new.email_change, '') <> '' and new.email_change is distinct from old.email_change
     and not public.email_allowed(new.email_change) then
    raise exception 'FURRVI: This email address can''t be used.';
  end if;
  return new;
end;
$$;

drop trigger if exists enforce_email_rules on auth.users;
create trigger enforce_email_rules
  before insert or update of email, email_change on auth.users
  for each row execute function public.enforce_email_rules();