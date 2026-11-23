# Navigation overhaul: every page one step from the menu, in a new look (D9)

**Status: built in D9** (2026-11-23, [the build log record](../../records/buildlog.json) D9): `e2c8433` the themes, the menu, breadcrumbs and search; `5889bd9` the home and the Analyses list; `bf71077` every link checked; `32cbb3f` the charts in both themes; `ad9eb5a`, `97aefc7`, `b37748f` and `6a5763d` the results, the setups, the builder and admin in the new look; `b88c2cd` the steadiness journeys standing alone; and the close. [The dashboard](../../plans/next/dashboard.md) describes what is built. Approved by the operator on 2026-11-23 with the new look ("Approve it"), recorded as UI-2; since then UI-3 changed its gain and loss (§4), UI-4 kept it to the desktop (§2) and UI-5 put one read-only line in a shared or another user's header.

**Where the build differs from this plan:** Overview is named Home; a breadcrumb names the list above a page and not a chain (an analysis's is Analyses, the page's own title naming its run or sweep), and an admin page's is Admin and its group; the theme switch sits in the top bar, not the Account group, which holds Change password and Sign out; search lists the pages until something is typed, and at most 40 matches; the menu still folds to its icons, as D3 built it.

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

**Not built (UI-4, 2026-11-23):** D9 designs the desktop only. No 375-wide drawer and no shortened breadcrumbs were built: D3's drawer still opens the menu below 48 rem, restyled only by the tokens, the breadcrumbs stay whole, and at that width the search button and the market chip are hidden. The crawl and the 375-wide journeys that already existed keep passing; none was parked.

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
| Gain, loss, unknown | `#1DE38F`, `#F83C5C`, `#F2A93B` (UI-3) | `#0B6B53`, `#B42318`, `#8A5A00` |

**Gain and loss (UI-3, 2026-11-23).** Only these changed from UI-2. Dark takes the trading terminal's mint `#1DE38F` and crimson `#F83C5C` in place of UI-2's `#3FB950` and `#FF7B72`, for text, tiles and charts alike. Light keeps `#0B6B53` and `#B42318` for text and tiles, and its charts draw gain as `#43957B`, which is about 3.6:1 on white and so too light for text. Each pair stays apart for a red-green colour-blind viewer (deuteranopia deltaE 14.5 dark, 13.2 light), and every number keeps its sign.

**Type.** Both themes share it:
- Inter for text;
- Space Grotesk for titles and large numbers;
- IBM Plex Mono for tables, figures, labels and keys.

The fonts are self-hosted, as Geist was, from `@fontsource` 5.3.0.

**Shape.** Panels have 12 to 14 px corners. The menu's items are 32 to 34 px tall.

**The theme.**
- The theme switch in the top bar remembers the viewer's choice.
- The first visit follows the system's setting.
- Every text colour passes 4.5:1 in both themes.

**What stays.**
- UI-1: no `px` in the code. The sizes above are the mockups'; the code writes them in `rem`.
- The shared parts in `ui/src/components/`, restyled, not rewritten.
- Every page's content, route, payload and formula. Every number keeps its name and its basis wording.
- §2's rules in [dashboard.md](../../plans/next/dashboard.md).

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

A close then rewrites [dashboard.md](../../plans/next/dashboard.md) and runs the whole suite.

## 6. What the operator chose

1. **The look:**
   - "New look, mockups";
   - then, of three looks, "i like A and B for light and Dark Versions";
   - then the merged design: "Approve it".
2. **The shape in §2:** approved with the design. That includes the Analyses list, search, and every admin page as its own menu entry, with the tab strips kept at most as a second way in.
