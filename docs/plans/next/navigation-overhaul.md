# Navigation overhaul: every page one step from the menu, in a new look (D9)

**Status:** approved by the operator on 2026-11-23, with the new look ("Approve it"), recorded as UI-2.

The approved mockups are in [navigation-overhaul-mockups/](navigation-overhaul-mockups/): Home, Run result, New run and Brokerage plans. Each switches between the dark and light themes with its theme button. They are the guide to the look; this plan is the authority on what each page holds.

**The ask.** On 2026-11-23 the operator said: "there are various pages which doesn't exists on any navigation panel and to reach there i would have to find them everytime, do a ui overhaul completely, redesign with proper dashboard like environment and check everylinks and all".

**When it is built.** After D7 (the reasons behind unknown numbers) and D8 (backtesting in market hours) have landed. Both touch `ui/src`.

## 1. What the audit found (`main` at `15ef89f`)

**The routes.** `ui/src/router.tsx` defines 34 routes:
- 18 for every user, sign-in and change password among them;
- 15 admin pages in 4 groups;
- 1 admin page for a single user.

Every in-app link is typed against those routes, so none points nowhere. The trouble is how the pages are reached.

**The side menu names 12 entries:**
- Overview, Strategies, Runs, Sweeps, Compare, Replay, Jobs and Shared with me;
- People, Market data, Costs and rates and System, for admins only.

**Pages with no menu entry**, reached only through a button or link on another page:

| Page | Route | Only from |
| --- | --- | --- |
| New strategy | `/strategies/new` | the strategies list |
| New run | `/runs/new` | Overview's button, a strategy's page |
| New sweep | `/sweeps/new` | a strategy's page |
| An analysis | `/analyses/$id` | a run's or a sweep's result |
| A strategy's version | `/strategies/$id/v/$version` | a strategy's version picker |
| An admin's view of a user | `/admin/users/$id` | Admin, People, Users |
| Change password | `/change-password` | the user menu |

**Admin pages behind a tab strip.** The menu entry opens a group's first page, so 11 of the 15 admin pages show only as tabs inside their group:
- **People:** Usage, Audit.
- **Market data:** Store, Holidays, Events.
- **Costs and rates:** Charges, Sessions, **Brokerage plans**, Repo rate.
- **System:** Settings, Service health.

The operator looked for Brokerage plans on 2026-11-23, and it is one of these.

**Two smaller gaps:**
- **No list of analyses.** One is reached only from the result it belongs to.
- **No search.** There is no way to jump to a page, or to a run or strategy by its name.

## 2. The shape

### The side menu holds every page

Groups expand and collapse, and each remembers its state for the viewer. A **New** item at the top opens New strategy, New run and New sweep.

| Group | Entries |
| --- | --- |
| **Dashboard** | the home page (§2.3) |
| **Build** | Strategies; New strategy |
| **Test** | New run; Runs; New sweep; Sweeps; Analyses (a new list); Compare; Replay |
| **Activity** | Jobs; Shared with me |
| **Admin** (admins only) | **People:** Users, Usage, Audit. **Market data:** Registry and archive, Store, Holidays, Events. **Costs and rates:** Lot sizes, Charges, Sessions, Brokerage plans, Repo rate. **System:** All jobs, Settings (D8's market-hours switch among them), Service health. |
| **Account** | Change password, theme, sign out |

Every admin page is its own entry. The tab strips go, or stay only as a second way in.

### The top bar

- **Breadcrumbs** on every page below a list, for example: Runs › *the run's name* › Analysis › *the analysis's name*.
- **Search**, opened with Ctrl K or ⌘ K. It lists every page the viewer may open, and runs, sweeps, strategies and analyses by their names. A plain user never sees an admin page in it.
- The **job indicator**, the **market status** (and, after D8, whether work is held) and the **user menu**, as today.
- **At 375 wide:** the menu becomes a drawer, and the breadcrumbs shorten to the parent page's name.

### The dashboard home

Overview becomes a dashboard. A plain user sees only their own figures and anything shared with them:

| Card | What it shows |
| --- | --- |
| Activity | jobs running and queued, the last ones finished |
| Recent results | the last runs and sweeps, each with its net P&L and its basis |
| Strategies | recently changed, with buttons for a run and a sweep |
| Data | the archive's newest day, the store's days, the market's status |
| Admin (admins only) | users, storage against quota, any service problem |

Each card links to its page. Empty states say how to fill them.

## 3. Every link checked, by test

1. **A unit test.** Every route in the route tree is either in the menu or a detail page with a parent named in its breadcrumbs. Search lists every menu page. Adding a route without a home in the menu fails the test.
2. **A crawl journey, run as an admin and as a plain user, at 1280 and 375 wide.**
   - It opens every menu entry and every link on each page it reaches.
   - It asserts each lands on a known route, with no error page, "not found" or empty frame.
   - It asserts a plain user never reaches an admin page.
3. **The existing journeys** keep passing. Selectors that move with the menu are updated in the same commit.

## 4. The look (UI-2)

The operator chose one design with two themes: look A as dark and look B as light.

| Token | Dark (Terminal) | Light (Studio) |
| --- | --- | --- |
| Page | `#0B0E11` | `#F4F6F8` |
| Menu | `#0F1318` | `#FFFFFF` |
| Panel | `#12161B` | `#FFFFFF` |
| Border, rule | `#222A33`, `#1B2129` | `#E2E6EB`, `#EEF1F4` |
| Text, muted, soft | `#E6EAF0`, `#9AA4B2`, `#C9D1DB` | `#0F172A`, `#5B6474`, `#374151` |
| Accent, on accent | `#F2A93B` (amber), `#111111` | `#0B6B53` (emerald), `#FFFFFF` |
| Accent tint | `#2A2216` | `#E7F4EF` |
| Gain, loss, unknown | `#3FB950`, `#FF7B72`, `#F2A93B` | `#0B6B53`, `#B42318`, `#8A5A00` |

**Type.** Both themes share it:
- Inter for text;
- Space Grotesk for titles and large numbers;
- IBM Plex Mono for tables, figures, labels and keys.

The fonts are self-hosted, as Geist is today.

**Shape.** Panels have 12 to 14 px corners. The menu's items are 32 to 34 px tall.

**The theme.**
- The theme switch in the top bar remembers the viewer's choice.
- The first visit follows the system's setting.
- Every text colour passes 4.5:1 in both themes.

**What stays.**
- UI-1: no `px` in the code. The sizes above are the mockups'; the code writes them in `rem`.
- The shared parts in `ui/src/components/`, restyled, not rewritten.
- Every page's content, route, payload and formula. Every number keeps its name and its basis wording.
- §2's rules in [dashboard.md](dashboard.md).

## 5. How it would be built

These tracks run in parallel once D7 and D8 have landed:

| Track | Task |
| --- | --- |
| `shell` | the two themes (§4: tokens, fonts, the switch), the menu with every page, the New buttons, breadcrumbs, search, and the mobile drawer |
| `home` | the dashboard home and the Analyses list |
| `links` | the route test and the crawl journeys. They start on the routes as they are, and turn green as `shell` lands. |

Once `shell` lands, a fourth task restyles the remaining pages to the tokens, against the mockups, and checks each page in both themes:
- the run result and the sweep result;
- run setup and sweep setup;
- the builder;
- the admin pages.

A close then rewrites [dashboard.md](dashboard.md) and runs the whole suite.

## 6. What the operator chose

1. **The look:**
   - "New look, mockups";
   - then, of three looks, "i like A and B for light and Dark Versions";
   - then the merged design: "Approve it".
2. **The shape in §2:** approved with the design. That includes the Analyses list, search, and every admin page as its own menu entry, with the tab strips kept at most as a second way in.
