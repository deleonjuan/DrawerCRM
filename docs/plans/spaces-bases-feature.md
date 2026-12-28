# Plan: Spaces and bases

Status: implemented and checked in the web build with a scratch database (see §9). §10 records where the code differs from this plan.
Builds on: [tables-feature.md](tables-feature.md), where tables, folders and views belong to a base.

---

## 1. Brief

- A user can create several **spaces**, and each space holds several **bases**. Every table
  already belongs to a base (`table_meta.base_id`), and every base to a space (`base.space_id`).
- After login, the app opens a new **Bases screen**:
  - it shows the space the user was last in, with that space's bases;
  - the space name is a dropdown that switches spaces, and the list updates when you switch;
  - a **New space** button opens a dialog that asks for the space's name;
  - a **New base** button creates a base in the current space.
- If there are no spaces yet, the screen opens the "create your first space" dialog by itself.
  After the space is created, the app goes to that space's Bases screen.
- Opening a base shows the existing tables screen (sidebar plus main area).
- The top of the sidebar has:
  - a **`<`** button that goes back to the Bases screen of that base's space;
  - a **base dropdown** that switches between the bases of the same space.

Done means: everything in §9 passes in the app, and `cargo test` passes.

---

## 2. What the reference projects do

Read from the code: Teable at commit `97882e1eb` (`~/Documents/p_dev/teable`) and basekit-starter-pack
(`~/Documents/p_dev/basekit-starter-pack`).

| # | Finding | Where |
|---|---------|-------|
| R1 | Space → Base → TableMeta. A base has `space_id` and a float `order`. Spaces are listed oldest first. | `template.prisma` (`Space`, `Base`); `space.service.ts:210` `orderBy createdTime asc` |
| R2 | A new space gets a unique name. With no name it's "Space", and a clash becomes "Space 2", "Space 3", … | `space.service.ts:232-272`, `packages/core/src/utils/get-uniq-name.ts` |
| R3 | The last place a user visited is stored as a row in **`user_last_visit`**: (`resource_type`, `resource_id`, `parent_resource_id`, `last_visit_time`), unique per user and resource. Space, base, table and view visits are each recorded. | `UserLastVisit` model; `user/last-visit/last-visit.service.ts` (`spaceVisit`, `updateUserLastVisit`) |
| R4 | When there's no recorded visit, the lookup falls back to the parent's first child. | `last-visit.controller.ts:51` |
| R5 | The space list shows each base with when it was created and when it was last opened ("Abierto por última vez"). | screenshot; `space.controller.ts:278` `GET :spaceId/base` |
| R6 | Basekit's tenant switcher is a Popover of names with a check mark on the current one. Switching resets all state, because everything is tenant-scoped. | `modules/tenant/components/TenantSwitcher.tsx` |

We have no users yet, so R3 becomes a visit table **without a user column**. A `user_id` column can be
added when sign-in becomes real, and the logic stays the same.

---

## 3. Data model: migration `0003_spaces_bases.sql`

```sql
-- Last place visited (Teable's user_last_visit, single-user for now).
CREATE TABLE last_visit (
  resource_type      TEXT NOT NULL,          -- 'space' | 'base'
  resource_id        TEXT NOT NULL,
  parent_resource_id TEXT NOT NULL,          -- '' for spaces, space id for bases
  last_visit_time    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  PRIMARY KEY (resource_type, resource_id)
);
CREATE INDEX last_visit_parent ON last_visit(resource_type, parent_resource_id, last_visit_time);
```

- "When a base was last opened" is the `last_visit_time` of its `base` row, and "the last space"
  is the newest `space` row. No new columns are needed on `space` or `base`.
- `bootstrap::ensure_default` is **removed**, so a new install starts with no space and the UI
  asks for one. Existing databases keep their "Default space" and "Default base", and the tables
  in them stay where they are.

## 4. Backend

New and changed files in `src/server/`:

| File | Contents |
|---|---|
| `repos/space_repo.rs` | `insert`, `list` (oldest first), `get`, `names` |
| `repos/base_repo.rs` | adds `insert`, `list_in_space` (joined with the visit time, `created_ago_secs`, `opened_ago_secs`), `get`, `names_in_space`, `max_order` |
| `repos/visit_repo.rs` | `touch(type, id, parent)` (upsert), `latest(type, parent)` |
| `services/space_service.rs` | `create_space(name?)` (unique name, R2), `list_spaces`, `last_space` (R3, then R4), `visit_space` |
| `services/base_service.rs` | `create_base(space_id, name?)` (unique within the space, order at the end), `list_bases(space_id)`, `get_base`, `open_base(base_id)`, which records the base and its space as visited |
| `services/names.rs` | `uniq_name(name, existing)`, a port of Teable's `getUniqName`, with tests |
| `bootstrap.rs` | removed (`current_base` goes too) |

The server computes how long ago something happened (`strftime('%s','now') - strftime('%s', t)`), so
the client doesn't need a clock or a date library. That matters because there's no system time in WASM.

### Server functions (`modules/spaces/queries`, `modules/bases/queries`)

| Fn | Route | Notes |
|---|---|---|
| `list_spaces()` | `GET /api/space` | Oldest first. |
| `create_space(name)` | `POST /api/space` | Validated name, made unique. |
| `get_last_space()` | `GET /api/space/last` | `Option<SpaceDto>`: the last visited space, else the first, else None. |
| `visit_space(space_id)` | `POST /api/space/{id}/visit` | Records the visit (R3). |
| `list_bases(space_id)` | `GET /api/space/{id}/base` | `Vec<BaseListItem>`: base plus created and opened "ago" seconds. |
| `create_base(space_id, name?)` | `POST /api/space/{id}/base` | Default "Untitled base", made unique within the space. |
| `rename_base(base_id, name)` | `PUT /api/base/{id}/name` | Inline rename in the list. |
| `open_base(base_id)` | `POST /api/base/{id}/open` | Records the visit and returns `BaseDto` (with `space_id`) for the sidebar. |

The server checks every id it receives (`NotFound`), and every name goes through `validate::name`.

## 5. Routes

```rust
#[route("/login")]                Login {},
#[layout(AuthGuard)]
  #[route("/")]                   Spaces {},                 // → last space, or the first-space dialog
  #[route("/space/:space_id")]    SpacePage { space_id },    // the Bases screen
  #[nest("/base/:base_id")]
    #[layout(BaseLayout)]                                    // sidebar + main (was AppLayout)
      #[route("/")]               BaseHome { base_id },      // "pick or create a table"
      #[route("/table/:table_id")] TablePage { base_id, table_id },
```

- Login goes to `Spaces {}` instead of `Home {}`, and the `home` module is removed.
- `BaseLayout` takes `base_id` from the route and keys its contents by it, so switching bases
  resets the sidebar tree and the selection (R6). It calls `open_base(base_id)` once per base.

## 6. Frontend

```
src/components/
  dialog.rs             modal: backdrop, panel, title, Escape and backdrop close (optional), focus
  dropdown.rs           trigger + Popover list with a check on the current item and a footer slot (R6)
  relative_time.rs      "just now / 5 minutes ago / 3 months ago" from a seconds-ago value (+ tests)
src/modules/spaces/
  spaces_page.rs        `/`: load the last space, then redirect; with none, a dialog you can't dismiss
  space_page.rs         `/space/:id`: Page { title: SpaceSwitcher, actions: [New base][New space] }
  components/space_switcher.rs     dropdown of spaces + "Create a space"
  components/create_space_dialog.rs  name input, Cancel / Create; Enter submits
  components/bases_list.rs         rows: icon, name (EditableText), created, last opened; click opens
  queries/spaces.rs
  hooks/use_spaces.rs   spaces resource + refresh, shared by the page and the switcher
src/modules/bases/
  base_layout.rs        was layout/app_layout.rs, now keyed by base_id
  base_home.rs          empty state + "New table"
  components/base_switcher.rs      sidebar top: [<] [Base name ▾]
  queries/bases.rs
```

- `Page`'s title becomes an `Element` slot (`title_slot`), so a page can put a component, such as the
  space dropdown, where the title goes. The plain `title: String` stays for every other page.
- `NodeTree` gets its base id from the route instead of `get_current_base`.
- `Route::TablePage` gains `base_id`, and every link and navigation passes it.
- Styling follows the screenshots:
  - the Bases screen is a full-width page without the tables sidebar;
  - the list uses the grid's dark rows;
  - the dialog is a centred dark card with Cancel and Confirm buttons.

## 7. Steps

1. Migration, repos, services, names, and tests, including:
   - unique names;
   - the last-space fallback;
   - `open_base` recording both visits;
   - bases belonging only to their own space;
   - a missing space giving NotFound.
2. DTOs and server functions. Check that `cargo check` passes for both features.
3. Routes, `BaseLayout`, `TablePage { base_id, … }`, and `NodeTree` taking the base id from the route.
4. The reusable `Dialog`, `Dropdown` and `relative_time`.
5. The Bases screen: switcher, list, new base, new space, first-space flow.
6. The sidebar's base switcher and back button.
7. Check it in a browser with a scratch database: first run, create a space, create bases, switch
   spaces, open a base, switch bases, go back.

## 8. Out of scope

Deleting spaces or bases, the trash, renaming spaces, collaborators and invitations, templates,
favourites, reordering bases by drag, and search across spaces.

## 9. Acceptance

- [x] A fresh database: after login, the "Create your first space" dialog appears and can't be closed. Creating "Clínica" goes to `/space/<id>`, which shows "Clínica" and an empty base list.
- [x] "New base" adds "Untitled base" to the list. Its name can be edited in place. Clicking the row opens `/base/<id>` with the tables sidebar.
- [x] Sidebar: "<" goes back to that space's Bases screen, and the base dropdown lists the space's bases and switches between them, loading that base's tables.
- [x] "New space" opens the dialog, and creating a space switches to it. The space dropdown switches back, and the base list follows.
- [x] After a restart and login, the Bases screen opens the last space visited.
- [x] Tables created in base A don't appear in base B.
- [x] `cargo test` passes.

## 10. Changes made during implementation

- **No inline rename in the base list.** A click on a row opens the base, so a double-click to rename would conflict with it. `base_service::rename_base` exists and is tested, but there's no server function or UI for it yet.
- **New base** stays on the Bases screen and adds the base to the list, as Teable does. You open it by clicking the row.
- **`BaseLayout(base_id)`** gets `:base_id` straight from the router's `#[nest]` (the router passes nest params to layouts). It renders a `BaseShell` keyed by base id.
- **The current base** (`CurrentBase`) is provided by `BaseShell` from `open_base`. The sidebar switcher and `BaseHome` read it.
- **Dropdown in the sidebar:** the menu spans the whole switcher row, because `#sidebar` clips anything that overflows it.
- **Tests:** there are 22 in total (`cargo test --no-default-features --features server`). The new ones are `spaces_and_bases::*`, `names::makes_names_unique` and `relative_time::formats`.
- **Old links** like `/table/<id>` no longer match, because tables now live under `/base/<id>/table/<id>`. The desktop app always starts at `/`, so this only affects bookmarks in a web build.
