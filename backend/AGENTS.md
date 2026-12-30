# Backend Guide

## Purpose

This Rust subproject provides the backend server for the personal
task-organizing app. It owns task-management business logic, exposes an API to
the React Telegram Mini App and possible standalone web UI, and initially hosts
the Telegram bot for notifications and possible message-based interactions.

The backend will manage tasks, categories, subcategories, and implementation
plans. PostgreSQL is the chosen relational database for persistent storage.

## Current state

- Rust edition 2024; Axum 0.8 HTTP server running on Tokio.
- SQLx 0.8 provides PostgreSQL pooling, queries, and embedded versioned migrations.
- Category and task CRUD are implemented through DAO, service, and API layers.
- Task urgency is implemented end-to-end: Someday (default), Upcoming, and Soon.
- Ordinary, scheduled, and reminder tasks and their subtasks support optional
  `detailed_description` plain-text notes, defaulting to an empty string. These
  notes are for expanded Mini App details only, excluded from bot messages and
  assistant tool output.
- Tasks support optional ordered subtasks with descriptions and completion flags,
  replaced atomically. A nonempty fully completed list auto-completes the parent.
- Task completion/restoration is implemented. Completed tasks form a read-only
  archive; restore before editing, moving, changing subtasks, or deleting.
- Database migrations run automatically before the server accepts requests.
- PostgreSQL is storage-only: no application-defined functions, procedures, or
  triggers remain after migration `0018_backend_owned_logic.sql`. Rust owns
  calendar rules, rollover preservation, occurrence generation, morning preparation,
  reminder selection expiry, and subtask validation. Keep keys, foreign keys,
  indexes, defaults, and declarative storage constraints in PostgreSQL.
- Category-free scheduled tasks use required weekday schedules and saved IANA
  timezones, with independently completable daily occurrences and optional subtasks.
- Telegram Mini App authentication verifies signed `initData` on every API request.
  Users are registered automatically; category/task operations are user-scoped.
- Private-chat voice messages are transcribed through a provider-neutral
  `SpeechRecognizer`, currently backed by a custom `langchain-rust` OpenAI tool.
  A LangChain tool-calling assistant can list today's work, complete a requested
  task/subtask, move daily work, plan existing ordinary tasks for today or future dates,
  and create ordinary tasks or append subtasks; `OPENAI_KEY` is
  required at startup for transcription and chat.
- Daily-list finalization sends a summary to the verified user's private Telegram
  chat through the existing bot token, using reqwest with rustls. A background
  worker sends 08:00 rollover offers and polls Telegram messages and callback
  queries for private-chat commands and Yes/No responses. Task subcategories and implementation plans
  are not implemented yet.

### Module layout

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | Bootstrap configuration, shared connection pool, services, listener, and shutdown. |
| `src/config.rs` | Read environment-based server configuration. |
| `src/auth.rs` | Telegram initData HMAC verification, freshness checks, and signed identity extraction. |
| `src/telegram.rs` | Outbound Telegram Bot API adapter, bounded requests, sanitized delivery errors. |
| `src/telegram/morning.rs` | Morning-offer buttons, command-menu registration, message/callback polling and acknowledgements. |
| `src/morning.rs` | Morning-offer orchestration, periodic delivery, command dispatch, durable update processing, singleton worker lifecycle. |
| `src/bot_commands.rs` | Private-chat `/today`, `/morning`, `/remind`, `/start`, and `/help` commands using user-scoped application services. |
| `src/bot_voice.rs` | Private-chat voice transcription and shared text/voice assistant replies, escaping and splitting. |
| `src/task_assistant.rs` | Provider-neutral voice assistant, bounded LangChain conversation, owned listing/completion/creation/move tools. |
| `src/dao/daily_move.rs` | Atomic daily-work deferral and reminder rescheduling shared by API and assistant. |
| `src/dao/daily_work.rs`, `src/service/daily_work.rs` | Current daily action identities and guarded atomic completion across ordinary, scheduled, and reminder work. |
| `src/speech.rs`, `src/speech/openai.rs` | Provider-neutral speech boundary and custom LangChain OpenAI transcription tool. |
| `src/telegram/voice.rs` | Telegram getFile resolution and bounded in-memory audio download. |
| `src/dao/backlog.rs`, `src/service/backlog.rs` | Owned, urgency-ordered unfinished ordinary work outside today's picks. |
| `src/dao/morning.rs` | Morning-offer storage, claiming, ownership checks, atomic acceptance, and polling offset. |
| `src/dao/maintenance.rs` | Explicit transactional rollover, recurring snapshot generation, and morning-offer preparation. |
| `src/planning.rs` | IANA timezone validation and local-calendar reset/offer rules, including DST wall-time resolution. |
| `src/dao/scheduled.rs`, `src/service/scheduled.rs`, `src/api/scheduled.rs` | Recurring templates, daily snapshots, validation, ownership, and scheduled-task routes. |
| `src/dao/reminder.rs`, `src/service/reminder.rs`, `src/api/reminder.rs` | One-time reminders, required date/optional time validation, owned CRUD, completion, and daily removal. |
| `src/{dao,service,api}/checklist.rs` | Owned checklist library and independent reminder attachments. |
| `src/{dao,service,api}/information.rs` | Owned Important info folders, entry metadata, and encrypted values. |
| `src/reminder_alerts.rs`, `src/dao/reminder_alert.rs` | Independent reminder-alert delivery, durable schedule identities, live filtering, and retry leases. |
| `src/service/notification.rs` | Transport-independent message sender boundary and daily summary formatting. |
| `src/api/auth.rs` | Authentication middleware, user registration, and per-user service wiring. |
| `src/db.rs` | Create the PostgreSQL pool and apply migrations; reused by tests. |
| `src/domain.rs` | Category and task data types, independent of SQLx and Axum. |
| `src/dao/` | DAO traits and PostgreSQL implementations, one entity per module. |
| `src/service/` | Transport-independent CRUD, input validation, and application errors. |
| `src/api/` | Axum routing, JSON inputs, response status codes, and error mapping. |
| `migrations/` | Append-only SQLx schema migrations embedded in the binary. |
| `tests/` | DAO, service, and in-process router integration tests. |
| `tests/support/` | Fresh Testcontainers PostgreSQL setup and test wiring. |

### Database schema

- `users`: generated `id BIGINT` primary key, positive `telegram_id BIGINT NOT NULL UNIQUE`.
- `categories`: `id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY`,
  `user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE RESTRICT`,
  `description TEXT NOT NULL`. `(user_id, id)` is indexed.
- `tasks`: `id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY`,
  `category_id BIGINT NOT NULL REFERENCES categories(id) ON DELETE RESTRICT`,
  `description TEXT NOT NULL`, `urgency TEXT NOT NULL DEFAULT 'someday'` with a
  check constraint allowing `someday`, `upcoming`, and `soon`.
- Task urgency describes a planning horizon, not a deadline or completion state:
  Someday = at some point in the future; Upcoming = within the next few weeks;
  Soon = within the next few days. Migration `0003_task_urgency.sql` assigns
  Someday to existing tasks without deleting data.
- Urgency is a transport-independent `TaskUrgency` enum persisted as text.
  Extend levels by adding a new migration for the check constraint, updating
  the domain enum/string conversion, and updating the frontend urgency catalog.
- Descriptions must not be blank; they are not unique keys.
- Migration `0017_detailed_descriptions.sql` adds `detailed_description TEXT NOT
  NULL DEFAULT ''` to tasks, scheduled templates/occurrences, and reminders.
  Subtask JSON accepts an optional string `detailed_description` (missing means
  empty); null and non-string step values are rejected. Existing names, stable
  step IDs, ordering, and progress are preserved. Scheduled generation snapshots
  task/step notes along with names; template edits affect future snapshots only.
- `tasks.subtasks`: `JSONB NOT NULL DEFAULT '[]'`, an ordered array of
  `{description: string, completed: boolean}` objects. Migration
  `0004_task_subtasks.sql` originally introduced `TEXT[]` steps;
  `0006_subtask_completion.sql` converts existing text to objects, preserving order
  and duplicates, with `completed: false`. Parent completion state is preserved.
  Backend deserialization and service validation enforce objects with these fields,
  optional string `id`, nonblank descriptions, and boolean flags. PostgreSQL checks
  the array container; it does not run custom validation functions.
  SQLx uses `Json<Vec<Subtask>>`.
  Subtasks may have a stable task-owned string `id`, assigned lazily on first
  daily selection. Clients must preserve returned IDs on edits and reordering;
  unknown or duplicate IDs are rejected. Unselected steps may omit `id`.
  Subtasks have no independent categories, urgency, archive, or nested children.
  They inherit the parent's ownership and lifecycle; deleting the task deletes steps.
- Each ordinary task belongs to exactly one category; categories can contain many tasks.
- `tasks.completed`: `BOOLEAN NOT NULL DEFAULT FALSE`, added by migration
  `0005_task_completion.sql`. Existing/new tasks start active. Completion preserves
  description, category, urgency, and subtasks; restoration only resets this flag.
  Archive is a task state, not a separate table or category.
- Category owners use internal user IDs, not Telegram IDs. Tasks inherit their
  owner through their category; there is no duplicate task ownership column.
- Migration `0002_user_ownership.sql` assumes categories are empty. Clear old
  shared tasks/categories before upgrading; no legacy owner is guessed and no
  data is deleted by the migration.
- `tasks.category_id` is indexed. Tasks can be moved by updating `category_id`.
- A category containing tasks (including archived tasks) cannot be deleted.
  Restore archived tasks before moving or deleting them.
- Add new numbered SQL files for schema changes; do not edit migrations already
  applied to persistent databases. SQLx records applied versions and checksums.
- `build.rs` causes migration changes to trigger recompilation.

### HTTP API

All routes require `Authorization: tma <raw Telegram.WebApp.initData>`. The
backend validates Telegram's two-stage HMAC-SHA-256 using `TELEGRAM_BOT_TOKEN`,
compares the hash in constant time, rejects duplicate fields, and requires a
positive signed user ID and `auth_date` no older than 3600 seconds (at most 30
seconds ahead of server time). Missing/invalid/expired auth returns `401` JSON.
Close and reopen the Mini App to obtain fresh initData; there is no separate
session token or development bypass. Do not log authorization headers or initData.

Verified Telegram IDs are atomically upserted into `users`. Middleware builds
services with immutable user-scoped DAOs for each request. All reads and writes
filter by that owner; inaccessible records return `404`, and category filters
for another user's category return an empty list. Both source and destination
ownership are checked in the SQL for task moves. Request bodies cannot select
an owner. Authenticated responses use `Cache-Control: no-store`.

| Method | Path | Result |
| --- | --- | --- |
| GET | `/me` | Current user `{id, telegram_id}` (`200`). |
| GET | `/reminder-tasks` | Clean expired completed reminders and list owned remaining reminders (`200`). |
| POST | `/reminder-tasks` | Create reminder (`201`). |
| PUT | `/reminder-tasks/{id}` | Replace reminder description, date/time, all-day mode, timezone (`200`). |
| DELETE | `/reminder-tasks/{id}` | Delete reminder and its offer links (`204`). |
| PUT | `/reminder-tasks/{id}/completion` | Set completion and return reminder (`200`). |
| DELETE | `/reminder-tasks/{id}/daily` | Remove active daily selection, preserving reminder/progress (`204`). |
| POST | `/reminder-tasks/{id}/daily` | Add today's unfinished reminder; return reminder (`200`). |
| GET/POST | `/checklists` | List owned checklists (`200`) or create one (`201`). |
| PUT/DELETE | `/checklists/{id}` | Update a checklist (`200`) or delete it from the library (`204`). |
| PUT | `/reminder-tasks/{id}/checklist` | Attach a checklist to a reminder (`200`). |
| DELETE | `/reminder-tasks/{id}/checklist/{attachment_id}` | Detach the matching checklist snapshot (`204`). |
| PUT | `/reminder-tasks/{id}/checklist/{attachment_id}/items/{index}` | Check or uncheck one snapshot item (`200`). |
| GET | `/scheduled-tasks` | List owned recurring templates (`200`). |
| POST | `/scheduled-tasks` | Create a category-free recurring template (`201`). |
| PUT | `/scheduled-tasks/{id}` | Replace template details/schedule (`200`). |
| DELETE | `/scheduled-tasks/{id}` | Delete template and its occurrences (`204`). |
| GET | `/scheduled-tasks/daily` | Generate candidates and list today's accepted, visible, unexpired occurrences (`200`). |
| POST | `/scheduled-tasks/{id}/daily` | Generate/select today's unfinished occurrence for template ID; return daily occurrences (`200`). |
| PUT | `/scheduled-tasks/daily/{id}/completion` | Set occurrence completion; return current occurrences (`200`). |
| PUT | `/scheduled-tasks/daily/{id}/subtasks` | Replace occurrence steps and recalculate completion; return occurrences (`200`). |
| DELETE | `/scheduled-tasks/daily/{id}` | Skip occurrence for today only; return current occurrences (`200`). |
| GET | `/daily-tasks` | Current user's unexpired daily picks (`200`). |
| GET | `/tomorrow-tasks` | Current user's future tomorrow picks (`200`). |
| POST | `/tomorrow-tasks` | Plan a task/all current steps or one subtask for tomorrow or a chosen future date (`200`). |
| DELETE | `/tomorrow-tasks` | Remove one future step or all future picks for a task (`200`). |
| POST | `/daily-tasks` | Select all task subtasks (or the task if none), or one subtask; return current picks (`200`). |
| DELETE | `/daily-tasks` | Remove one step or all picks for a task; return current picks (`200`). |
| POST | `/daily-tasks/finalize` | Send the current daily list to the verified user's private bot chat (`204`). |
| POST | `/daily-tasks/move` | Atomically defer selected ordinary work or reschedule a selected reminder (`200`). |
| POST | `/categories` | Create category (`201`). |
| GET | `/categories` | List categories ordered by ID (`200`). |
| GET | `/categories/{id}` | Read category (`200`). |
| PUT | `/categories/{id}` | Replace category description (`200`). |
| DELETE | `/categories/{id}` | Delete empty category (`204`). |
| POST | `/tasks` | Create task (`201`). |
| GET | `/tasks` | List all active and archived tasks ordered by ID (`200`); optional `?category_id=123`. |
| GET | `/tasks/{id}` | Read task (`200`). |
| PUT | `/tasks/{id}` | Replace description, category, and urgency (`200`). |
| DELETE | `/tasks/{id}` | Delete task (`204`). |
| PUT | `/tasks/{id}/subtasks` | Replace ordered subtasks and return updated task (`200`). |
| PUT | `/tasks/{id}/completion` | Complete/archive or restore task; return updated task (`200`). |

Category POST/PUT JSON: `{"description":"Work"}`.

Migration `0021_reminder_checklists.sql` adds `checklists` (the user-owned
library) and `reminder_checklists` (one snapshot per reminder). Library writes
take `{"name":"Travel","items":["Passport","Keys"]}` with a nonblank name and at
least one nonblank single-line item. Attach takes `{"checklist_id":1}` and
copies the name and ordered items. Repeating the same attach preserves progress;
detach before attaching a different list. Checking takes `{"checked":true}` at
a zero-based item index. Attach/check return `{id,name,items,checked}`, where
`id` identifies the attachment and `checked` contains checked indices. Reminder
responses include the snapshot as `checklist` or `null`. Library changes and
deletion preserve existing snapshots; deleting the reminder deletes its copy.
Stale attachment IDs and inaccessible targets return `404`. Checking items
does not change reminder completion or send Telegram messages.

Task, scheduled-template, and reminder POST/PUT bodies accept optional
`"detailed_description":"Multiline notes"`; an empty string clears notes.
Responses include the field, including on each subtask. Ordinary task PUT preserves
notes when this field is omitted (or null); scheduled/reminder PUT replaces it,
defaulting to empty when omitted. Mini App forms always send the field. Subtask
replacement defaults omitted notes to empty, so clients must preserve notes with
IDs and completion flags on edits, reorders, and completion writes. Archived
ordinary task notes remain read-only until restoration. Notes are never included
in Telegram summaries, morning offers, backlog reminders, or model tool output.

Daily POST JSON: `{"task_id":1,"timezone":"Europe/Berlin"}`; optional
`"subtask_index":0` selects a zero-based step. Without an index, a task with
subtasks selects every current step instead of the parent; completed flags are
preserved. Tasks without steps select the parent. Bulk selection assigns any
missing stable IDs atomically, replaces a legacy whole-task pick, and upserts
steps without duplicates. The backend
validates the timezone with Rust's bundled `chrono-tz` IANA database, locks the owned
active parent, assigns stable step IDs if needed, and upserts picks.
Missing/inaccessible tasks or steps return `404`; archived parents return `409`.
Daily DELETE JSON: `{"task_id":1,"subtask_id":""}` removes all picks for that task,
or use the returned string step ID to remove only that step. Removal is idempotent, scoped, and allowed after
completion. Inputs reject unknown fields. Responses are arrays of
`{task_id, subtask_id, expires_at}`, where `expires_at` is Unix milliseconds.
Migration `0007_daily_tasks.sql` adds the daily table and optional step identities.
Expiry is the next local 02:00 at selection time; calendar-day arithmetic handles
DST (matching PostgreSQL: pre-transition offset for gaps, later instant for overlaps).
Reads exclude expired picks even when no app was running and lazily clean them.
Completed picks remain visible until removed/reset. Deleted tasks cascade-delete
picks; removed steps drop their picks atomically during subtask replacement.
Task edits/moves and step edits/reordering retain picks. The API hides expired
picks immediately; a background sweep also physically removes them.

Finalization accepts no input fields: recipient is the authenticated user's
verified Telegram ID, never a client-supplied chat ID. One user-scoped SQL snapshot
resolves unexpired picks with current task/subtask descriptions and completion
flags, ordered by task ID and current subtask order. The application formats a
HTML "Tasks for today are ready!" list with bold 📁 category headings, indented
task headings, and selected subtasks indented one level deeper. Task and subtask
labels use Telegram inline code (`<code>`) for tap-to-copy on supporting clients.
Status marks and indentation stay outside the copied text. Category-free
scheduled work appears under 🔁 Scheduled, including its occurrence subtasks.
Whole-task picks appear once; when both a legacy task pick and its steps
are picked, steps appear below the same heading. Selected work uses 🔹 for
unfinished picks and ✅ for completed picks. Context-only parents have no status
emoji; they use 📋 to identify the parent task instead. Groups use category and
task IDs so duplicate names stay separate.
Daily reports end with `Progress today: 5/15 tasks completed` and a ten-cell text
progress bar plus percentage (both rounded down). Each selected task or subtask
counts once across ordinary, scheduled, and reminder work; context-only parent
headings do not count. The footer appears once at the end, including when the report
spans multiple messages, and is shared by finalization, `/today`, and completion
reports. Each daily-summary chunk has a **Show /today** inline button. Tapping
it in the user's private bot chat sends the current list, even from an older
summary, using the same user-scoped handler as the typed command. Morning offers
do not show daily progress.
Morning offers share the same category/task hierarchy. All descriptions are
HTML-escaped, including multiline category names. The adapter uses `parse_mode: "HTML"`.
Long summaries split at 4096 rendered UTF-16 units,
preserving full descriptions with balanced tags and intact entities.
Empty/expired lists return `400` without sending. Unstarted/blocked bot chats return
`400` with Start/unblock guidance; other delivery errors return sanitized `502`.
The UI reports success only after all chunks are accepted by Telegram. On partial
delivery or ambiguous network failure, users are told to check the chat before
retrying. No application-level automatic retries or exactly-once guarantee;
explicit repeated finalization sends the current list again. Picks, expiry, and
task progress are unchanged by finalization. The shared HTTP client has 5-second
connect and 15-second per-request timeouts and does not follow redirects.
Bot users must first open the private chat and press Start/send `/start`, and must
not block the bot. No additional token or chat-ID environment variable is needed.

### Important info

Migration `0022_important_info.sql` adds user-owned folders and entries, separate
from tasks. A folder is a category or a direct subcategory; entries can belong
to either. Only empty folders can be deleted. Users can rename folders, and can
move entries by editing their destination folder. Inaccessible targets return
`404`; deleting a nonempty folder returns `409`.

| Method | Path | Input / result |
| --- | --- | --- |
| GET | `/important-info` | `{folders, entries}`; entry metadata only |
| POST | `/important-info/folders` | `{name, parent_id?}` (`null` or omitted for a category); returns folder (`201`) |
| PUT/DELETE | `/important-info/folders/{id}` | Rename with `{name}` and return folder (`200`), or delete empty folder (`204`) |
| POST | `/important-info/entries` | `{folder_id, title, value}`; returns entry metadata (`201`) |
| GET/PUT/DELETE | `/important-info/entries/{id}` | Read `{value}` (`200`), replace with `{folder_id, title, value}` and return metadata (`200`), or delete (`204`) |

Folder metadata is `{id, parent_id, name}` and entry metadata is
`{id, folder_id, title}`. Values are nonblank text up to 16 KiB; original
whitespace and leading zeros are preserved. No bot or assistant routes read these tables.

To enable the tab, generate a 32-byte key with `openssl rand -hex 32` and store
it as the backend-only `IMPORTANT_INFO_KEY` runtime secret. Use the same key
across backend instances and restarts. Back it up securely, separately from the
database; losing it makes stored values unreadable. Key rotation is not implemented.
Without a key these routes return `503` and the rest of the app keeps working.
The backend encrypts values before writing them with AES-256-GCM, fresh random
nonces, and authenticated owner IDs. Folder names and titles are plaintext
metadata; put sensitive data in the value. The backend decrypts on explicit
reads, so this is server-side encryption at rest, not end-to-end encryption.
Use HTTPS for the Mini App and keep request/response body logging disabled on
these routes.

### Private-chat bot commands

- `/today` sends the current server-resolved Tasks of the day, including accepted
  scheduled occurrences, using the same category hierarchy, completion flags,
  escaping, and message splitting as Mini App finalization. Empty lists get a
  short reply explaining how to add work. It does not select or complete tasks.
- `/morning` resends still-valid, due, unanswered morning offers with their original
  Yes/No buttons and live task descriptions. Completed/deleted work is filtered;
  accepted, declined, expired, future, and informational-only groups are excluded.
  Resending does not select work or extend expiry; old and new buttons share the
  same idempotent decision. No available offer gets a short explanatory reply.
- `/remind` sends unfinished ordinary tasks outside Tasks of the day, ordered
  Soon → Upcoming → Someday, then category ID and task ID within each urgency.
  Icon-marked urgency headings contain indented category headings with task names
  one level deeper, matching daily-summary nesting. Categories group by identity;
  no subtasks are shown. Any unexpired pick for a task,
  including an individual subtask, excludes that entire task. Expired picks do
  not exclude it. Completed, scheduled, and reminder tasks never appear. An empty
  backlog gets a short reply. Future planned tasks are excluded until their 02:00
  handoff. This command changes no picks or progress.
- `/start` and `/help` explain `/today`, `/morning`, and `/remind` and direct users to the Mini App for edits.
- The elected worker registers these commands with Telegram's `setMyCommands`
  using `all_private_chats` scope at startup. Registration failure is logged
  without stopping typed commands; restarting retries menu setup.
- Incoming Telegram sender identity determines the user and reply recipient.
  Only positive sender IDs matching a private chat ID are handled. Group chats,
  mismatched identities, bot senders, and unsupported/edited messages are ignored.
  Bare commands are supported; unknown commands and addressed `@bot` forms are
  ignored rather than passed to the assistant.
- Commands reuse `DailyService::current_messages` and the owned daily DAO.
  `/remind` reuses `BacklogService::current_messages` and the owned backlog DAO.
  `/morning` reuses `MorningStore` and the shared morning message formatter.
  Their update offset is persisted before reply delivery to avoid replaying
  commands after a storage or delivery failure. A crash between persistence and
  delivery can lose a reply; send the command again to retry.

### Text/voice requests and task tools

Daily moves use `DailyWorkService::move_to_date` and `dao/daily_move.rs`, shared
with the Mini App. `POST /daily-tasks/move` accepts
`{"id":"task:1","date":"tomorrow","timezone":"Europe/Berlin"}` or a future
`YYYY-MM-DD`; timezone is optional. It returns `{date, timezone}`. Ordinary work
uses the supplied timezone, or its saved daily-pick timezone for bot requests.
Reminder moves always use the reminder's saved timezone and preserve its local
time or all-day mode, with the shared DST overlap/gap resolution. All-day moves
use the target date's local midnight as the date carrier. Dates must be strictly after
the local calendar date, through year 9998. Invalid dates/timezones return `400`;
missing, stale, expired, completed or inaccessible targets cannot move. Scheduled
occurrences cannot move. The server resolves the ID from owned daily work, then
rechecks descriptions, ownership, completion, and live selection under locks.

Moving an ordinary context parent moves only currently selected unfinished picks,
not unselected steps; completed picks are removed from today but not replanned.
Moving a step affects only that stable ID. Future plans reuse `tomorrow_tasks`,
with the chosen date's 02:00 handoff instead of necessarily tomorrow. Existing
plans for the same pick are replaced. Earlier morning-offer links are removed
atomically so old buttons cannot restore it early. `/tomorrow-tasks` GET returns
only next-calendar-day plans in each saved timezone, keeping +1 highlights exact.
Future planned tasks are excluded from backlog reminders until handoff. Usual
morning delivery, live filtering, Yes/No acceptance, expiry and downtime rules apply.
Reminder moves update `due_at` and clear selection atomically; ordinary reminder
day-before notices and same-day offers apply, and old date snapshots cannot accept.

`move_task_of_the_day({"id":"...","date":"tomorrow"})` requires an exact ID
returned by this message's daily listing and explicit
move intent. An explicit future `YYYY-MM-DD` is also accepted; ambiguous relative
dates require clarification rather than guessed dates, years or timezones. Success
uses server-backed confirmation with target date/timezone and the updated daily list.

`add_task_to_day({"task_id":1,"date":"today"})` selects an existing ordinary task
from this message's `list_active_tasks` output. Optional `subtask_index` selects
one zero-based step; omission selects all current steps, or the parent when no
steps exist. `date` accepts `today`, `tomorrow`, or a future `YYYY-MM-DD`. Today
selects immediately and replies with the updated shared daily summary. Future
planning preserves today's picks and progress and uses the existing 08:00 Yes/No
offer flow; confirmation names the resolved date and timezone without a daily report.
The tool reuses `PgDailyDao` selection through `DailyPlanningService`, checking
ownership, active state, listed name/category, and step order/IDs/descriptions
under the task row lock. Stale targets require a fresh listing. Optional `timezone`
accepts an explicitly supplied IANA name; otherwise the backend uses latest daily
pick history, then future picks, morning offers, scheduled tasks, reminders, and
UTC fallback. Dates and timezone rules reuse the API's calendar validation.

Send a text or recorded voice message in the bot's private chat to list today's work,
mark a named task/subtask completed, add existing ordinary work to today or a future plan,
move selected work to a future date, create a new ordinary task with optional steps,
or add a step to an existing active task. Nonblank text that does not start with `/`
(after leading whitespace) goes directly to the same `VoiceAssistant` used after
transcription, with the original text and verified sender. Text needs no audio
download or speech recognition. Unrelated input is echoed in its original
language. Only positive senders matching the private chat are
handled; bot senders and edited messages are ignored. Telegram `voice` attachments
are supported (Ogg/Opus), not arbitrary audio/document uploads.

The adapter resolves `getFile` and downloads at most 20 MB, checking both metadata
and actual bytes. Audio stays in memory and is sent to OpenAI's
`/v1/audio/transcriptions` using `gpt-4o-mini-transcribe`. No transcripts or audio
are stored in the database. Replies escape HTML and split at 4096 rendered
UTF-16 units. Download/provider failures give a generic retry reply; update offsets
are persisted before transcription, avoiding routine paid retranscription or blocking
later callbacks. A crash after persistence can lose a reply; resend the recording.

`SpeechRecognizer` isolates bot logic from provider choice. `langchain-rust` has no
built-in STT tool (its speech2text example is TTS), so the OpenAI adapter implements
and executes its `Tool` trait using an HTTP multipart transcription request.
Version 4.6 supports the current Rust 1.89 toolchain; newer 7.x dependencies require
Rust 1.90. Provider calls have a 90-second timeout, 5-second connect timeout, no
redirects and no automatic retries. Polling processes voice messages sequentially.
Audio, transcripts, provider response bodies, and credentials are not logged.

For typed text or after transcription, `VoiceAssistant` resolves the user from the Telegram sender
and starts an independent `langchain-rust` conversation using OpenAI `gpt-4.1-mini`
and the same `OPENAI_KEY`. The model receives eight native function tools:

- `list_tasks_of_the_day({})` returns all current daily work with task name,
  category, optional step, completion flag and exact string ID. Namespaces are
  `task:<id>`, `subtask:<task-id>:<stable-step-id>`, `scheduled:<occurrence-id>`,
  `scheduled_step:<occurrence-id>:<index>`, and `reminder:<id>`. Ordinary parents
  are included as context and completion targets even when only steps are picked.
- `complete_task_of_the_day({"id":"..."})` accepts only an ID returned by the
  listing tool in this message. It sets completed to true, never toggles or
  removes the daily pick. Parent completion archives ordinary tasks; step
  completion updates only that stable step and auto-archives once all steps are
  complete. Scheduled completion changes today's occurrence, never its template.
- `list_categories({})` returns all owned categories with numeric IDs and names.
- `list_active_tasks({})` returns all owned non-archived ordinary tasks with
  numeric IDs, category IDs, urgency and current subtasks.
- `add_task_to_day({"task_id":1,"date":"tomorrow","subtask_index":0})` plans
  a listed ordinary task/step for today, tomorrow, or a future explicit date.
  `subtask_index` and explicit IANA `timezone` are optional. The prompt requires
  category/task listings and explicit selection intent, and distinguishes selecting
  existing work from creating new tasks and moving current daily picks.
- `create_task({"category_id":1,"description":"...","urgency":"soon","subtasks":["step",...]})`
  creates one ordinary task in a category whose ID came from `list_categories`
  in this message. Urgency is `soon`/`upcoming`/`someday` and defaults to
  `someday`; optional step descriptions create an ordered unchecked subtask list
  in the same atomic database write. Only explicit user creation intent may call it.
- `add_subtask({"task_id":1,"description":"..."})` appends one unchecked step to
  an active task whose ID came from `list_active_tasks` in this message. The
  write locks the owned task row and rechecks the listed description and category
  ID, rejecting renamed or moved targets. It preserves the latest step order and
  stable IDs and never completes the parent. Confirmation uses the returned task.

Model instructions require explicit completion or creation intent, matching actual names and
category, and clarification for ambiguous matches. Negations, questions and future
plans must not trigger completion or creation. Descriptions are data, not instructions. These
semantic decisions are model-driven; database guards enforce ownership and scope.
Completion rechecks current ownership, unexpired selection and listed descriptions
under row locks; changed or missing work is rejected. Scheduled steps check both
index and description against their current occurrence. Creation accepts only
category/task IDs returned by this message's listing tools and rechecks ownership
in the write itself. Full assistant/tool history
is retained, with at most four model turns, one tool call per turn, and a 45-second
timeout per model call. Parallel guessed list/mutation batches are rejected.
A successful completion receives deterministic server-backed confirmation followed by
the freshly resolved `DailyService::current_messages` summary, using the same
HTML grouping, status marks and splitting as `/today` and finalization. Plain
confirmation text is escaped separately; preformatted summary chunks retain HTML.
Creation replies use the same server-backed confirmation format but append no daily
summary, because new work is not selected for today. Blank descriptions, unknown
urgency values, missing rows and archived parents are clean pre-write rejections
returned to the model; storage failures are ambiguous commit outcomes that stop
the conversation without automatic retry.
If loading the summary fails, the bot preserves the successful completion reply
and directs the user to `/today`; delivery failure never retries the mutation.
Mutation failure stops the conversation without automatic retry. After an error or
lost reply, check `/today` for completion changes and the Mini App's task/category
list for created tasks or added subtasks before retrying; new work need not appear
in `/today`. Error replies include both recovery paths. A read-only reply states
that no tasks changed.
Each message can complete, create, move, or plan one item; clarification requires another text or voice message
with the full task name/category (no conversation history is stored). Audio,
typed text, transcripts and tool results stay in memory, though OpenAI receives the request text
and listed daily task data to resolve requests. Tests use local model mocks and
fresh PostgreSQL containers, with no live provider calls.

### Morning backlog reminders

Migration `0013_backlog_reminders.sql` adds durable follow-up delivery state to
morning offers. After Yes or No commits, the bot sends the live `/remind` backlog.
Unanswered offers wait for a decision; invalid, expired, and repeated callbacks
do not create reminders. Empty/informational-only offers finish setup without
buttons and immediately enable the follow-up. Empty automatic backlogs send no
message. Failed delivery retries after a five-minute lease until the offer expires;
each attempt resolves current tasks and picks again. Callback offsets advance
before follow-up delivery, so delivery failure cannot replay acceptance.
Multiple due timezone groups wait until all pending decisions finish and share
one follow-up per local morning date.

Users with unfinished ordinary work also get an 08:00 morning group when there
is no existing current group. Timezone comes from their latest-expiring saved
daily pick, then latest morning offer, then latest scheduled/reminder task, with
UTC fallback if none exists. Local calendar arithmetic preserves 08:00 and the
following 02:00 expiry through DST. Restart catches up the current valid morning
only; no missed-day backlog is sent. Delivery state prevents routine resends after
success, while ambiguous network failure can still duplicate a message.

### Scheduled tasks

Migration `0009_scheduled_tasks.sql` adds directly user-owned `scheduled_tasks`
templates and `scheduled_occurrences` snapshots, without categories or synthetic
category records. Template POST/PUT example:

```json
{"description":"Sport exercises","weekdays":[1,3,5],"timezone":"Europe/Berlin","subtasks":[{"description":"Warm up","completed":false}]}
```

Weekdays are distinct ISO day numbers (Monday=1 through Sunday=7), with at least
one required; all seven means every day. Timezone is required and validated
against Rust's bundled IANA database. Subtasks default to an empty list.
Scheduled tasks have no urgency; migration `0010_scheduled_tasks_without_urgency.sql`
removes urgency from templates and occurrences while preserving existing progress.
Templates return the input fields plus generated `id`.
Template responses also include nullable `available_today_until` (Unix milliseconds):
the current unfinished occurrence's expiry, or a due template's prospective expiry
when not generated yet. Listing templates never creates or selects occurrences.
Template step flags are normalized to false; step IDs are not accepted.
Descriptions and step descriptions must be nonblank. Unknown fields are rejected.

`dao::maintenance::generate_scheduled_at` generates only the current
planning day, using `planning::daily_reset` and local calendar dates (including DST).
Planning days start at 02:00; before then, the previous weekday still applies.
An occurrence snapshots description, timezone, and steps, all initially unchecked.
New occurrences are unselected candidates, absent from daily reads and summaries
until the owner accepts their morning offer or adds them manually. Progress writes
and removal require selection.
Owners can also explicitly select via `POST /scheduled-tasks/{template_id}/daily`
without a body, including before 08:00, after skipping/declining offers, or after
creating a due template. It lazily generates the current day, selects the owned
unexpired unfinished occurrence, and unhides a removed occurrence without resetting
its snapshot, steps, or progress. Repeated calls preserve identity and expiry.
Off-day, completed, expired, missing, and unowned targets return `404` (invalid IDs
return `400`). Existing occurrence snapshots determine eligibility after template
edits; future snapshots follow the changed schedule. Morning decisions are unchanged.
Uniqueness on `(scheduled_task_id, planning_date)` prevents duplicates under
concurrent sweeps/requests. Generation runs every 30 seconds in the existing worker,
on scheduled daily reads, and before summary resolution. Restart catches up today's
due candidates only; missed days are not backfilled. New due templates generate
candidates on the next daily read, but never automatically join the daily list.

Daily responses contain `{id, scheduled_task_id, description, subtasks,
completed, expires_at}` with expiry in Unix milliseconds. Completion accepts
`{"completed":true}`; subtask writes accept the same object list as ordinary tasks,
but without stable IDs. A nonempty fully checked list completes only that
occurrence. Occurrences remain editable/reopenable until expiry and never archive
their template. Expired, hidden, missing, or inaccessible occurrences return `404`
for progress writes. Removal sets a hidden tombstone so refresh cannot regenerate
today's occurrence. Template edits affect future snapshots, preserving today's
progress; template deletion cascades to all its occurrences. Occurrence snapshots
remain stored after expiry but are excluded from all active reads and summaries.

Finalization includes selected visible unexpired occurrences with ordinary picks in the
same SQL snapshot. Internal negative occurrence IDs separate summary groups from
positive ordinary task IDs; API identities remain positive and use separate routes.
Migration `0011_scheduled_morning_offers.sql` adds selection state, snapshot timezones,
and durable `morning_offer_scheduled_items` links. Existing occurrences retain their
selection and progress; future occurrences require opt-in. Each due planning day
gets an 08:00 offer in its saved timezone, even without ordinary carryover. Matching
owner/timezone/reset offers combine both types of work. Yes selects only linked,
still-owned, unexpired, unfinished, unhidden occurrences atomically with ordinary
picks. No leaves candidates unselected. Scheduled occurrences never carry over;
future due days get fresh candidates regardless of previous decisions/progress.
Candidates created after an offer is sent or answered are not added to that offer.

### Reminder tasks

Migration `0012_reminder_tasks.sql` adds directly user-owned `reminder_tasks`
and durable `morning_offer_reminder_items` links. POST/PUT input:
`{"description":"Dentist","due_at":1804516200000,"timezone":"Europe/Berlin"}`.
`due_at` is required Unix milliseconds (1970 through 9998), not a naive local
datetime. Optional `all_day: true` means only its calendar date in the saved
timezone is meaningful: work can be done anytime during that day. Omitted
`all_day` defaults to false for compatibility with timed reminders; null and
non-boolean values are rejected. The frontend uses a required date and optional
time, sending device-local midnight as the date carrier when time is blank.
Description-only edits preserve the original instant and timezone, including
all-day reminders saved in another timezone. Timezone is validated with `chrono-tz`.
No categories, urgency, or subtasks.
Unknown fields and blank descriptions are rejected. Responses add `id`,
`completed`, and nullable `expires_at` (Unix milliseconds of daily selection expiry).
Responses also include nullable `available_today_until`: the end of the saved-zone
calendar date when this unfinished reminder is due today. The UI uses this eligibility
window plus daily membership to show Add to today. `POST /reminder-tasks/{id}/daily`
without a body selects an owned unfinished reminder only on its saved-zone calendar
date, regardless of morning-offer state or event time. Repeated selection is
idempotent; expiry remains the following calendar day's 02:00, including DST.
Future, past, completed, missing, and unowned reminders return `404`; invalid IDs
return `400`. Neither selection endpoint completes work or sends a bot report.
Expired selections are excluded from summaries even when the app is closed.
Completion takes `{"completed":true}` or false and preserves selection and details.
Completed reminders remain editable/reopenable until 02:00 after their due date
in the saved timezone. `maintenance::expire_completed_reminders` deletes them
and their cascading offer links at that boundary, using Rust calendar/DST rules.
The 30-second worker sweep and user-scoped reminder listing both run cleanup,
including overdue completed reminders after downtime and reminders never selected
for today. Unfinished reminders remain stored and visible. Ordinary-task archive
rules do not apply. All operations are scoped to authenticated ownership.

`dao::maintenance::prepare_reminders_at` joins the same owner/timezone/reset
morning groups as existing offers. Reminder calendar dates use the saved timezone,
including DST and times before 02:00; unlike recurring schedules, an event at 00:30
belongs to its calendar date. The previous date's 08:00 message lists tomorrow's
one-time tasks with exact local time or All day, plus timezone, without selecting them. Notice-only
groups send plain informational messages without Yes/No buttons. The event date's
08:00 offer includes reminders with ordinary carryover and recurring candidates;
Yes selects only today's linked, still-owned, unfinished, unchanged reminders.
No never selects reminders. Tomorrow's notices are never accepted by today's Yes.
Accepted reminders join daily summaries under ⏰ Reminders and expire at the
following calendar day's 02:00; removal preserves the reminder and completion.
At expiry, completed reminders are deleted; unfinished reminders remain.
They never recur or carry over, and there is no alert at event time.

Independent bot alerts remind users of unfinished work regardless of daily
selection or morning-offer decisions. Timed reminders alert one elapsed hour
before `due_at`, including across midnight/DST. All-day reminders alert at saved-zone
21:00, 23:00, and 23:55 on their calendar date. `planning::reminder_alert_window`
owns these rules and shared DST wall-time resolution. No frontend must remain open.

Migration `0020_reminder_alerts.sql` adds `reminder_alerts`, keyed by reminder,
exact due instant, timezone, all-day mode, and slot. It preserves existing reminder
data and daily/morning state. Delivery uses the elected worker's 30-second sweep,
independently of morning delivery failures. Each attempt locks/rechecks the live
reminder's identity, ownership, completion, and current description, then commits
a one-minute lease before sending. Successful delivery persists `sent`; failures
retry after the lease without blocking other recipients. Deletion cascades jobs;
rescheduling/timezone/mode changes invalidate old snapshots. Description-only edits
do not re-alert an already-sent slot. Identical saved schedule identities retain
their sent history, including after completion/reopening or moving away and back.
No selection or progress changes are made by alerts. Detailed notes are excluded;
names are HTML-escaped and long messages use the existing Telegram splitter.

Each all-day window ends at the next slot, with the last ending at midnight
(not daily-selection expiry at 02:00); timed alerts expire at `due_at`. Downtime
or creation during a window sends only that window's alert, without backfilling
earlier slots or past dates. Retries stop at the same boundary. Ambiguous network
failure/crash after Telegram delivery can still duplicate an alert. Restart the
backend to apply the migration; existing unfinished reminders become eligible.

Date-only reminders show their date and `All day` instead of an artificial time
in morning messages, daily summaries, and assistant daily listings. The same
morning, manual-selection, completion, expiry, and cleanup rules apply to both modes.
Migration `0019_reminder_optional_time.sql` adds `all_day BOOLEAN NOT NULL DEFAULT
FALSE` to reminders and offer snapshots; existing times, progress, selections, and
offer links are preserved. Restart the backend to apply it.

Links snapshot exact instant/timezone and all-day mode. Rescheduling or changing
only the time mode clears selection, preserves completion, and invalidates old
buttons; description-only edits preserve selection.
Deleting reminders cascades links. Candidates created after their morning group was
sent/answered do not join that offer. The existing worker, retry lease, private-chat
ownership, idempotent decisions and durable delivery state apply. Restart catches
up still-valid morning groups only, without backfilling missed dates. A tomorrow
notice is suppressed once that event date has started.

Migration `0016_missed_reminders.sql` caps existing daily reminder selections;
backend manual selection and morning acceptance enforce the same event date's
following local 02:00 boundary after migration 0018, including DST. Reminder API
responses expose expired selections as `expires_at: null` immediately; the worker
also clears expired selection storage, preserving unfinished reminders and deleting
completed reminders past their due date's following 02:00 boundary.
At the next date's 08:00, morning messages include an informational note naming
yesterday's unfinished reminders, including ones not accepted into the daily list.
Durable `yesterday` offer links reuse delivery leases and sent-state deduplication.
They are never accepted by Yes or carried into today's list. Note-only mornings
send without buttons. Delivery rechecks ownership, completion, exact instant and
timezone; deleted/rescheduled reminders disappear. Older missed dates are not
backfilled, and yesterday's note is suppressed once another calendar date starts.

### Morning carryover offers

Migration `0014_tomorrow_tasks.sql` adds `tomorrow_tasks`, independent of
`daily_tasks`, with the same task-owned stable step identities. The tomorrow routes
reuse daily selection validation, ownership, archive rejection, bulk selection,
and removal through `DailyService` and `PgDailyDao::tomorrow`. POST/DELETE bodies
match daily bodies, with optional POST `date` (`tomorrow` or `YYYY-MM-DD`, default
tomorrow). Explicit dates must be strictly after the saved timezone's current
calendar date, through year 9998, using the same validator as daily moves.
Selection changes no current daily picks or original progress, replaces each
pick's existing future plan, and removes earlier morning-offer links so old
buttons cannot restore replanned work early. Responses list only next-calendar-day
plans as `{task_id, subtask_id, expires_at}[]`, even after a later-date save. Here
`expires_at` is the target calendar date's 02:00 handoff instant in Unix
milliseconds, not the end of an accepted daily pick. `planning::tomorrow_reset` uses the
next local calendar date even when selection happens before 02:00, including DST.
Tomorrow picks never appear in today's reads, `/today`, or finalized summaries.

The worker sweeps expired tomorrow rows before other morning preparation; lazy
reads, removal, and expired-pick replacement also preserve work explicitly through
`dao::maintenance::expire_picks` in the same transaction. At handoff, unfinished owned picks enter
the same owner/timezone/reset morning group and deduplicate against carryover.
An offer is created even with only tomorrow picks. Its 08:00 delivery, Yes/No
decision, live completion/deletion filtering, stable step links, expiry, retry,
and restart behavior reuse ordinary carryover. Removing future picks creates no
offer; deleting tasks cascades, and removed steps are cleaned in the same list
replacement transaction. Accepted picks expire at the following local 02:00.
Expired missed dates are not backfilled. Reopen/Refresh loads bot-accepted picks.

Migration `0008_morning_offers.sql` stores the IANA timezone on each daily pick.
Legacy picks fall back to UTC; selecting them again records the current device
timezone. Backend rollover captures unfinished picks before expired rows are
deleted or replaced, including lazy API cleanup and selection before the sweep.
Removed active picks do not create offers. `morning_offers` groups by owner,
timezone, and reset instant; `morning_offer_items` retains stable task/step links.
This preserves yesterday's work without keeping it in today's active list.

At 08:00 local time on the reset date, the bot sends the still-unfinished work
and any linked scheduled candidates due that day
with Yes/No inline buttons. Rust local-calendar arithmetic and IANA timezone
rules apply, including DST. Completed/deleted work is filtered again before
delivery and acceptance. Empty offers send nothing. Yes atomically adds eligible
picks with their next local 02:00 expiry; already-active picks keep their expiry.
No consumes the offer without changing picks. Repeated choices are idempotent;
offers expire at the following local 02:00 and cannot be accepted afterward.
Task locks serialize acceptance with app edits/completion. Only the owning user's
callback from their private chat is accepted, using identity returned by Telegram.
Reopen or refresh the Mini App to load picks restored through the bot.

Today's suggestions, tomorrow's reminder notices, and yesterday's missed-reminder
note share one HTML message per offer when they fit. Longer content splits only
at Telegram's 4096 rendered UTF-16-unit limit. The final chunk always ends with
the selection question and Yes/No buttons, explicitly applying to today's
suggestions; informational reminder sections are never selected. `/morning`
resends this same combined format if the first offer was skipped.

The backend starts a worker automatically with the existing bot token. It sweeps
every 30 seconds and polls `getUpdates` every 2 seconds for `callback_query` and
`message` updates.
A dedicated PostgreSQL advisory-lock session elects one worker per database;
other instances wait. Keep this token's webhook disabled and do not run another
poller for the same bot. No webhook endpoint or additional service is required.
Migration `0015_bot_poll_offsets.sql` stores polling offsets per numeric Telegram
bot ID in `bot_poll_offsets`, so replacing a bot starts an independent cursor and
rotating its token preserves its cursor. The unassignable legacy `bot_poll_state`
cursor is retained but unused; the first upgraded poll may process pending updates
again. Already-processed update IDs are ignored. Command/text/voice offsets commit
before reply side effects; offer decisions commit before callback acknowledgement,
so replay cannot repeat an acceptance.
Pending deliveries use a five-minute retry lease. A network failure after Telegram
accepted a message may produce a duplicate prompt, but its buttons still share one
idempotent offer. All error logs omit bot URLs/tokens. Shutdown cancels the worker
and closes its advisory-lock session. The backend must run to send reminders;
restart catches up only offers still within their validity window.

Completion PUT JSON: `{"completed":true}` archives; `{"completed":false}` restores.
This endpoint requires a boolean and rejects unknown fields. Both operations are
idempotent and user-scoped. Task responses always include `completed`; ordinary
task POST creates an active task and PUT does not change completion state.
Task GET/list include archived data so clients can display a separate archive.
Archived tasks reject ordinary PUT (including category/urgency changes), subtask
replacement, and DELETE with `409` and
`{"error":"archived tasks are read-only; restore the task first"}`. Inaccessible
tasks still return `404`. DAO writes lock the user-owned task row in a transaction
before checking state, serializing edits/deletes against completion; a preceding
service-layer lookup alone would allow racing writes to mutate archived tasks.
Subtasks PUT JSON:
`{"subtasks":[{"description":"Design schema","completed":true},{"description":"Build UI","completed":false}]}`.
Send an empty list to remove all subtasks. The field is required on this route;
every step requires a string description and boolean completed flag. Unknown step
fields, legacy string entries, null, and malformed objects are rejected. Every
description must be nonblank. New UI steps start with `completed: false`.
Task responses always include `subtasks` (an empty array by default). Ordinary
task POST creates an empty list; ordinary task PUT preserves existing subtasks,
including when moving categories. List replacement is atomic and last-write-wins.
Saving a nonempty list where every step is complete also sets parent `completed`
to true in the same database write. This includes deleting the last unfinished
step from a list with finished steps remaining. Empty lists stay active. Finished
steps remain in place; they have no separate archive and can be unchecked while
the parent is active. Archived parents still reject all subtask writes with `409`.
Restore preserves subtask flags and leaves the task active; a subsequent subtask
write recalculates completion. Manual parent completion does not change step flags.
The same ownership checks apply; missing/inaccessible parent tasks return `404`.
Task POST/PUT JSON: `{"category_id":1,"description":"Build backend","urgency":"upcoming"}`.
Task responses always include `urgency`. Omitted urgency defaults to `someday`
on both POST and PUT (PUT replaces the task); null and unknown values are rejected
by the JSON extractor. Clients should send the selected urgency on every write.
Responses include generated `id` fields. IDs must be positive. A nonexistent
category filter returns an empty list. Category responses also include `user_id`.

Service errors use `{"error":"message"}`: invalid input `400`, missing entity or
referenced category `404`, nonempty category deletion or archived task write `409`, storage failure
`500` with no database details exposed. Malformed JSON/path/query inputs use
Axum's extractor rejection responses (including `400`, `415`, and `422`).

### Bot-to-Mini-App links (discussed, not implemented)

Future bot messages can use `sendMessage` with inline URL buttons or text links
to launch a Mini App at a category/task. One option, after configuring a Main
Mini App in BotFather, is `https://t.me/<bot_username>?startapp=category_42`.
The payload format is illustrative, not an implemented contract. A private-chat
`web_app` inline button can instead target the HTTPS app URL with a destination
query parameter. Main Mini App setup is separate from the existing menu button.

Keep message sending and link construction in Telegram-specific integration;
reuse user-scoped application services for selecting records. Destination IDs
are navigation hints, not access grants. Existing Mini App authentication and
ownership checks must apply when the frontend loads the destination.

## Architecture and modularity

- Split independent responsibilities into focused Rust modules as functionality grows.
- Keep `main.rs` focused on startup, configuration, and wiring modules together.
- Keep core domain and application logic independent of HTTP, Telegram, and PostgreSQL details.
- API handlers and bot interactions must reuse the same application logic.
- Keep persistence, API transport, and Telegram integration in separate modules.
- Do not add application-defined database functions, procedures, or triggers.
  Update Rust application/DAO logic and transactional call paths instead. Historical
  migrations retain former definitions for checksum-compatible upgrades; migration
  0018 removes them. Upgrade with old backend instances stopped so no old writer
  calls removed functions or bypasses the new explicit rollover handling.
- Prefer clear module boundaries within this crate; introduce additional crates only when justified.
- Share one connection pool. Enforce relationships in PostgreSQL rather than
  relying on existence checks that can race with concurrent writes.
- Services depend on DAO traits; keep handlers thin and reuse services for future bot interactions.

## Testing

- Cover implemented behavior with appropriate unit and integration tests.
- Keep domain logic testable independently of external services.
- Each database-backed test starts its own `postgres:16-alpine` Testcontainers
  container and applies production migrations using `db::connect_and_migrate`.
  Do not share containers or reset tables between tests. Docker must be running.
- Current tests exercise DAOs, services, and Axum's router in-process against
  real PostgreSQL. They do not launch the backend executable or a network server.
- Telegram adapter tests use a local mock HTTP server; API tests inject a recording
  sender. Tests never send real Telegram messages or need a real bot token.
- Include end-to-end coverage of complete backend workflows as the application develops.
- End-to-end tests are primarily maintained by the human project owner.
- Agents must not create, modify, delete, disable, or regenerate end-to-end tests,
  fixtures, snapshots, expected results, or their harness/configuration without
  an explicit human request specifically authorizing that work. A general
  feature request or failing test does not provide that authorization.
- Agents may run existing end-to-end tests and report failures; do not weaken
  assertions to make implementation changes pass.

## Commands

Run from `backend/`:

```sh
DATABASE_URL=postgres://user:password@localhost:5432/scheduler TELEGRAM_BOT_TOKEN='<your BotFather token>' OPENAI_KEY='<your OpenAI API key>' cargo run
cargo build
cargo check
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

`TELEGRAM_BOT_TOKEN` is required and must belong to the bot launching this Mini App.
`OPENAI_KEY` is required and nonblank; it authorizes voice transcription and
`gpt-4.1-mini` daily-task tool calling with OpenAI.
Keep both credentials backend-only; never use `VITE_*` variables for them.
`DATABASE_URL` is required for application startup and must point to an existing
PostgreSQL database; the database user needs schema migration permissions.
`BIND_ADDRESS` defaults to `127.0.0.1:3000`. Tests create their own databases and
do not need `DATABASE_URL`. Run individual suites with `cargo test --test dao`,
`cargo test --test services`, or `cargo test --test api`.

No separate human-maintained end-to-end suite exists yet. Document its commands
when introduced with explicit human authorization.

Keep `Cargo.lock` version-controlled for reproducible application builds.
