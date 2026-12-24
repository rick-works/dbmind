# DBmind

**[简体中文](README.zh-CN.md) | English**

🌐 **Website**: <https://www.dbmind.top/> · 🏠 **Repository**: <https://gitee.com/rick-works/dbmind> (GitHub mirror: <https://github.com/rick-works/dbmind>)

[![release](https://img.shields.io/badge/release-v2.6.0-0a7cff)](https://gitee.com/rick-works/dbmind/releases)

**Give your database a brain** — DBmind (Database + Mind) is an AI-native **database & ops workbench**: one client for every database in your stack, plus **server ops, API testing, everyday tools and notes** in the same workspace; AI that explains, optimizes and fixes your SQL.

Runs locally, your data never leaves your network. Rust core + Vue 3 frontend + Java agent bridge (JDBC drivers), available as Web / Desktop / CLI / MCP.

## Features

| Module | Description |
|---|---|
| **🧭 New workspace** | Six entries in the top bar — **Home / Servers / Databases / API Test / Tools / Notes** — each keeps its state when you switch (keep-alive). Home puts SSH hosts and database connections in one list, with one-click actions to add a host, add a connection or open Settings. The right side holds website / GitHub / AI / task center / refresh / theme (system · light · dark) / language / update check / settings; on narrow screens they fold into "More". All UI preferences and workspace data live in the local database, so changing ports or clients loses nothing |
| **🖥️ Server operations** | SSH hosts with groups, pinning and environment tags (DEV / TEST / PROD), multi-host tabs; an overview of CPU cores / model and 1 / 5 / 15-minute load, memory and swap, every mounted disk, kernel / OS / addresses / uptime, with live refresh and trends; a built-in xterm terminal (completion / history / reconnect), SFTP files (browse / upload / download / mkdir / rename / delete / preview / progress and cancel), processes (killable) / services / ports / logs; an **AI ops assistant** with read-only Q&A and agent auto-execution (risky actions need approval), context usage and compression; hosts can also be configured with Windows RDP |
| **🔌 API testing** | Requests are sent by the backend, so browser CORS never applies; Params / Headers / JSON / XML / Raw / form / form file, Bearer / Basic / APIKey auth; `{{baseUrl}}` environment variables and dynamic variables; collections, environments and history; assertions (status / time / JSONPath / header / body) with variable extraction written back to the environment; cURL import, batch runs, concurrent load tests (QPS, success count, P50 / P95 / P99, error breakdown); a local capture proxy (default port 8899, install its CA for HTTPS, replay as request, export HAR) |
| **🧰 Everyday tools** | **47 tools in five groups**: JSON 11 (format & validate / escape / key sort / merge / ↔ YAML / XML / CSV / URL params / JSON Schema / entity classes), encoding & crypto 11 (JWT / Base64 / 32 / 58 / URL / Unicode / Escape / HTML entities / Morse / hash / AES / random), text formatting 11 (SQL / XML / CSS / HTML format & minify, Cookie / HTTP Header / URL param parsing, text stats, diff, line tools, case conversion), conversion 7 (timestamp / radix / hex text / case / color / byte units / px-rem-em), network & dev 7 (URL parser / regex / Cron / IPv4 subnet / QR code / User-Agent / HTTP status) — all computed locally, no network needed |
| **📝 Notes workspace** | Notebooks / tags / favourites / pinning / trash / full-text search; Markdown edit, split and preview modes with a toolbar (headings / bold-italic-strike / inline code / quote / lists / tasks / tables / hr / links / images); import Markdown or JSON backups, export Markdown / HTML / plain text / JSON; bodies and images are stored in the local database (`notes.state`, `~/.dbmind/notes-assets/`), so changing ports loses nothing |
| **🤖 Deep AI integration** | Explain / optimize / rewrite / fix / diagnose / chat — six one-click actions. AI-generated SQL can be verified with EXPLAIN and a dry run. **Context usage ring and breakdown** are visible, and at **80% earlier turns are compressed into a summary** automatically so the chat continues (persisted across sessions); **deep-thinking** steps are shown, messages can be edited and resent or copied; monthly token budget alerts; an MCP server exposes the whole workbench to any AI client (see [AI, more than a chat box](#ai-more-than-a-chat-box)) |
| **🧠 AI teammate** | "Autonomous check" works the database itself: inspects table structures, suggests missing indexes, reads sync / backup status and dry-runs read-only queries — every change becomes a **change request** you approve (high-risk ones ask twice, and an applied one can be undone). Long-term memory keeps your conventions, conversations are saved and resumable, and each answer footnotes its token cost |
| **🧩 Skill plugins** | Extend the AI with **declarative skill packages** — a manifest plus prompts, **never executables** (installing a bundle that contains `.exe` / `.js` / `.jar` is refused). Install from the official catalog in one click or from a local zip, enable / disable per plugin, upgrade in place. A skill lives **inside the conversation**: pick it in Skills and every following turn keeps its persona and checklist |
| Field masking | Replace sensitive columns by table + column with an **MD5 / SHA-256 digest or an AES-256 ciphertext** (`f3a9c2…`) — one rule set, four switches: **what is sent to the model** (context sample rows and the agent's read-only results), **what the MCP server returns to external clients**, **how the result grid renders** (display only), and **exported files** (CSV / Excel / JSON / SQL carry the masked values); wildcards like `*_phone` and a one-click "common sensitive columns" seed are included, and your data is never modified |
| Multi-datasource | **26 engines, one client** — relational (MySQL, MariaDB, GreatSQL, TiDB, OceanBase, PostgreSQL, KingbaseES, HighGo, openGauss, Vastbase, Oracle, SQL Server, IBM Db2, DM), analytical / OLAP (ClickHouse, Doris, StarRocks, Databend, RisingWave), embedded & file (SQLite, DuckDB, H2, Derby) and NoSQL (Redis, MongoDB, Elasticsearch). Drivers download on demand; the per-engine capability matrix is under [Supported engines](#supported-engines) |
| SQL editor | Monaco-based: completion, formatting (named `:params` kept intact), multi-statement runs with per-statement timing, history, snippets (right-click → Save / Insert, stored locally and kept across sessions), template variables (a global `:name` library managed via a toolbar dialog — the editor completes on `:`, saved defaults apply without prompting, missing ones ask once and auto-save; function values like `NOW()` are written as-is), stop execution mid-flight. 13 command shortcuts (run `Ctrl+Enter`, format `Shift+Alt+F`, comment `Ctrl+/`, copy as `IN` list `Ctrl+Shift+X`…), all rebindable — see [Keyboard shortcuts](#keyboard-shortcuts) |
| Transaction mode | Writes are not auto-committed: edit → verify → commit or roll back. Bound to the editor's session on every JDBC engine; switching the mode off rolls back first, and SQLite (no session transactions) hides the button instead of failing on click |
| In-grid editing | Double-click a cell → buffered changes → batched UPDATE (inside the transaction if enabled); snapshot guards void stale buffers after re-paging rather than editing the wrong row. Row cap defaults to unlimited (settable 100–100000), statement timeout 300 s (1–600) |
| Huge result sets | Virtual scrolling + server-side paging + response compression (4.2MB → 233KB measured); total counts computed async without blocking rows |
| Table & object designer | Columns, types, defaults, comments and indexes edited in a grid with the exact `ALTER` previewed first; new table / index / view / trigger forms generate DDL before running; unsupported options are greyed out with the reason (SQLite only renames columns; ClickHouse / Doris table options are fixed after creation) |
| Users & privileges | Users and roles per engine with a privilege matrix by scope (global / server / database / schema / table / routine). Every tick previews the precise `GRANT` / `REVOKE` diff and only the changed privileges are submitted; every privilege name read back is shown as a column, none hidden. Db2 / Derby users come from external authentication and the UI says so |
| Monitoring | Sessions, locks and per-database metrics with in-place kill — MySQL, MariaDB, PostgreSQL, KingbaseES, SQL Server, ClickHouse, Doris. Other engines answer "not supported + why" instead of drawing empty charts |
| ER diagram | Relations from real foreign keys plus naming conventions (inferred links carry a confidence), drag / zoom / search / export PNG + SVG. Pure rules — no model calls, zero tokens |
| Compare & transfer | Structure diff (type / length / nullable / default / PK / index / FK) and key-based data diff (10–500 sample rows, ~2M rows per side, binary columns skipped), then a wizard that transfers tables, views, routines, triggers and events with `insert`, `truncate_insert` or `upsert`. Same-instance transfers run `insert … select` inside the database — 6 s for 200k rows × 6 columns versus 239 s through the client; cross-instance uses slicing, parallel streams and link compression (239 s → 35 s) |
| Data transfer | Export CSV / Excel / JSON, plus INSERT / UPDATE / DELETE / DDL scripts; no row cap (paged out 50k at a time), multi-table exports packed as zip; import CSV / JSON / xlsx (256 MB per file, 200 rows per batch, legacy `.xls` refused) |
| Task center | Export / import / dump / compare / sync / backup / restore / test-data all run in the background with live phase, rows and rate; 4000 log lines per task; cancel really stops both ends and is reported as cancelled, not as failed; artifacts land in a temp dir and are removed after download |
| Backup & test data | Native dump / restore per engine, plus generated test data for scratch tables |
| Object search | Find tables, views and procedures across the whole connection without expanding the tree |
| Production guard | Mark a connection as PROD: badge everywhere, every data- or structure-changing action (script, DDL, grid edit, import, sync, restore) blocked by default while queries stay untouched, write confirmation, full audit trail |
| Data pivot | Frame-select to aggregate (count / sum / avg / min / max), group and drill down — computed in the browser from rows already fetched, so no extra query hits the database (2000 groups kept, TOP-N 10–100) |
| Driver manager | Download, update and repair drivers from Maven with live progress; point it at a private mirror for air-gapped networks. Drivers load in a separate Java 17+ host, so a bad driver cannot take the client down |
| Self-maintenance | A startup background pass reclaims metadata-database holes (only when ≥8 MB and >20% of pages are free), deletes load temp files older than 24 h and keeps the newest 500 task snapshots (805 MB → 54 MB measured); clearing logs / cache reclaims on the spot. Query history and audit rows are never touched |

## Supported engines

| Group | Engines |
|---|---|
| Relational · 14 | MySQL, MariaDB, GreatSQL, TiDB, OceanBase, PostgreSQL, KingbaseES, HighGo, openGauss, Vastbase, Oracle, SQL Server, IBM Db2, DM (Dameng) |
| Analytical · 5 | ClickHouse, Doris, StarRocks, Databend, RisingWave — grouped aside as OLAP in the connection picker |
| Embedded / file · 4 | SQLite, DuckDB, H2, Derby — local files or in-process; no server |
| NoSQL · 3 | Redis, MongoDB, Elasticsearch |

Four more engines (GaussDB, GoldenDB, SelectDB, UXDB) are implemented but stay hidden until they pass a real-instance run — no half-tested logos in the picker.

Not every engine does everything, and the UI says so instead of pretending:

- **Session transactions** — every JDBC engine; SQLite uses the native driver and hides the button.
- **Users & privileges** — MySQL / MariaDB / PostgreSQL / KingbaseES / SQL Server / Oracle / ClickHouse / Doris / H2; Db2 and Derby authenticate users externally and say so.
- **Monitoring** — MySQL / MariaDB / PostgreSQL / KingbaseES / SQL Server / ClickHouse / Doris; anything else answers "not supported + reason".
- **Table structure editing** — negotiated per engine; unsupported items are greyed out with the reason (SQLite only renames columns; ClickHouse / Doris table options are fixed after creation).
- **Data transfer** — relational and analytical engines; SQLite / DuckDB / H2 / Derby and the three NoSQL engines have no target write channel, so the entry point does not appear.
- **DDL view** — native where the engine exposes it; Db2 / Derby synthesize it from column metadata rather than showing an empty box.

## Screenshots

Light and dark themes, switchable at any time; Settings is now a single dialog with 4 groups and 22 tabs.

| Screen | Light | Dark |
|:--|:-:|:-:|
| **Home**<br>hosts and connections in one list | <img src="docs/images/home-light.png" width="330" alt="Home (light)"> | <img src="docs/images/home-dark.png" width="330" alt="Home (dark)"> |
| **Server ops · overview**<br>CPU / memory / disk / load and trends | — | <img src="docs/images/ops-dark.png" width="330" alt="Server ops overview (dark)"> |
| **Server ops · terminal**<br>terminal, SFTP, processes / services / ports / logs, AI assistant | — | <img src="docs/images/ops-terminal-dark.png" width="330" alt="Server ops terminal and AI assistant (dark)"> |
| **API testing**<br>request, assertions, response, collections / envs / history | <img src="docs/images/api-light.png" width="330" alt="API testing (light)"> | <img src="docs/images/api-dark.png" width="330" alt="API testing (dark)"> |
| **SQL editor**<br>completion, timings | — | <img src="docs/images/sql-editor-dark.png" width="330" alt="SQL editor (dark)"> |
| **AI assistant**<br>context usage, advice and conclusions | — | <img src="docs/images/ai-assistant-dark.png" width="330" alt="AI assistant (dark)"> |
| **Table data**<br>advanced search, paging | — | <img src="docs/images/table-data-dark.png" width="330" alt="Table data (dark)"> |
| **Everyday tools**<br>JSON format, validate, minify | — | <img src="docs/images/tools-dark.png" width="330" alt="Everyday tools (dark)"> |
| **Notes workspace**<br>notebooks, tags and Markdown preview | <img src="docs/images/notes-light.png" width="330" alt="Notes (light)"> | <img src="docs/images/notes-dark.png" width="330" alt="Notes (dark)"> |
| **Settings center**<br>4 groups, 22 tabs | — | <img src="docs/images/settings-dark.png" width="330" alt="Settings center (dark)"> |
| **Data transfer**<br>source to target | <img src="docs/images/data-transfer-light.png" width="330" alt="Data transfer (light)"> | <img src="docs/images/data-transfer-dark.png" width="330" alt="Data transfer (dark)"> |
| **Schema / data compare**<br>diff one by one | <img src="docs/images/compare-light.png" width="330" alt="Compare (light)"> | <img src="docs/images/compare-dark.png" width="330" alt="Compare (dark)"> |
| **Monitoring**<br>sessions, QPS, locks | <img src="docs/images/monitor-light.png" width="330" alt="Monitoring (light)"> | <img src="docs/images/monitor-dark.png" width="330" alt="Monitoring (dark)"> |
| **Users & privileges**<br>grant and revoke | <img src="docs/images/users-light.png" width="330" alt="Users (light)"> | <img src="docs/images/users-dark.png" width="330" alt="Users (dark)"> |
| **Task center**<br>history and timings | <img src="docs/images/tasks-light.png" width="330" alt="Task center (light)"> | <img src="docs/images/tasks-dark.png" width="330" alt="Task center (dark)"> |
| **Drivers**<br>download or upload | <img src="docs/images/drivers-light.png" width="330" alt="Drivers (light)"> | <img src="docs/images/drivers-dark.png" width="330" alt="Drivers (dark)"> |
| **AI models**<br>multi-model, temperature | — | <img src="docs/images/models-dark.png" width="330" alt="AI models (dark)"> |
| **Scripts**<br>scripts and variables | — | <img src="docs/images/scripts-dark.png" width="330" alt="Scripts (dark)"> |
| **Table context menu**<br>common actions in place | — | <img src="docs/images/menu-table-dark.png" width="330" alt="Table context menu (dark)"> |

## AI, more than a chat box

Most tools bolt on a chat window; DBmind bakes AI into **every step of database work**:

- **Six ready-to-use actions** — select SQL and hit explain / optimize / rewrite; on execution errors hit "AI fix" (full error context attached); "diagnose" for performance issues; free-form chat for everything else
- **Context usage you can see, and automatic compression** — a context usage ring and breakdown sit at the top of the chat; near 80% of the window, earlier turns are compressed into a summary that later answers build on. The summary is persisted with the session, so resuming on another client does not start over; a monthly token budget can raise alerts
- **Deep thinking and message actions** — with deep thinking on, thought steps and conclusions are rendered separately (thoughts fold into a thinking block, the conclusion stays readable); messages can be edited and resent (truncates that turn and everything after it, then sends again) or copied
- **Skills, built in or installed** — pick a skill in Skills and it rides along with the conversation: the message bubble shows which one spoke, and later turns keep following it. **Skill plugins** add your own checklist (SQL review, error triage, table design…) as a package; writing one is a manifest plus two Markdown files
- **A teammate, not a chat box** — "Autonomous check" calls tools on its own: inspects table structures, suggests the indexes you are missing, reads sync / backup status, dry-runs read-only queries. Anything that touches data becomes a **change request** — approved by you, confirmed twice when high-risk, and undoable after it runs. Multi-turn picks up where the last answer ended, and naming two tables expands two tables
- **It remembers your conventions** — say "remember: amounts in this database are stored in cents" once and it comes along next time; memories are tagged "you said" / "AI inferred" and can be deleted. Conversations are saved, so "continue" continues
- **Context is budgeted, not the whole schema dumped in** — large databases no longer ship hundreds of table names; a library-level question ("what is this database for") now gets the full table list with comments (about 2.7k tokens for 395 tables, versus hundreds of thousands for every column). Measured on one fix: 2345 → 956 prompt tokens, chat 2404 → 1030. Every answer footnotes its token cost, and a zero-cost breakdown shows where the request went
- **Verify AI answers before they land** — one click to view the **execution plan** or **dry-run** AI-generated SQL (costs no AI calls); hallucinations never reach your database
- **AI channel is read-only by default** — writes via AI / MCP are blocked until explicitly allowed: the smartest model cannot bypass safety policy
- **MCP server** — built-in `dbmind-mcp` (stdio): exposes queries, metadata and schema browsing as **tools** to any MCP-capable AI client (Claude Desktop, etc.)
- **Bring your own model** — endpoint and key are yours to configure; conversations only pass through services you control

## What the AI actually sends

Worry about data usually means "I don't know what leaves the machine". Instead of a privacy slogan, here is one request, laid out. Judge for yourself whether an external model is acceptable.

**There is no relay server.** Requests go from your machine straight to the endpoint you configured under Settings → AI (OpenAI-compatible). AI is off by default: with no model configured, not a single byte is sent.

**What goes out (the complete content of one question)**

| Content | Exactly what | When |
|---|---|---|
| Your question | The prompt, the current SQL, the error text, plus the last 6 messages (6000 characters combined, long ones trimmed in the middle) | Every request |
| Table structure | Table name + column name / type / nullable / default / primary key (**column comments are not sent**) | Tables named or detected in the question, at most 40; otherwise the first 8 |
| One sample row | **1 real row** per expanded table, first 20 columns, every value cut to 24 characters | Together with the structure |
| Field masking (opt-in) | Columns matched by a rule leave as an MD5 / SHA-256 digest or AES-256 ciphertext (`f3a9c2…`) | When rules exist under Settings → Field masking and the AI switch is on |
| Table catalogue | Table names + table comments (no column structure) | Library-level questions like "what is this database for" |
| Team terms / examples | The glossary and accepted SQL examples you entered under AI Knowledge | If configured |
| Long-term memory | Conventions you stated ("amounts are in cents") | If that connection / database has memories |
| Compressed summary | The summary produced when earlier turns were compressed (generated automatically near the context limit) | On every request once the session has been compressed |
| Built-in prompts | Persona and dialect rules (plain text, none of your data) | Every request |
| Skill plugin prompts | The text of each skill you picked in Skills (manifest / prompts, none of your data) | While that skill is selected |

**What never goes out**

- **Whole tables or result sets** — only that one sample row. The single exception: when you switch on Autonomous check, the read-only queries it runs return at most 100 rows, truncated to 3200 characters, into the conversation. It cannot "look at your data" for free; this is stated plainly rather than buried.
- **Connection passwords / SSH secrets / API keys** — stored only in your local `~/.dbmind/dbmind.db`; the API returns "saved", never the value.
- **Telemetry** — no usage statistics, no crash reporting, no calls to any DBmind server (the update check reads a version number and has nothing to do with AI).
- **Other connections or databases** — context comes only from the connection and database used for this question.

**If even the sample row is too much, tighten it**

- **Local models only**: once enabled, any endpoint that is not internal/local is refused outright, naming the blocked host. Allowed: `localhost` / loopback, IPv4 private ranges (10 / 172.16–31 / 192.168 / 169.254), IPv6 ULA (fc00::/7), the `.local/.internal/.lan/.corp/.intra` suffixes, and whatever you add to `DBMIND_AI_LOCAL_HOSTS`. Every chat request obeys this — a self-hosted Ollama / vLLM works, a cloud model simply cannot be reached.
- **Narrow the tables**: name tables in the question and only those are included; library-level questions get names + comments with no rows at all.
- **Look before you send**: `POST /api/ai/preview` calls no model and reports the token cost and per-part breakdown — it is what "where did this request go" in the UI uses.
- **Not configured, not used**: no memories means no memory block, and no Autonomous check means no query is ever executed.

**A real request, redacted**

```
【目标数据库】类型 MYSQL ｜ 版本 5.7.42 ｜ 标识符引用风格 反引号 ｜ 分页写法 `limit {offset}, {limit}`
【表清单】共 42 张表，仅展开用到的那几张（需要其它表的字段请先说明表名）
【表 orders】
  id BIGINT not null 主键
  status VARCHAR(16) not null default 'NEW'
  amount BIGINT not null default 0
  created_at DATETIME not null
  样例：id=10231, status=PAID, amount=19900, created_at=2026-10-30 12:00:00
```

That sample row is **real data**, truncated to 24 characters: it is how the model knows the date format and that `status` holds `PAID` rather than `1`. If the first 20 columns include phone numbers or ID numbers, they go with it.

**Rather not send the sample at all?** Settings → Field masking: rules match on table + column (wildcards like `*_phone` work, and "Add common sensitive columns" seeds phone / ID card / email / password / token / bank card in one click). Matched columns leave as an MD5 / SHA-256 digest (`f3a9c2…`) or an AES-256 ciphertext — the model still writes correct SQL, it just never sees the plaintext (pick AES when you want to be able to decrypt it back with the key kept on this machine). One rule set, four switches decide where it applies: what reaches the model (context sample rows **and** the agent's read-only results), what the MCP server returns to external clients, how the result grid renders (display only), and exported files (CSV / Excel / JSON / SQL carry the masked values). Masking only one exit would be pointless, since the agent could simply `select` the value itself. Five limits, stated plainly:

- table names, column names and table comments are **not** masked — without them the model cannot tell which table to query
- literals you type in SQL (`where phone = '138…'`) are **not** masked, they are your own text
- rules match on table + column, so renaming a table or moving databases means maintaining them; an empty table means any table, which is what covers the agent's results
- the grid switch changes **display only**: in-cell editing and copy still carry the original values — it guards against onlookers; turn on **Data export** when the files themselves must be masked
- with **Data export** on, UPDATE / DELETE scripts keep **primary-key columns in plaintext**: those values are the `where` conditions, and a digest would never match a real row (INSERT / CSV / Excel mask every row)

If even a masked sample is too much, keep the endpoint inside your network ([Local models only](#what-the-ai-actually-sends)) and nothing leaves at all.

## Keyboard shortcuts

Every command is rebindable under Settings → Shortcuts (stored locally, not in a config file).

| Action | Default |
|---|---|
| Run statement / Run all | `Ctrl+Enter` / `Ctrl+Shift+Enter` |
| Stop execution | `Ctrl+F2` |
| Format | `Shift+Alt+F` |
| Comment / uncomment | `Ctrl+/` |
| Save / New script | `Ctrl+S` / `Ctrl+N` |
| Upper / lower case | `Ctrl+Shift+U` / `Ctrl+Shift+L` |
| Collapse to one line | `Ctrl+Shift+M` |
| Copy as `IN` list | `Ctrl+Shift+X` |
| Copy current line / select statement | `Alt+Shift+L` / `Ctrl+Shift+Y` |
| Grid: refresh / add row / delete row | `F5` / `Alt+Insert` / `Ctrl+Delete` |
| Grid: fill down / clear cell / autofit | `Ctrl+D` / `Delete` / `Alt+Shift+A` |
| Grid: copy as `IN (...)` (right-click → Copy as) | no shortcut — select a column, then right-click |

## Architecture

```
┌──────────────┐  ┌──────────────┐  ┌──────────┐  ┌──────────┐
│  Desktop     │  │  Web         │  │ CLI      │  │ MCP      │
│ dbmind-      │  │ dbmind-web   │  │ dbmind   │  │ dbmind-  │
│ desktop.exe  │  │ .exe + browser│  │          │  │ mcp      │
│ (Tauri shell)│  │ (axum static) │  │          │  │ (stdio)  │
└──────┬───────┘  └──────┬───────┘  └────┬─────┘  └────┬─────┘
       └────────────┬────┴───────────────┴─────────────┘
                    ▼
        ┌───────────────────────────┐
        │   dbmind-core (Rust)      │   pools / lane sessions / safety /
        │   SQL split · metadata     │   audit · counts · export
        └──────┬─────────────┬──────┘
               ▼             ▼
     ┌──────────────┐  ┌──────────────────────┐
     │ Native driver │  │ agent hosts (Java 17+)│
     │ SQLite        │  │ JDBC → MySQL/PG/      │
     │ (rusqlite)    │  │ Oracle/MSSQL/CH/Doris │
     │               │  │ Redis/Mongo/ES clients│
     └──────────────┘  └──────────────────────┘
```

- **Core** (`crates/dbmind-core`): every shell shares one kernel — connection pools with lane sessions, safety policy, dialect-aware SQL splitting, metadata cache, meta storage.
- **Agent hosts** (`agents/`): four protocol bridges (JDBC / MongoDB / Redis / Elasticsearch). The kernel spawns them on demand over a stdin/stdout JSON protocol; driver jars auto-download from Maven.
- **Frontend** (`frontend/`): Vue 3 + Monaco + Element Plus SPA, served by the web shell.

## Directory layout

```
├── crates/
│   ├── dbmind-core      core kernel
│   ├── dbmind-web       web shell (axum API + static hosting, port 20361)
│   ├── dbmind-desktop   desktop shell (Tauri, embeds the kernel)
│   ├── dbmind-cli       command line (conn / driver / setting)
│   └── dbmind-mcp       MCP server (stdio)
├── agents/              Java hosts (jdbc / mongodb / redis / elasticsearch)
├── frontend/            Vue 3 frontend
├── plugins/             declarative plugins: connection-types (JDBC URL templates + driver manifest) and skills (manifest + prompts)
├── resources/           native deps (SQL Server auth dll)
├── scripts/             dev entries (start/stop) + build/ release/ test/ tools/
├── deploy/              real servers for integration tests (redis / es / mongo)
└── website/             product website (single-file static page)
```

## Requirements

| Tool | Version | For |
|---|---|---|
| Rust (rustup) | stable | kernel & shells |
| Node.js + npm | 18+ | frontend build |
| JDK + Maven | 17+ / 3.6.3+ | building Java hosts (needed for all datasources except SQLite) |

> Database driver jars auto-download from Maven into `~/.dbmind/` on demand.

## Quick start (development)

```powershell
# One shot: builds if needed → starts the server → opens the browser
powershell -ExecutionPolicy Bypass -File scripts\start.ps1

# Or step by step:
cargo build -p dbmind-web
cd frontend; npm install; npm run build
cargo run -p dbmind-web -- --port 20361 --dist frontend\dist
```

- Web UI: `http://127.0.0.1:20361`
- Hot-reload dev: `cd frontend; npm run dev` (vite proxies to 20361)

## Building each shell

```powershell
cargo build --release -p dbmind-desktop   # desktop
cargo build --release -p dbmind-web       # web shell
cargo build --release -p dbmind-cli       # CLI
cargo build --release -p dbmind-mcp       # MCP
mvn -B -q -DskipTests package -f agents\dbmind-agent-jdbc\pom.xml  # Java hosts (4 modules)
```

## Packaging & release

**Release artifacts are built by CI.** Pushing a `v*` tag runs `.github/workflows/release.yml`, which produces every platform's packages (portable zip, MSI, NSIS, dmg, deb, AppImage) and attaches them to one Release.

The local one-shot scripts (`release.ps1` / `release.bat`) have been removed. To assemble a bundle on your own machine, run the same steps CI runs:

```powershell
cargo build --release
cd frontend; npm install; npm run build; cd ..
foreach ($m in 'jdbc','mongodb','redis','elasticsearch') { mvn -B -q -DskipTests package -f "agents\dbmind-agent-$m\pom.xml" }
powershell -File scripts\build\package.ps1 -SkipCargo -SkipAgents -SkipFrontend
```

`scripts\build\package.ps1` assembles the distribution directory (CI uses the same script); `scripts\build\dmg-settings.py` is the macOS DMG appearance config.

> The complete release checklist — version level, what `release.mjs` rewrites, why highlights must be committed *before* tagging, backfilling the Release body and website after CI, syncing the Homebrew cask, and what to verify — lives in [`docs/build.md`](docs/build.md) (Chinese).

### CI: all platforms, every variant

`.github/workflows/release.yml` runs on a `v*` tag push (or manually with a `tag` input) and attaches every platform's packages to the same Release:

| Runner | Packages |
|---|---|
| `windows-latest` | `DBmind_<version>_x64_en-US.msi`, `DBmind_<version>_x64-setup.exe` (NSIS wizard), **`dbmind-<version>-portable.zip`** (no-install: unzip and run — ships `agents/` + `jre/`, so no Java needed on the target machine) |
| `macos-latest` | `DBmind_<version>_aarch64.dmg` (+ the `.app`, which is itself install-free: drag to Applications) |
| `macos-15-intel` | `DBmind_<version>_x64.dmg` (+ `.app`) — `macos-13` is retired; Intel now needs the `-intel` label |
| `ubuntu-22.04` | `dbmind_<version>_amd64.deb` (apt) and `*.AppImage` (**no-install**: `chmod +x` and run) |

### macOS: the first launch is blocked once (expected — the build is fine)

macOS always blocks an app that was *downloaded from the internet* and is **not notarised by Apple** —
that is a macOS rule, not something the app can bypass. To open it: click OK, then go to
**System Settings → Privacy & Security**, scroll to *Security*, click **Open Anyway**, confirm once.
After that, double-clicking works normally. **No sudo, no terminal commands needed**
(the DMG ships this note as `首次打开请看这里.txt` too).

To never see that dialog at all: the switch is the *downloaded from the internet* flag
(`com.apple.quarantine`), and it is set **by whatever program downloaded the file** — fetch it another way
and Gatekeeper has nothing to check:

```bash
# (1) curl never sets that flag. Replace <version> with the latest from the releases page, e.g. 2.3.3
#     Gitee is faster in China; it caps attachments at 100 MB — if a file is missing there,
#     swap the host back to github.com
curl -LO https://gitee.com/rick-works/dbmind/releases/download/v<version>/DBmind_<version>_aarch64.dmg
open DBmind_<version>_aarch64.dmg     # mount, drag to Applications, double-click — no prompt
#     (on Intel, swap aarch64 for x64)

# (2) Homebrew cask: --no-quarantine strips that flag for you
brew install --cask --no-quarantine rick-works/tap/dbmind
```

Two things worth knowing so you do not chase them twice: the **signature cannot be dropped** —
on Apple silicon code needs at least an ad-hoc signature, and removing it does not remove a dialog,
it makes the app refuse to launch (macOS then says it *is damaged*); and **even with signing plus
notarisation the first launch still shows one dialog**, just the friendlier one with an **Open** button.
Notarisation needs a paid Apple Developer account ($99/year — see the table below).

Code signing is opt-in via repository secrets; the workflow detects them and signs only when present, so unsigned builds keep working:

| Secret | Platform | Purpose |
|---|---|---|
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD` | macOS | sign with a **Developer ID Application** certificate (base64 `.p12`) |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | macOS | notarization (requires a paid Apple Developer account; app-specific password) |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Windows | sign exe / msi / NSIS with a certificate in the local store (`signtool`, base64 `.pfx`) |
| `AZURE_SIGN_ENDPOINT`, `AZURE_SIGN_ACCOUNT`, `AZURE_SIGN_PROFILE`, `AZURE_SIGN_DESCRIPTION` + `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_CLIENT_SECRET` | Windows | cloud signing via **Azure Artifact Signing** (formerly Trusted Signing) — for certificates whose private key lives in a hardware module, i.e. no `.pfx` to export |

Certificate lifetimes are set by policy, not by accident — plan for rotation:

- **Windows code signing: max 460 days** (CA/B Forum CSC-31, mandatory for certificates issued from 2026-03-01; it used to be 39 months). Since 2023-06-01 the private key must sit in a hardware crypto module, which is exactly why new certificates usually come without a `.pfx` and why the Azure cloud-signing path exists.
- **Apple**: the **$99/year membership must stay active** to sign new builds (Developer ID certificates themselves last 5 years, provisioning profiles 18 years, max 5 certificates per type).
- **Nothing to "permanently enable":** a certificate that leaks cannot be un-leaked, so expiry is the backstop. Artifacts signed *before* expiry keep working forever — signatures carry a timestamp, so verification checks that the certificate was valid at signing time, not now. Renewal = drop the new certificate into the secret and re-run.

<details>
<summary><b>How to produce each secret</b></summary>

**macOS** — you do *not* need a Mac; OpenSSL on Windows is enough.

1. Join the Apple Developer Program ($99/year), then *Certificates, Identifiers & Profiles → Certificates → + → **Developer ID Application*** and upload a CSR:
   ```bash
   openssl req -new -newkey rsa:2048 -nodes -keyout apple.key -out apple.csr \
     -subj "/CN=Your Name/emailAddress=your@apple.id"
   ```
2. Download `developerid_application.cer` and build a `.p12` (chaining Apple's intermediate CA):
   ```bash
   curl -O https://www.apple.com/certificateauthority/DeveloperIDG2CA.cer
   openssl x509 -inform DER -in DeveloperIDG2CA.cer -out ca.pem
   openssl x509 -inform DER -in developerid_application.cer -out cert.pem
   openssl pkcs12 -export -inkey apple.key -in cert.pem -certfile ca.pem -out apple.p12
   ```
   (On a Mac instead: double-click the `.cer`, then export the entry from *My Certificates* as `.p12`.)
3. Base64 it: macOS `openssl base64 -A -in apple.p12 -out apple.b64`; Windows `certutil -encode apple.p12 apple.b64`. Paste the **whole file** into `APPLE_CERTIFICATE` — boundary lines are fine, the workflow strips them.
4. `KEYCHAIN_PASSWORD` is just a throwaway password for the temporary keychain CI creates.
5. Notarization: `APPLE_PASSWORD` is an **app-specific password** (appleid.apple.com → Sign-In and Security), `APPLE_TEAM_ID` is on the Membership page.

**Windows, local certificate** — `certutil -encode code.pfx code.b64` → `WINDOWS_CERTIFICATE` (whole file), password → `WINDOWS_CERTIFICATE_PASSWORD`.

**Windows, cloud signing** — register Azure Artifact Signing (~$9.99/month), note the endpoint / account / certificate-profile names, and create an Entra ID app registration holding the *Artifact Signing Certificate Profile Signer* role; feed its client id / tenant id / client secret into the `AZURE_*` secrets. The workflow installs `artifact-signing-cli` and wires it into Tauri's `signCommand` on its own.

```powershell
$repo = 'rick-works/dbmind'
gh secret set APPLE_CERTIFICATE           --repo $repo --body (Get-Content apple.b64 -Raw -Encoding ASCII)
gh secret set APPLE_CERTIFICATE_PASSWORD  --repo $repo   # prompts for the value
gh secret set KEYCHAIN_PASSWORD           --repo $repo
gh secret set APPLE_ID                    --repo $repo
gh secret set APPLE_PASSWORD              --repo $repo
gh secret set APPLE_TEAM_ID               --repo $repo
gh secret set WINDOWS_CERTIFICATE           --repo $repo --body (Get-Content code.b64 -Raw -Encoding ASCII)
gh secret set WINDOWS_CERTIFICATE_PASSWORD  --repo $repo
gh secret list --repo $repo
```

Then re-run the workflow — a manual dispatch with an empty `tag` keeps the signed packages in Actions artifacts and leaves the published Release untouched.

</details>

Each signed platform runs an explicit verification step (`codesign --verify` + `stapler validate`; `Get-AuthenticodeSignature`), so an unsigned package can never ship silently. `*.p12 / *.pfx / *.csr / *.cer / *.key / *.b64` are gitignored: private keys live in secrets only.

**Without certificates, macOS builds still get an ad-hoc signature** (`signingIdentity: "-"`, injected only when no real identity is present). On Apple Silicon every piece of executable code must carry at least an ad-hoc signature or the app cannot launch at all, so this turns "the app is damaged and won't open" into "right-click → Open once". Windows builds then simply ship unsigned and SmartScreen asks for confirmation. Any user-facing wording for that is in the release notes ("First install and launch").

## Using it

The four shells are **four entry points to one kernel**: they read and write the same local state (`~/.dbmind` by default), so a connection or setting changed in one shows up in all of them, and they can run side by side. The Windows installers (msi / nsis) and the portable zip put all four in one folder, sharing a single `jre/` and `agents/`:

```
dbmind-desktop.exe   desktop app
dbmind-web.exe       browser version
dbmind.exe           command line (CLI)
dbmind-mcp.exe       MCP server for AI clients
jre/  agents/  web/  shared by all four
```

### Desktop

Double-click `dbmind-desktop.exe` (there is also a Start-menu entry). It starts its own kernel on an automatically chosen free port around 20361 — no arguments needed.

### Web

```powershell
cd D:\app\DBmind                      # run from the install folder: --dist is relative
.\dbmind-web.exe --port 8787 --dist web
```

Then open `http://127.0.0.1:8787`.

- `--port` defaults to 20361 — **don't use it**, that's where the desktop app lives; two processes fighting for one port only gets in the way
- `--dist web` is required: the default is `./frontend/dist` (the repo layout used in development), which doesn't exist in an installed build — without it every asset 404s
- Add `--host 0.0.0.0` to expose it on the LAN (it only listens on `127.0.0.1` by default)

### CLI

Put the install folder on PATH, then run it from anywhere:

```powershell
setx PATH "$env:PATH;D:\app\DBmind"
```

```powershell
dbmind status                                    # store location, connections, drivers, safety switches
dbmind types                                     # supported types (the --kind values)
dbmind conn list                                 # connection list
dbmind conn add --name demo --kind MYSQL --host 127.0.0.1 --port 3306 --database app --user root --password **
dbmind test --conn demo                          # self-check with latency and server version
dbmind tables --conn demo                        # tables / views (--refresh bypasses the structure cache)
dbmind columns --conn demo --table orders        # columns
dbmind query --conn demo --sql "select 1"        # run SQL (--max-rows 2000, --timeout-ms 30000)
dbmind query --conn demo --file q.sql --json     # SQL from a file, JSON for scripts
dbmind history --limit 20                        # query history
dbmind setting list                              # read/write settings (safety switches live here)
```

Exit codes are fixed: `0` success, `2` no such connection, `3` bad arguments / SQL, `4` blocked by a safety rule, `5` timeout, `130` cancelled. `--password` stays in your shell history — for day-to-day work use the saved connection name instead.

### MCP

`dbmind-mcp.exe` speaks stdio, so you don't start it yourself — hand it to an MCP-capable AI client. Codex (`~/.codex/config.toml`):

```toml
[mcp_servers.dbmind]
command = 'D:\app\DBmind\dbmind-mcp.exe'
```

JSON flavour (Claude Desktop / Cursor and friends):

```json
{ "mcpServers": { "dbmind": { "command": "D:\\app\\DBmind\\dbmind-mcp.exe" } } }
```

Read-only by default; add `--allow-write` to let it modify data (read-only connections, production protection and dangerous-statement blocking still apply). Tools: list connections, list types, list tables/views, search tables, describe a table, execute a query, cancel a query, query history, server info.

- **Data directory**: `~/.dbmind` by default — meta database, driver cache, logs, task snapshots, export scratch. Override with `DBMIND_HOME` or migrate in Settings; copying this one folder is a full migration.
- **Self-maintenance**: a background pass at startup reclaims meta-database holes (only when ≥8 MB and >20% of pages are free), deletes load temp files older than 24 h and keeps the newest 500 task snapshots — 805 MB → 54 MB measured, the whole folder 1.5 GB → 223 MB. It never deletes query history or audit rows: only the "clear logs" button and the retention settings (`history.maxEntries` / `history.retentionDays`, both `0` = keep) do.
- **Common env vars**: `DBMIND_HOME`, `DBMIND_AGENT_JAR`, `DBMIND_JAVA`, `DBMIND_TOOL_DIR`. The `jre/` bundled next to the executable is picked up automatically — desktop, web, CLI and MCP alike — so no separate JDK is required; set `DBMIND_JAVA` only to override it or when you move the binary out of the install folder.

## Testing

```powershell
cargo test --workspace                      # unit tests (no external deps)
powershell -File scripts\test\smoke-api.ps1   # end-to-end smoke (68 checks)
powershell -File scripts\test\host-tests.ps1     # real-JVM agent regression
```

> In-depth docs (architecture / storage / build / troubleshooting / db-lab) are in [docs/](docs/) — written in Chinese.

## Tech stack

Rust (axum / rusqlite / serde / tracing) · Vue 3 + Monaco + Element Plus (rolldown-vite) · Java 17 (plain stdin/stdout JSON protocol) · Tauri 2

## Sponsor

If DBmind saves you time, buying the author a coffee is always appreciated ☕ (WeChat / Alipay):

| WeChat Pay | Alipay |
|:---:|:---:|
| <img src="docs/assets/sponsor-wechat.jpg" width="240" /> | <img src="docs/assets/sponsor-alipay.jpg" width="240" /> |

> Sponsoring is purely voluntary — the software itself is and stays free.

## License

Released under the **Apache License 2.0** ([LICENSE](LICENSE)). You are free to use, modify and redistribute DBMind — including in commercial and closed-source products — provided you keep the copyright and license notices ([NOTICE](NOTICE)); the license also grants an express patent license.

**Trademark notice:** the name "DBMind" and its branding remain the property of the author. Forks and derivatives are welcome, but they must not be published under the DBMind name or icon.
