-- The shop (phase 6, step 3): the items you own, mirrored like the other tables,
-- with the same rules (see 20261118120000_lockin_schema.sql).

create table public.owned_item (
    user_id     uuid not null default auth.uid() references auth.users (id) on delete cascade,
    id          text not null,
    item_id     text not null,
    bought_at   text not null,
    active      integer not null default 0,
    updated_at  text not null,
    deleted     integer not null default 0,
    synced_at   timestamptz not null default now(),
    primary key (user_id, id)
);

alter table public.owned_item enable row level security;
revoke all on public.owned_item from anon, authenticated, public;
grant select, insert, update on public.owned_item to authenticated;

create policy "read own rows" on public.owned_item for select to authenticated
    using (user_id = (select auth.uid()));
create policy "add own rows" on public.owned_item for insert to authenticated
    with check (user_id = (select auth.uid()));
create policy "change own rows" on public.owned_item for update to authenticated
    using (user_id = (select auth.uid()))
    with check (user_id = (select auth.uid()));

create trigger keep_newer before update on public.owned_item
    for each row execute function public.lockin_keep_newer();
create trigger set_synced_at before insert or update on public.owned_item
    for each row execute function public.lockin_set_synced_at();
create index owned_item_pull_idx on public.owned_item (user_id, synced_at);
