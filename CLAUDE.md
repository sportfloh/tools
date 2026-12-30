# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```sh
# Develop trackit with live reload (serves on http://localhost:8080)
cd tools/trackit && trunk serve

# Production build for trackit (output in tools/trackit/dist/)
cd tools/trackit && trunk build --release

# Format (workspace root — applies to all tools)
cargo fmt

# Lint (workspace root — target must be specified, all tools are WASM-only)
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings

# Run native unit tests (workspace root)
cargo test --lib

# CSP hook, landing-page hash and no-zoom tests (workspace root)
python3 -m unittest discover -s tools/_shared
```

The pre-commit hook (`.githooks/pre-commit`) runs the CI `lint` checks: `cargo fmt --check` (it
fails instead of rewriting unstaged files) then the clippy command above. Activate it once per clone:

```sh
git config core.hooksPath .githooks
```

### Cloud container setup (Claude Code on the web)

`.claude/hooks/session-start.sh` runs as a SessionStart hook (only when
`CLAUDE_CODE_REMOTE=true`) and installs everything this file refers to:

- **synchronously** — the Rust toolchain from `rust-toolchain.toml` (stable + `wasm32-unknown-unknown`
  + rustfmt/clippy; rustup adds missing components on first use), cargo-binstall, trunk and
  wasm-pack (via `scripts/install-wasm-tools.sh`), cargo-edit, ast-grep, fd, ripgrep, and a
  chromedriver matching the preinstalled Playwright Chromium (both linked into
  `/opt/claude-tools/bin`, which is prepended to `PATH` via `CLAUDE_ENV_FILE`). A tool that fails
  to install is logged and skipped instead of aborting the hook.
- **in the background** — `sem` and `weave` (no prebuilt binaries; ~10 min source build,
  log at `/tmp/claude-session-start/sem-weave.log`). When done it configures the
  `merge.weave` driver in `.git/config` and runs `sem setup`.

It is idempotent: a second run takes well under a second.

## Tests

```sh
# Native unit tests (workspace root — no WASM toolchain needed)
cargo test --lib

# WASM integration tests (from the tool directory — requires Chrome or Firefox)
cd tools/trackit && wasm-pack test --headless --chrome
cd tools/tech-event-announce && wasm-pack test --headless --chrome   # storage.rs, date.rs
cd tools/trachtenberg && wasm-pack test --headless --chrome          # state.rs, storage.rs
```

Both workflows set up Rust through the composite action `.github/actions/setup-rust` (toolchain +
Cargo cache, one `cache-key` per job). `ci.yml` runs on PRs: a `lint` job (Python tests, `cargo fmt --check`, clippy, once for the
workspace) and a `test` job per tool (matrix: native tests via `cargo test --lib -p <tool>`, then
`wasm-pack test`). Branch protection needs the check names `lint`, `test (trackit)`,
`test (tech-event-announce)` and `test (trachtenberg)`, so the matrix stays a literal list. `deploy.yml` runs
`cargo test --lib` before building, so a PR merged before its CI finished still cannot deploy
failing code; it builds, verifies and assembles every tool in its `TOOLS` list, then hands `dist/`
to `actions/upload-pages-artifact` and `actions/deploy-pages`.

### Current coverage (115 native + 53 WASM + 15 Python tests)

TEA = tech-event-announce, TB = trachtenberg. The two `storage.rs` tests run in both.

| Test | Kind | Where | What it checks |
|------|------|-------|----------------|
| `empty_events_all_zero` | native | `model.rs` | `event_row_counts` returns all zeros for empty input |
| `event_in_today_counts_all_periods` | native | `model.rs` | event at now counts in today, week, month, total |
| `event_yesterday_not_today_but_in_week_and_month` | native | `model.rs` | 24 h old event skips today, hits week + month |
| `event_eight_days_ago_only_in_month` | native | `model.rs` | >7 days old skips week, still in month |
| `event_before_month_start_only_in_total` | native | `model.rs` | event before month start only hits total |
| `mixed_events_correct_counts` | native | `model.rs` | combination of all boundary cases |
| `stale_boundaries_miscount_crossed_day` | native | `model.rs` | same event counted as today yesterday is NOT today with current bounds |
| `topic_header_counts_round_trip` | native | `model.rs` | `TopicHeader::counts` / `set_counts` map to the four `count_*` fields |
| `with_added_event_now_bumps_every_period` | native | `model.rs` | an event at now bumps today, week, month and total |
| `with_added_event_yesterday_skips_today` | native | `model.rs` | a 24 h old event bumps week, month, total but not today |
| `with_added_event_future_counts_month_but_not_week` | native | `model.rs` | a future event (manual add) is outside the rolling week but in the month |
| `with_added_event_keeps_identity` | native | `model.rs` | id and name are carried over unchanged |
| `merge_new_events_skips_duplicates` | native | `backup.rs` | import dedup by timestamp, against stored events and within the file |
| `merge_new_events_all_new` | native | `backup.rs` | nothing stored yet → everything is new, 0 duplicates |
| `validate_topic_name_trims` | native | `topics.rs` | surrounding whitespace is removed |
| `validate_topic_name_rejects_empty` | native | `topics.rs` | blank names are rejected |
| `validate_topic_name_rejects_duplicate_ignoring_case` | native | `topics.rs` | "running" clashes with "Running" |
| `validate_topic_name_allows_own_name` | native | `topics.rs` | keeping a topic's own name is fine (caller passes only *other* names) |
| `sort_topics_by_total_then_name` | native | `topics.rs` | topic order: most entries first, ties by name |
| `bucket_counts_assigns_by_half_open_ranges` | native | `stats_calc.rs` | chart buckets are `[start, next_start)`; last bucket ends at `end` |
| `bucket_counts_ignores_out_of_range` | native | `stats_calc.rs` | events before the first bucket or at/after `end` are not counted |
| `average_interval_needs_two_events` | native | `stats_calc.rs` | 0 or 1 events → `None` |
| `average_interval_is_span_over_gaps` | native | `stats_calc.rs` | `(max − min) / (n − 1)`, independent of input order |
| `format_interval_picks_a_readable_unit` | native | `stats_calc.rs` | "every 12 min" / "5 h" / "2.3 days" / "day" / "3 weeks" / "minute" |
| `map_url_formats_coordinates` | native | `geo.rs` | OpenStreetMap URL with 6-decimal lat/lon |
| `map_url_negative_coordinates_and_rounding` | native | `geo.rs` | negative coordinates; rounding to 6 decimals |
| `event_row_without_note_deserializes` | native | `model.rs` | legacy rows/backups without `note` still load (`note: None`) |
| `event_row_note_round_trips` | native | `model.rs` | `note` survives JSON serialisation |
| `topic_header_serde_round_trip` | native | `model.rs` | `TopicHeader` serialises and deserialises correctly |
| `topic_header_with_legacy_position_deserializes` | native | `model.rs` | headers stored with the former `position` field still load |
| `event_row_serde_round_trip` | native | `model.rs` | `EventRow` serialises and deserialises correctly |
| `bulk_export_serde_round_trip` | native | `backup.rs` | `BulkExport` + `TopicExport` round-trip through JSON |
| `parse_bulk_import_valid` | native | `backup.rs` | valid JSON deserialises to `BulkExport` with correct fields |
| `parse_bulk_import_invalid_returns_none` | native | `backup.rs` | malformed JSON and missing fields return `None` |
| `parse_bulk_import_rejects_unknown_version` | native | `backup.rs` | a backup with `version != 1` is rejected |
| `bulk_export_json_parses_back` | native | `backup.rs` | our own JSON export imports again (ids, events) |
| `normalize_import_line_pads_and_cuts_milliseconds` | native | `backup.rs` | `YYYY-MM-DD HH:MM:SS[.f…]` → local ISO with exactly 3 fraction digits |
| `normalize_import_line_rejects_blank_and_dateless_lines` | native | `backup.rs` | blank / no space → `None` |
| `normalize_import_line_rejects_non_digit_fraction_without_panicking` | native | `backup.rs` | `…00.1€` (multi-byte) used to panic in a byte slice; now `None` |
| `format_topic_export_sorts_oldest_first` | native | `backup.rs` | plain-text export lines, oldest first, `….mmm000` |
| `local_parts_formats_pad_every_field` | native | `time.rs` | `LocalParts`: `datetime_local` / `display` / `export_line` / `date` formats |
| `other_names_skips_the_given_topic` | native | `topics.rs` | names of all topics but one (or all with `""`) |
| `index_of_name_ignores_case_and_whitespace` | native | `topics.rs` | an import of "running" belongs to topic "Running" |
| `plan_import_rekeys_new_rows_and_counts_all` | native | `import.rs` | duplicates dropped, new rows get fresh ids + the topic id, counts cover old + new |
| `backup_message_notes_failures` | native | `import.rs` | backup toast text, with " – some topics failed" |
| `count_noun_singular_and_plural` | native | `text.rs` | "1 topic" / "3 topics" |
| `import_message_with_duplicates` | native | `import.rs` | toast text incl. "(15 duplicates skipped)" |
| `import_message_singular` | native | `import.rs` | singular nouns in the toast text |
| `import_message_without_duplicates` | native | `import.rs` | no parenthetical when nothing was skipped |
| `parse_add_param_raw_present` | native | `deep_link.rs` | `?add=` param is extracted correctly, including encoded values |
| `parse_add_param_raw_absent` | native | `deep_link.rs` | missing / non-matching params return `None` |
| `back_swipe_needs_edge_start_and_mostly_horizontal_move` | native | `gestures.rs` | swipe-back: starts < 40 px from the edge, > 50 px right, more horizontal than vertical |
| `row_swipe_thresholds` | native | `gestures.rs` | row swipe: < −50 px reveals Delete, > 20 px hides it |
| `counts_summary_lists_every_period` | native | `topic_card.rs` | "1 today · 2 wk · 3 mo · 40 total" |
| `location_values_format_units_and_missing_fields` | native | `event_detail.rs` | coordinates to 6 places with °, units after a space, "—" when missing |
| `column_path_rounds_the_top_only` | native | `stats.rs` | SVG column path; corner radius capped by a short column |
| `chat_renders_full_template` | native | `templates.rs` (TEA) | all placeholders appear in the Chat output |
| `chat_with_empty_inputs_preserves_structure` | native | `templates.rs` (TEA) | empty inputs keep template frame intact |
| `email_subject_renders_correctly` | native | `templates.rs` (TEA) | subject line matches expected format |
| `email_subject_empty_inputs` | native | `templates.rs` (TEA) | empty inputs produce correct empty-slot subject |
| `email_body_renders_full_template` | native | `templates.rs` (TEA) | greeting, placeholders, sign-off all present |
| `mastodon_renders_correctly` | native | `templates.rs` (TEA) | date+time inline, topic and description present |
| `grapheme_count_treats_combining_diacritic_as_one` | native | `mastodon.rs` (TEA) | decomposed base+combining-mark counts as 1 grapheme, not 2 |
| `mastodon_char_count_plain_text_matches_naive_count` | native | `mastodon.rs` (TEA) | plain text with no URL matches expected grapheme count |
| `mastodon_char_count_single_url_counts_as_23` | native | `mastodon.rs` (TEA) | a single `https://` URL counts as a flat 23 chars |
| `mastodon_char_count_multiple_urls_each_counts_as_23` | native | `mastodon.rs` (TEA) | each URL in a multi-URL string counts as 23 independently |
| `mastodon_char_count_url_at_start_of_text` | native | `mastodon.rs` (TEA) | URL detection works when the URL opens the string |
| `mastodon_char_count_url_at_end_of_text_no_trailing_space` | native | `mastodon.rs` (TEA) | URL detection works with no trailing whitespace (end-of-string) |
| `mastodon_char_count_url_glued_to_trailing_punctuation_included_in_span` | native | `mastodon.rs` (TEA) | punctuation glued to a URL is swallowed into its span (documented simplification) |
| `mastodon_char_count_long_url_still_counts_as_23` | native | `mastodon.rs` (TEA) | a 58-char URL still counts as 23, decreasing the total |
| `mastodon_char_count_no_url_returns_plain_chars_count` | native | `mastodon.rs` (TEA) | non-ASCII text with no URL matches `grapheme_count` exactly |
| `mastodon_char_count_combining_diacritic_counts_as_one_grapheme` | native | `mastodon.rs` (TEA) | decomposed diacritic in surrounding text counts as 1 grapheme |
| `mastodon_char_count_emoji_with_modifier_counts_as_one_grapheme` | native | `mastodon.rs` (TEA) | emoji + skin-tone modifier (2 codepoints) counts as 1 grapheme |
| `parse_de_date_valid` | native | `date.rs` (TEA) | `DD.MM.YYYY` and `D.MM.YYYY` (trimmed) parse |
| `parse_de_date_rejects_impossible_dates` | native | `date.rs` (TEA) | 31.04., day 0, month 13, ISO format, 2-digit year, empty |
| `parse_de_date_handles_leap_years` | native | `date.rs` (TEA) | 29.02. in 2024/2000 valid, in 2025/1900 not |
| `weekday_known_dates` | native | `date.rs` (TEA) | Sakamoto weekday for known Saturdays / Tuesday / Thursday |
| `date_warning_messages` | native | `date.rs` (TEA) | no hint for empty / Saturday; "kein Samstag (Dienstag)"; "Ungültiges Datum" |
| `subject_uses_custom_time` | native | `templates.rs` (TEA) | `Settings.time` replaces "14 Uhr" in the subject |
| `email_body_uses_custom_signature_and_time` | native | `templates.rs` (TEA) | custom signature and time; no default left over |
| `chat_and_mastodon_use_custom_time` | native | `templates.rs` (TEA) | custom time in chat and Mastodon texts |
| `mailto_url_encodes_reserved_chars_and_spaces` | native | `mailto.rs` (TEA) | `&`, `?`, spaces → `%26`, `%3F`, `%20` |
| `mailto_url_encodes_umlauts_and_newlines` | native | `mailto.rs` (TEA) | UTF-8 percent-encoding, `\n` → `%0D%0A` |
| `mailto_url_round_trips_full_email` | native | `mailto.rs` (TEA) | a real subject/body yields a URL without raw spaces/newlines |
| `days_until_next_saturday_every_weekday` | native | `date.rs` (TEA) | 1–7 days ahead for every weekday; Saturday → next week |
| `format_de_date_pads_day_and_month` | native | `date.rs` (TEA) | `DD.MM.YYYY` with zero-padded day and month |
| `settings_from_inputs_trims_and_falls_back_to_defaults` | native | `templates.rs` (TEA) | `Settings::from_inputs`: blank fields → defaults, others trimmed |
| `parse_valid_import_line` | WASM | `backup.rs` | valid timestamp line parses to an `EventRow` |
| `parse_empty_import_line_returns_none` | WASM | `backup.rs` | empty / blank lines return `None` |
| `parse_malformed_import_line_returns_none` | WASM | `backup.rs` | bad input returns `None` |
| `format_timestamp_has_expected_shape` | WASM | `time.rs` | output is 21-char `DD.MM.YYYY - HH:MM:SS` |
| `format_timestamp_shape_is_stable_for_any_valid_iso` | WASM | `time.rs` | shape holds for a second ISO input |
| `iso_string_is_utc_iso_8601` | WASM | `time.rs` | `iso_string`: non-empty, contains `T`, ends with `Z` |
| `event_row_now_stamps_the_current_instant` | WASM | `time.rs` | `EventRow::now`: fresh id, given topic, `timestamp` and `timestamp_ms` are the same instant |
| `parse_local_datetime_accepts_input_values_only` | WASM | `time.rs` | a `datetime-local` value parses; empty / garbage → `None` |
| `now_local_datetime_str_has_expected_shape` | WASM | `time.rs` | 19-char `YYYY-MM-DDTHH:MM:SS` layout |
| `new_id_is_uuid_v4` | WASM | `time.rs` | ID is a version-4 UUID (`crypto.randomUUID()`) |
| `local_datetime_str_round_trips_to_the_second` | WASM | `time.rs` | `datetime-local` value parses back to the same second |
| `day_starts_are_consecutive_local_midnights` | WASM | `time.rs` | 30 local midnights, 23–25 h apart, last one is today |
| `week_starts_are_consecutive_mondays` | WASM | `time.rs` | 12 Monday midnights, ~7 days apart, current week contains now |
| `short_day_label_formats_local_date` | WASM | `time.rs` | "Mon 5 Oct" |
| `new_id_is_unique_across_calls` | WASM | `time.rs` | two consecutive calls differ |
| `time_boundaries_ordering_invariants` | WASM | `time.rs` | `today_start ≤ now < today_end`, `month_start ≤ now`, `week_start ≤ now` |
| `time_boundaries_today_span_is_exactly_one_day` | WASM | `time.rs` | `today_end − today_start == 86 400 000` |
| `time_boundaries_week_start_is_seven_days_before_now` | WASM | `time.rs` | `now − week_start == 7 × 86 400 000` |
| `export_topic_does_not_panic` | WASM | `backup.rs` | smoke test: empty slice + one-event slice don't panic |
| `idb_save_and_load_topic` | WASM | `db.rs` | save a `TopicHeader`, reload, verify presence |
| `idb_add_and_load_events` | WASM | `db.rs` | add event, load by topic ID, verify it exists |
| `idb_delete_event` | WASM | `db.rs` | add event, delete it, verify not found |
| `idb_delete_topic_cascades` | WASM | `db.rs` | deleting a topic removes its header and all its events |
| `idb_save_topic_header_overwrites` | WASM | `db.rs` | saving same topic ID twice overwrites counts (upsert) |
| `idb_load_events_sorted_descending` | WASM | `db.rs` | `load_events_for_topic` returns events newest-first |
| `idb_refresh_topic_counts` | WASM | `db.rs` | `refresh_topic_counts` replaces stale counts with correct recomputed values |
| `idb_add_event_and_update_header_atomic` | WASM | `db.rs` | event and header written atomically; both present in IDB after success |
| `idb_update_event_does_not_resurrect_deleted_event` | WASM | `db.rs` | updating an event deleted meanwhile writes nothing |
| `idb_update_event_overwrites_existing_event` | WASM | `db.rs` | `update_event` overwrites an existing event in place |
| `idb_update_event_changes_timestamp_and_counts` | WASM | `db.rs` | moving an event 3 days back → today 0, week 1 after `refresh_topic_counts` |
| `idb_enrich_gps_keeps_note` | WASM | `db.rs` | a note written while the GPS fix was pending survives `enrich_gps` |
| `idb_enrich_gps_skips_deleted_event` | WASM | `db.rs` | a GPS fix for a deleted event writes nothing, returns `None` |
| `idb_open_failure_returns_err` | WASM | `db.rs` | a rejected IDB open (version downgrade) returns `Err` instead of panicking |
| `topic_signal_outlives_disposed_handler_scope` | WASM | `context.rs` | `new_topic_signal` survives disposal of the scope it was created in |
| `sorted_topics_follows_the_totals` | WASM | `context.rs` | a topic moves up as soon as its total overtakes another's |
| `armed_holds_one_row_at_a_time` | WASM | `context.rs` | `Armed`: arming one row disarms the other; `toggle` / `disarm` only touch the armed row |
| `manual_add_rejects_invalid_date_with_a_message` | WASM | `topic_detail.rs` | manual add of an unparsable time → "Invalid date" (shown as a toast, sheet stays open) |
| `undo_logged_event_restores_counts` | WASM | `logging.rs` | Undo deletes the logged event and brings counts back to 0 |
| `unless_saved_reports_only_failures` | WASM | `toasts.rs` | `Toasts::unless_saved`: a failed write shows its toast, a successful one nothing |
| `idb_add_events_bulk_writes_all` | WASM | `db.rs` | 50 rows written in one transaction are all stored |
| `idb_add_events_bulk_empty_is_ok` | WASM | `db.rs` | bulk insert of nothing commits |
| `idb_save_topic_headers_come_back_by_total` | WASM | `db.rs` | batch-saved headers come back from `load_topic_headers` with the most entries first |
| `idb_count_topic_events_matches_event_row_counts` | WASM | `db.rs` | index counts (`count_topic_events`) equal `event_row_counts` for today / 3 d / 10 d / last month / future events |
| `idb_upgrade_v1_to_v2_keeps_data_and_indexes_it` | WASM | `db.rs` | a v1 DB opened with the v2 schema keeps its events and counts them via `by_topic_time` |
| `idb_delete_topic_with_many_events` | WASM | `db.rs` | deleting a topic with 2 000 events removes them all, other topics untouched |
| `idb_load_all_topics_with_events_groups_by_topic` | WASM | `db.rs` | one read: topics in display order, each with its events newest first |
| `import_matches_topic_name_ignoring_case` | WASM | `import.rs` | importing "running" adds to "Running" instead of creating a second topic |
| `next_saturday_is_a_saturday_in_the_future` | WASM | `date.rs` (TEA) | the default date parses, is a Saturday and lies in the future |
| `storage_round_trip` | WASM | `storage.rs` (shared) | `localStorage` save + load, incl. newlines |
| `storage_missing_key_is_none` | WASM | `storage.rs` (shared) | unknown key → `None` |
| `every_rule_equals_real_multiplication` | native | `steps.rs` (TB) | all ten rules × 1–9 999 equal real multiplication; carries ≤ 2 |
| `units_tens_equals_real_multiplication` | native | `steps.rs` (TB) | the general method equals real multiplication on a grid of pairs |
| `terms_add_up_to_the_total` | native | `steps.rs` (TB) | the terms shown for a step sum to its total |
| `times_8_shows_the_worked_example` | native | `steps.rs` (TB) | 413 × 8: totals, terms and highlighted digits |
| `units_tens_shows_the_worked_example` | native | `steps.rs` (TB) | 43 × 26: totals, terms and highlighted digits |
| `expressions_show_where_a_value_comes_from` | native | `steps.rs` (TB) | "(9 − 1) × 2", "3 ÷ 2", "4 × 6 = 24" |
| `leading_step_can_write_zero` | native | `steps.rs` (TB) | 123 × 3 ends with a written 0 |
| `two_digit_leading_total_gets_its_own_carry_step` | native | `steps.rs` (TB) | 99 × 12: leading total 11 → extra carry step |
| `odd_five_depends_on_the_digit_not_the_neighbor` | native | `steps.rs` (TB) | 1005 × 7 incl. zeros inside the number |
| `push_stops_at_the_last_place` | native | `answer.rs` (TB) | typing stops when every place is filled |
| `right_answer_with_or_without_leading_zero` | native | `answer.rs` (TB) | a leading 0 is optional |
| `first_wrong_step_is_counted_from_the_right` | native | `answer.rs` (TB) | index of the first wrong digit |
| `missing_digits_are_wrong` | native | `answer.rs` (TB) | a too short answer is wrong at the first missing digit |
| `superfluous_digits_are_wrong` | native | `answer.rs` (TB) | extra non-zero digits are wrong |
| `random_problems_have_the_level_s_digits` | native | `problems.rs` (TB) | digit counts for every topic and level |
| `random_problems_vary` | native | `problems.rs` (TB) | the generator does not repeat one problem |
| `mixed_practice_needs_something_practised` | native | `problems.rs` (TB) | no progress → no topic |
| `mixed_practice_picks_practised_topics_and_favours_weak_ones` | native | `problems.rs` (TB) | weak topics come up > 3× as often |
| `counts_and_streaks` | native | `progress.rs` (TB) | attempts, correct, streak, best streak |
| `accuracy_and_time_of_recent_answers` | native | `progress.rs` (TB) | rounded percent; time of right answers only |
| `old_answers_drop_out_of_the_window` | native | `progress.rs` (TB) | only the last 20 answers count |
| `mastered_needs_a_full_window_at_90_percent` | native | `progress.rs` (TB) | 18 of 20 right is mastered; 17 of 20, or only 19 answers, is not |
| `json_round_trip` | native | `progress.rs` (TB) | stored progress loads again |
| `unreadable_json_starts_empty` | native | `progress.rs` (TB) | garbage or another version → empty progress |
| `every_topic_has_a_lesson_in_every_language` | native | `i18n.rs` (TB) | no topic hits the `unreachable!` arm |
| `lang_from_browser_tag` | native | `i18n.rs` (TB) | "de-AT" → German, everything else English |
| `seconds_use_the_local_decimal_separator` | native | `i18n.rs` (TB) | "4.2 s" / "4,2 s" |
| `keyboard_names_map_to_keys` | native | `keypad.rs` (TB) | digits, Backspace, Enter; nothing else |
| `progress_and_choices_survive_a_reload` | WASM | `state.rs` (TB) | progress, language and level come back from `localStorage` |
| `unusable_stored_level_falls_back` | WASM | `state.rs` (TB) | an out-of-range level → default |
| `refresh_all_counts_corrects_stale_signal` | WASM | `startup.rs` | `refresh_all_topic_counts` updates stale Leptos signals to match recomputed IDB counts |
| `test_inline_bodies_skip_external_scripts` | Python | `test_csp.py` | only `<script>` elements without `src` are hashed |
| `test_hash_source_matches_known_value` | Python | `test_csp.py` | sha256 source matches the CSP spec's example |
| `test_secure_page_puts_policy_first_in_head` | Python | `test_csp.py` | meta is the first `<head>` child, lists both hashes, no `unsafe-inline`, rest untouched |
| `test_secure_page_rejects_unexpected_inline_scripts` | Python | `test_csp.py` | a third inline script fails the build |
| `test_inject_refuses_a_second_policy` | Python | `test_csp.py` | running the hook twice is an error |
| `test_landing_page_meta_matches_its_style` | Python | `test_csp.py` | `tools/index.html`'s CSP hash matches its `<style>` block |
| `test_landing_page_tokens_match_base_css` | Python | `test_csp.py` | the landing page's light/dark `--…` tokens equal `base.css`'s |
| `test_debug_build_is_left_alone` | Python | `test_csp.py` | `main()` adds no CSP unless `TRUNK_PROFILE=release` |
| `test_release_build_rewrites_staged_index` | Python | `test_csp.py` | `main()` rewrites `$TRUNK_STAGING_DIR/index.html` with the policy |
| `test_release_build_with_bad_page_fails` | Python | `test_csp.py` | wrong inline-script count → exit 1 with a message |
| `test_missing_staging_dir_is_a_clean_error` | Python | `test_csp.py` | no `TRUNK_STAGING_DIR` → exit 2, no traceback |
| `test_landing_without_path_is_a_clean_error` | Python | `test_csp.py` | `--landing` without a path → usage, exit 2 |
| `test_every_tool_viewport_disables_zoom` | Python | `test_no_zoom.py` | every tool's viewport meta has `maximum-scale=1.0` and `user-scalable=no` |
| `test_base_css_allows_panning_only` | Python | `test_no_zoom.py` | `base.css` sets `touch-action: pan-x pan-y` on `html` |
| `test_keypad_sticks_to_the_bottom` | Python | `test_keypad.py` | trachtenberg's `.keypad` is sticky at `bottom: 0` with an auto top margin |

## TDD Workflow

Every new feature **must** follow the red → green → refactor cycle:

1. **Red** — Write a failing test that names the desired behaviour. Commit it
   alone (or together with a stub that makes it compile but still fail at
   runtime). Run the suite and confirm the new test fails and only the new
   test fails:
   ```sh
   cargo test --lib                    # native tests
   wasm-pack test --headless --chrome  # WASM tests
   ```

2. **Green** — Write the *minimum* production code to make the failing test
   pass. Do not polish or generalise yet. Confirm the full suite is still
   green.

3. **Refactor** — Clean up both production code and the test while keeping the
   suite green.

### Choosing the right test kind

| Logic touches… | Use |
|---|---|
| Pure Rust (no JS APIs, no `web-sys`) | `#[test]` in the module's `mod tests` (`model.rs`, `topics.rs`, …) — runs with `cargo test --lib` |
| JS APIs / `web-sys` / IndexedDB | `#[wasm_bindgen_test]` in the module's `#[cfg(all(test, target_arch = "wasm32"))] mod wasm_tests` — runs with `wasm-pack test`. IndexedDB tests open `db::test_db()` (`trackit-test-db`), never the app's `trackit-db` |
| Build scripts (`tools/_shared/*.py`) | `unittest` in `tools/_shared/test_*.py` |

Prefer native tests wherever possible; they are faster and need no browser.

## Repository layout

This is a Cargo workspace monorepo. Each tool lives under `tools/<name>/` and
is served at `https://<host>/tools/<name>/`.

```
Cargo.toml               ← workspace manifest: [workspace.package], shared [workspace.dependencies], [profile.release]
Cargo.lock               ← workspace lock file
rust-toolchain.toml      ← stable + wasm32-unknown-unknown + rustfmt/clippy
scripts/
└── install-wasm-tools.sh ← pinned trunk + wasm-pack (the one place their versions live)
.github/
├── actions/setup-rust/  ← composite action: Rust toolchain + Cargo cache (used by both workflows)
├── workflows/ci.yml     ← PR checks: lint + test (<tool>) matrix
├── workflows/deploy.yml ← main → GitHub Pages
└── dependabot.yml       ← weekly cargo + actions bumps (incl. .github/actions/*)
.claude/
├── settings.json        ← hooks (SessionStart tool install, PostToolUse auto-PR) + sem MCP
├── hooks/session-start.sh ← provisions web sessions (toolchain, trunk, wasm-pack, search tools, sem/weave)
└── auto-pr.sh           ← PostToolUse: opens a PR after `git push` (needs an authenticated gh; no-op otherwise)
tools/
├── _shared/             ← shared files, mostly used by each index.html via Trunk (not a crate)
│   ├── base.css         ← reset, colour tokens (light/dark), header, scrollbar
│   ├── csp.py           ← Trunk post_build hook: CSP meta with inline-script hashes
│   ├── test_csp.py      ← its unit tests + landing-page hash check
│   ├── test_no_zoom.py  ← viewport meta + touch-action of every tool
│   ├── test_keypad.py   ← trachtenberg's keypad sticks to the bottom edge
│   ├── storage.rs       ← localStorage wrapper, included by crates with #[path]
│   ├── register-sw.js   ← SW registration snippet (rel="inline")
│   └── service-worker.js← the one service worker (copy-file into each dist/)
├── index.html           ← static landing page, served at /tools/ (copied by deploy.yml)
├── tech-event-announce/ ← served at /tools/tech-event-announce/ (same layout as trackit)
├── trachtenberg/        ← served at /tools/trachtenberg/ (same layout as trackit)
└── trackit/             ← served at /tools/trackit/
    ├── Cargo.toml
    ├── Trunk.toml
    ├── index.html
    ├── manifest.json
    ├── src/
    ├── style/
    └── public/
```

To add a new tool: create `tools/<name>/` with its own `Cargo.toml` and
`Trunk.toml`, then add `"tools/<name>"` to the `members` list in the root
`Cargo.toml`, the `ci.yml` matrix, `TOOLS` in `deploy.yml` and a card in `tools/index.html`.

## Source modules

| File | Purpose |
|------|---------|
| `tools/trackit/src/main.rs` | Entry point — mounts the Leptos app |
| `tools/trackit/src/app.rs` | `App` root: provides the state, starts `boot`, lays out the three screens |
| `tools/trackit/src/context.rs` | Context types (`TopicList`, `Editing`, `Nav`, `PendingDelete(Armed)`, `DetailEvents`, `AppOwner`), `ctx::<T>()`, `find_topic`, `sorted_topics`, `new_topic_signal`, `provide_app_state` |
| `tools/trackit/src/startup.rs` | `boot` (open DB, load headers, apply `?add=`), `refresh_all_topic_counts`, `install_foreground_refresh` |
| `tools/trackit/src/deep_link.rs` | `?add=` links: `parse_add_param_raw`, `read_add_param`, `apply_add`, `strip_query` |
| `tools/trackit/src/header.rs` | `NavHeader` (‹ Back headers), `OverviewHeader` with `BackupButtons` and `AddTopicBar` |
| `tools/trackit/src/topic_list.rs` | `TopicListView`: loading / storage error / empty state and the `TopicCard`s |
| `tools/trackit/src/topic_card.rs` | `TopicCard`: one list row (log, rename, delete); `counts_summary` |
| `tools/trackit/src/topic_detail.rs` | `TopicDetail` (stats, list, export), `EventListItem`, `ManualAddSheet` |
| `tools/trackit/src/event_detail.rs` | `EventDetail`: `EventEditCard` (time, note), `LocationCard`, `DetailRow` |
| `tools/trackit/src/stats.rs` | `StatsCard`: per-day/week column chart (`StatsPeriod`), average interval |
| `tools/trackit/src/gestures.rs` | `swipe_back` handlers; pure `is_back_swipe` / `row_swipe` thresholds |
| `tools/trackit/src/toasts.rs` | `Toast`, `Toasts`, `ToastBar` |
| `tools/trackit/src/logging.rs` | `record_event` (atomic write, then GPS fix), `undo_logged_event`, `show_logged_toast` ("Logged in X · Undo") |
| `tools/trackit/src/import.rs` | `import_into_topic`, `import_backup`, pure `plan_import`, `ImportOutcome`, toast text; `other_topic_names` over the `TopicList` |
| `tools/trackit/src/db.rs` | IndexedDB via `rexie`: schema + store/index names, `set_db` / `get_db`, one function per read/write (`db::save_topic_header`, `db::delete_topic`, …) |
| `tools/trackit/src/model.rs` | *Pure.* `TopicHeader`, `EventRow`, `Bounds`, `Counts`, `event_row_counts`, `with_added_event`, `DAY_MS` |
| `tools/trackit/src/topics.rs` | *Pure.* Topic name rules (`same_name`, `validate_topic_name`, `index_of_name`), `other_names`, display order (`by_most_entries`, `sort_topics`) |
| `tools/trackit/src/stats_calc.rs` | *Pure.* `bucket_counts`, `average_interval_ms`, `format_interval` (the numbers behind `stats.rs`) |
| `tools/trackit/src/backup.rs` | Import/export formats: plain-text lines (`normalize_import_line`, `parse_import_line`, `format_topic_export`, `export_topic`) and the JSON backup (`BulkExport`, `bulk_export_json`, `parse_bulk_import`, `export_all`), `merge_new_events` |
| `tools/trackit/src/time.rs` | The clock and local calendar: `LocalParts` (pure formats), `iso_string`, `new_id`, `EventRow::now` / `::at`, `parse_local_datetime`, `time_boundaries`, `day_starts` / `week_starts`, `short_day_label` |
| `tools/trackit/src/geo.rs` | `GpsFix`, `get_gps`, `map_url` |
| `tools/trackit/src/files.rs` | `picked_file` + `read_text` (`Blob::text`) for file inputs, `download_text` (Blob + temporary `<a download>`) |
| `tools/trackit/src/text.rs` | `count_noun` |
| `tools/trackit/src/lib.rs` | Re-exports for the `trackitlib` rlib crate |
| `tools/tech-event-announce/src/app.rs` | `App` (form, one trimmed `Draft` memo), `TextField`, `OutputCard` (copy, share, mailto link, optional `(limit, count fn)` counter) |
| `tools/tech-event-announce/src/templates.rs` | *Pure.* The four texts (chat, e-mail subject / body, Mastodon) and `Settings` (`from_inputs`, `DEFAULT_TIME`, `DEFAULT_SIGNATURE`); the e-mail body wraps the chat text |
| `tools/tech-event-announce/src/date.rs` | German dates: `parse_de_date`, `format_de_date`, `weekday`, `date_warning`, `days_until_next_saturday`, `next_saturday_str` |
| `tools/tech-event-announce/src/mastodon.rs` | *Pure.* `grapheme_count`, `mastodon_char_count` (URLs count as `URL_WEIGHT` = 23), `MASTODON_LIMIT` |
| `tools/tech-event-announce/src/mailto.rs` | *Pure.* `mailto_url` (RFC 6068 percent-encoding) |
| `tools/tech-event-announce/src/browser.rs` | Clipboard (`write_clipboard`) and Web Share (`share_supported`, `share_text`) |
| `tools/_shared/storage.rs` | Shared by tech-event-announce and trachtenberg via `#[path = "../../_shared/storage.rs"] mod storage;`: fail-soft `localStorage` wrapper (`load` / `save`) and `persisted(key)`: a signal saved on every change |
| `tools/trachtenberg/src/app.rs` | `App`: header (back, title, EN/DE switch) and the current `Screen` |
| `tools/trachtenberg/src/state.rs` | `AppState` (Copy handle in context): screen, language, level, progress; `localStorage` keys; `random_problem`, `topic_name` |
| `tools/trachtenberg/src/home.rs` | Topic list with stats, mixed practice button, the method's basics |
| `tools/trachtenberg/src/topic_screen.rs` | Learn / Guided / Drill tabs of one topic |
| `tools/trachtenberg/src/learn.rs` | Lesson text and a worked example to step through |
| `tools/trachtenberg/src/guided.rs` | Untimed practice, each digit checked at once |
| `tools/trachtenberg/src/drill.rs` | Ten timed problems for one topic or mixed (`topic: None`) |
| `tools/trachtenberg/src/work.rs` | `ProblemView` (digits with highlights), `StepSum` (one step spelled out), `LevelPicker` |
| `tools/trachtenberg/src/keypad.rs` | On-screen keypad plus the physical keyboard while it is shown |
| `tools/trachtenberg/src/rules.rs` | *Pure.* The ten rules as data (`RULES`, in learning order) and `Topic` |
| `tools/trachtenberg/src/steps.rs` | *Pure.* `rule_steps` / `units_tens_steps`: every answer digit with its `Term`s, total, carry and `Mark`s |
| `tools/trachtenberg/src/answer.rs` | *Pure.* `Entry`: right-to-left input, `first_wrong_step` |
| `tools/trachtenberg/src/problems.rs` | *Pure.* `Problem`, levels, seeded `Rng`, `pick_topic` (weak topics more often) |
| `tools/trachtenberg/src/progress.rs` | *Pure.* `Progress` / `TopicStats` (last 20 answers, streaks, `mastered`), JSON with a version |
| `tools/trachtenberg/src/i18n.rs` | *Pure.* `Lang`, `Texts` (one static per language), the lessons |
| `tools/index.html` | Static landing page at `/tools/` linking all tools (no build step; copied into the Pages artifact by `deploy.yml`) |
| `tools/_shared/service-worker.js` | The one service worker, copied into each tool's dist; cache prefix derived from its scope |
| `tools/_shared/base.css` | Shared reset, colour tokens (light/dark), header bar, scrollbar; loaded before each tool's `style/main.css` |
| `tools/_shared/register-sw.js` | SW registration snippet, inlined into each `index.html` by Trunk |
| `tools/_shared/csp.py` | Trunk `post_build` hook (release only): Content-Security-Policy meta with the page's inline-script hashes; `--landing` prints the landing page's meta |

## Key dependencies

| Crate | Version | Role |
|-------|---------|------|
| `leptos` | 0.8.23 (CSR) | Reactive UI framework (0.9 is still a release candidate — stay on 0.8) |
| `rexie` | 0.6.2 | IndexedDB async wrapper |
| `serde-wasm-bindgen` | 0.6 | `EventRow` / `TopicHeader` ↔ `JsValue` for IndexedDB records (trackit) |
| `serde` / `serde_json` | 1.0.229 / 1.0.154 | Serialisation |
| `wasm-bindgen` / `js-sys` / `web-sys` | 0.2.130 / 0.3.107 / 0.3.107 | WASM ↔ JS bridge |
| `wasm-bindgen-futures` | 0.4 | Await JS Promises from async Rust (used for Geolocation) |
| `futures` | 0.3 | `join_all` to issue many IDB requests in one transaction without awaiting each (trackit) |
| `unicode-segmentation` | 1 | Grapheme counting (tech-event-announce) |

Dependencies used by more than one tool (leptos, serde, serde_json, wasm-bindgen, js-sys, web-sys, wasm-bindgen-futures,
console_error_panic_hook, wasm-bindgen-test) are declared once in the root `[workspace.dependencies]`;
the crates use `x = { workspace = true }` (web-sys adds each crate's own `features`).

Upgrade everything with `cargo upgrade` (cargo-edit; skips pre-releases) followed by
`cargo update`, then run fmt / clippy / native + WASM tests. GitHub Actions and crates are
also bumped weekly by Dependabot (`.github/dependabot.yml`).

Tooling versions (installed by the SessionStart hook in web sessions): trunk 0.22.2,
wasm-pack 0.15.1, ast-grep 0.45, fd 9, ripgrep 14, sem 0.25, weave 0.5.

trunk and wasm-pack are **pinned** in one place: `TRUNK_VERSION` / `WASM_PACK_VERSION` in
`scripts/install-wasm-tools.sh`, which downloads the release tarballs (idempotent; skips a tool that
already reports the pinned version). `ci.yml`, `deploy.yml` and the SessionStart hook all call it.
Dependabot cannot see these pins; bump them by hand.

Dependabot groups minor/patch updates into one weekly PR per ecosystem (cargo, actions); majors
come as separate PRs.

Rust edition: **2024**.

## Architecture

Each tool is a single-page PWA built with **Leptos** (CSR/WASM) and **Trunk**, a separate crate
under `tools/<name>/` (entry point `src/main.rs`, root component in `src/app.rs`). **trackit** keeps its data
in IndexedDB (`db.rs`) with its records and counting rules in the pure modules `model.rs` / `topics.rs` /
`stats_calc.rs` / `backup.rs`; **tech-event-announce** is stateless apart from a
`localStorage` draft and pure text templates (`templates.rs`); **trachtenberg** keeps its
progress in `localStorage`. They share only `tools/_shared/` (service worker, base CSS, SW
registration, `storage.rs`). The sections below
describe trackit unless they say otherwise.

### Data layer

Persistence is **IndexedDB** via `rexie`, accessed through a private thread-local handle that
startup fills with `db::set_db` and everything else reads with `db::get_db`:

```
thread_local! { static DB: RefCell<Option<Rc<Rexie>>> }
```

Each `db::` function opens its own transaction from a few building blocks (`store_tx`, `put`,
`decode_all`, `topic_key`, `commit`; store and index names are constants) and reports failure as
`None` / `false` / an empty list. The records themselves (`TopicHeader`, `EventRow`) live in
`model.rs`, which has no browser dependencies.

Two IDB stores:
- `topics` — keyed by `id`, holds `TopicHeader` (name + pre-computed counts)
- `events` — keyed by `id`, holds `EventRow`; indexes `by_topic` (`topic_id`) and
  `by_topic_time` (compound `[topic_id, timestamp_ms]`)

Schema version is `DB_VERSION` (2; `by_topic_time` was added in 2). Rexie's builder creates newly
declared indexes on an existing store during the upgrade, so existing data is indexed
automatically.

Topics are ordered by `count_total`, highest first, ties by name (`topics::by_most_entries`); there is no manual order. Records written by older versions still carry a `position` field, which is ignored. Ids come from `crypto.randomUUID()` (fallback: timestamp + random outside secure contexts).

Counts (today / week / month / total) are stored **denormalized** in `TopicHeader` and recomputed whenever events are added, deleted, or imported. `time_boundaries()` returns a `Bounds` struct, `event_row_counts()` a `Counts` struct; a single new event is applied with `with_added_event()`. Recounting does not load events: `db::count_topic_events` runs `index.count` key ranges on `by_topic_time` (and `by_topic` for the total) for any number of topics in one readonly transaction, with the same half-open bounds as `Counts::of_event`; `db::refresh_topic_counts` (one topic) uses it too and only writes the header if the counts changed.

Deleting a topic (`db::delete_topic`) fetches only the primary keys of its events (`get_all_keys` on `by_topic`) and issues all deletes plus the header delete in one transaction (`join_all`). Imports serialise all rows first and `join_all` the puts; they stay bound by IndexedDB's own write speed (~18 s for 40 000 events in headless Chromium).

Topic adds, renames and deletes and event deletes update the UI first (optimistic); if the write then fails, `Toasts::unless_saved` shows a toast ("Rename not saved", "Topic not deleted – reload to see it again", …). Nothing is rolled back. An import whose header cannot be stored reports "Import failed".

Logging an event (`record_event` in `logging.rs`) writes the event and the bumped header in one transaction, then attaches a GPS fix in the background via `db::enrich_gps`: it reads the *stored* row and sets only the GPS fields (so a note typed meanwhile is kept), and writes nothing if the event was deleted while waiting.

`EventRow.note` (`#[serde(default)]`) is an optional free-text note. Note and time edits in the event detail screen go through `db::update_event` (writes only if the event still exists); a time edit then recomputes the topic's counts with `db::refresh_topic_counts`.

### Statistics (topic detail)

`StatsCard` shows a column chart of events per day (last 30 days) or per Monday-based week (last 12 weeks), plus the average interval between all of the topic's events. Bucket boundaries are local midnights built from calendar dates (`day_starts` / `week_starts`, DST-safe); counting and the interval text are pure (`bucket_counts`, `average_interval_ms`, `format_interval`). Inline SVG, no chart dependency; bar colour `--chart-bar` (#4a90e2 / #5296e6 dark), checked with the dataviz palette validator. Tapping/hovering a column shows its date and count; the chart has an `aria-label` summary.

### Reactive model

Leptos signals are the only state. `provide_app_state()` (`context.rs`) creates every context value,
each a `Copy` newtype so lookups never confuse two signals of one type; components read them with
`ctx::<T>()`:
- `TopicList` = `RwSignal<Vec<RwSignal<TopicHeader>>>` — outer signal changes on add/remove, inner signals change when counts change (avoids full list re-renders). Its own order is arbitrary: `TopicListView` renders a `Memo` of `sorted_topics`, which tracks every header, so any changed total re-sorts the rows at once (keyed rows are moved, not rebuilt)
- `Editing(RwSignal<bool>)`: the overview's edit mode
- `Nav { show_detail, topic_id, show_event, event }`: which screens are pushed and what they show; `open_topic` / `open_event` / `back_from_*` set each pair together
- `PendingDelete(Armed)`: topic whose "−" was tapped and now shows the red "Delete" confirm button; cleared when edit mode ends. Edit mode is also left automatically when the last topic is deleted. `Armed` (one revealed row id) also holds the swiped event in `TopicDetail`.
- `AppOwner`: the `App`'s `Owner`, for creating topic signals from handlers
- `Toasts` (Copy handle: `RwSignal<Option<Toast>>` + generation counter) in context; `<ToastBar/>` renders it in an `aria-live` region and hides it after 4 s. `Toast.undo` is an `Arc<dyn Fn>`, deliberately not a Leptos `Callback` (see Gotchas). Used for "Logged in X · Undo" and import summaries.
- Per-`TopicCard` local state: `renaming: RwSignal<Option<String>>` (inline rename draft in edit mode)
- `App` keeps `ready: RwSignal<bool>` and `error: RwSignal<Option<String>>` locally (set by `startup::boot`); `open_db()` returns `Result` and a failure renders a "Storage unavailable" message
- Topic signals are created only via `AppOwner::topic_signal(h)` (`new_topic_signal`) so they are owned by `App` (see Gotchas)
- `DetailEvents { page, all }` in context: the events of the topic open in the detail screen (`all` = every event newest first, feeds the chart; `page` = visible prefix). Shared with the event detail screen so edits and GPS fixes show up in the list (`insert` / `replace` / `remove` / `show_enriched` keep it sorted).
- `StatsCard` local state: `period` (30 days / 12 weeks) and the selected column

IDB calls always happen inside `spawn_local` (async on the WASM event loop).

Startup shows the stored headers as soon as they are loaded, then calls `refresh_all_topic_counts` (index counts for all topics in one transaction; only changed signals are updated and only changed headers saved, in one transaction). A `visibilitychange` listener registered on `document` (`startup::install_foreground_refresh`) runs the same recount every time the page returns to the foreground (`!document.hidden`), so the rolling 7-day count is never stale. The `Closure` is intentionally leaked (`.forget()`) because the `App` component lives for the entire page lifetime.

### Import / export format

Files are read with `files::picked_file` + `read_text` (`Blob::text`) and offered with `files::download_text`.

**Per-topic (plain-text):** one timestamp per line: `YYYY-MM-DD HH:MM:SS.mmm000`. Import parses via `js_sys::Date`; export triggers a browser download via a `Blob` URL. Accessible via the `↑` / export button inside the topic detail screen.

**Bulk (JSON):** a single `trackit-YYYY-MM-DD.json` file containing all topics and all their events. Structure: `{ version: 1, topics: [{ id, name, events: [...EventRow] }] }`, topics in display order (most entries first). Counts are excluded (recomputed on import). Accessible via the `⬇` (export) and `⬆` (import) buttons in the main header. A file with any other `version` is rejected.

The formats are in `backup.rs`. Both imports go through `import_into_topic` (`import.rs`; a backup loops over its topics in `import_backup`): match the topic by name ignoring case and surrounding whitespace (`topics::same_name`, the rule topic names are validated with) or create it, then `plan_import` dedups by `timestamp` via `merge_new_events` (also within the file), gives new rows fresh ids and computes the counts; the rows are written in **one** transaction (`db::add_events_bulk`). The bulk export reads everything in one transaction (`db::load_all_topics_with_events`). A toast reports the result ("Imported 120 events into Running (15 duplicates skipped)", or "Not a trackit backup").

### URL actions (Apple Shortcuts / deep links)

The app reads the `?add=<topic-name>` query parameter **once on startup** (synchronously, before entering the async IDB block). If the named topic exists, a timestamped event (no GPS) is added to it; then `history.replaceState` strips the param so a page reload does not re-fire the action.

Use with Apple Shortcuts via the **"Open URLs"** action:
```
https://<host>/tools/trackit/?add=Running
https://<host>/tools/trackit/?add=Morning%20Run   ← spaces as %20
```
On iOS 16.4+ the PWA opens as a standalone app; the event is recorded immediately and the updated count is visible in the topic list. On older iOS versions the URL opens in Safari instead.

The parsing helper `parse_add_param_raw` is pure Rust (no WASM APIs) and is covered by native unit tests.

### tech-event-announce

Single form (date, topic, description) → four output cards (Chat, E-Mail-Betreff, E-Mail-Text, Mastodon), each with "Kopieren"; E-Mail-Text adds a `mailto:` link, Chat/Mastodon add "Teilen" when `navigator.share` exists. The date shows a hint when it is invalid or not a Saturday (it is never blocked).

`localStorage` keys (each a `storage::persisted` signal): `tea.topic`, `tea.descr` (draft, cleared by "Leeren"), `tea.time`, `tea.signature` (the "Einstellungen" section; `Settings::from_inputs` falls back to "14 Uhr" / "sportfloh" for an empty field). The date is not stored; it defaults to the next Saturday.

### trachtenberg

Teaches the Trachtenberg method of multiplication: rules for × 2–9, 11, 12 and the units-and-tens
method for any two numbers. Each topic has three tabs: Learn, Guided, Drill; "Mixed practice" drills
the topics practised so far (unlocked from two).

- **One engine:** the rules are rows of data in `rules.rs`; `steps.rs` turns a problem into `Step`s.
  Lessons, guided checks and drill feedback all render those steps, so a text can disagree with the
  engine but the numbers cannot. Digits and steps are indexed from the right (0 = last digit).
- **Texts:** English and German in `i18n.rs`; a new text is a new `Texts` field and must be filled in
  both statics to compile. Until a language is chosen the browser's is used. The manifest is English.
- **Progress:** only drill answers count. `localStorage` keys: `trachtenberg.progress` (JSON, see
  `progress.rs::VERSION`), `trachtenberg.lang`, `trachtenberg.digits` (level 0–3).
- **Keypad position:** always at the bottom edge of the screen (`position: sticky` + `margin-top: auto`);
  longer content scrolls beneath it. Its size comes from the `--key-*` tokens, which also keep
  `.status` clear of it when `guided.rs` scrolls a step into view. Below 500 px height it has two rows.
- **Keyboard:** `Keypad` listens on `window` while mounted and takes the focus, so Enter means OK;
  Enter on a focused control outside the keypad presses that control instead.

### PWA

Each tool's `index.html` → `manifest.json` + `public/icon.svg` (per tool) and
`../_shared/service-worker.js` (`copy-file` directives), `../_shared/base.css` + `style/main.css`
(`rel="css"`, hashed) and `../_shared/register-sw.js` (`rel="inline"`).

The tools do not zoom: the viewport meta has `maximum-scale=1.0, user-scalable=no` (Android), and
`base.css` sets `touch-action: pan-x pan-y` on `html` because iOS Safari ignores those flags for pinch
zoom. Keep text fields at 16px (`1rem`) or more, or iOS zooms in when they get the focus. The landing
page stays zoomable.

Service worker (`tools/_shared/service-worker.js`), cache `<tool>-v4`:
- **navigation**: network-first, cached page as offline fallback (query string ignored, so
  `?add=` links work offline);
- **hashed Trunk assets** (`name-<1–16 hex>.js / _bg.wasm / .css`; Trunk does not zero-pad the hash, and since 0.22
  the `.js` and `_bg.wasm` of one build carry different hashes): cache-first;
- **other files** (manifest, icon): stale-while-revalidate;
- every cache write goes through `putInCache`, under `event.waitUntil`, so the worker stays alive
  until it is stored (also for the background refresh);
- after a fresh `index.html` arrives, cached hashed assets it no longer references are pruned;
- `activate` deletes only the tool's older caches (and trackit's legacy `event-tracker-*`).

`theme-color` (index.html) and the manifest's `theme_color` are the header colour `#1c1c1e` (dark in
both schemes); the manifest's `background_color` is the light page background `#f2f2f7`.

Bump the `v4` in `CACHE_NAME` only when the caching scheme itself changes; new builds are
handled by the hash-based pruning.

### Content-Security-Policy

GitHub Pages cannot send headers, so the policy is a `<meta http-equiv>` (first child of
`<head>`). Release builds get it from the Trunk `post_build` hook `tools/_shared/csp.py`
(`[[hooks]]` in each `Trunk.toml`; debug builds / `trunk serve` are skipped because of the
live-reload script):

```
default-src 'self'; script-src 'self' 'sha256-<bootstrap>' 'sha256-<register-sw>' 'wasm-unsafe-eval';
style-src 'self'; img-src 'self'; connect-src 'self'; worker-src 'self'; manifest-src 'self';
object-src 'none'; base-uri 'self'; form-action 'self'
```

The two inline scripts are Trunk's module bootstrap (its text contains the hashed file names,
so its hash changes every build) and the inlined `register-sw.js`; the hook fails the build if it
finds any other number. No inline `style="…"` attributes or `<style>` blocks are allowed in the
tools: put styles in CSS files. The landing page `tools/index.html` carries a hand-written
policy with the hash of its `<style>` block; after editing that block, replace the meta with the
output of `python3 tools/_shared/csp.py --landing tools/index.html` (a CI test enforces it).
`frame-ancestors` cannot be set from a meta tag.

## Git workflow

- **`main`** is the default and protected branch. All deployments to GitHub
  Pages happen automatically when a commit lands on `main` via a merged PR.
- **Never push directly to `main`.** All work happens on a short-lived
  `claude/<feature>-<session-id>` branch, then merges via a pull request.
- Branch names must start with `claude/` — the git proxy enforces this.

```
main  ←── PR merge ←── claude/<feature>-<session-id>
  │
  └── triggers deploy.yml → GitHub Pages
```

## Self-Maintenance Rule

After every major change, update this file to reflect the current state. Specifically:

- **New module** — add a row to the "Source modules" table
- **New dependency** — add a row to the "Key dependencies" table
- **Architectural shift** — update the Architecture section
- **New IDB store or index** — update the Data layer section
- **New context value or signal type** — update the Reactive model section
- **Build / tooling change** — update the Commands section and dependency versions
- **Tests added or removed** — update the Tests section (count, how to run, what is covered)
- **Gotchas discovered** — add a "Gotchas & Pitfalls" section if one does not exist
- **New feature** — write the failing test first (red), then implement (green), then update the coverage table in the Tests section

Keep this file as the single source of truth for AI sessions working on this project.

## Code search tools

Use syntax-aware and fast search tools; never `find` or `grep -r`.

| Need | Tool | Example |
|------|------|---------|
| Match code **shape** (calls, fns, impls, attributes) | `ast-grep` | `ast-grep -p 'spawn_local($$$)' -l rust tools/` |
| List functions returning something | `ast-grep` | `ast-grep -p 'fn $NAME($$$) -> $RET { $$$ }' -l rust tools/` |
| Find attributes (e.g. all WASM tests) | `ast-grep` | `ast-grep -p '#[wasm_bindgen_test]' -l rust tools/` |
| Items following an attribute (inline rule) | `ast-grep` | `ast-grep scan --inline-rules '{id: t, language: rust, rule: {kind: function_item, follows: {pattern: "#[wasm_bindgen_test]"}}}' tools/` |
| Structural rewrite (preview, then `-U` to apply) | `ast-grep` | `ast-grep -p 'old_fn($A)' -r 'new_fn($A)' -l rust tools/` |
| Plain text / identifiers / comments / non-code files | `rg` | `rg -n 'TopicHeader' tools/`, `rg -t rust 'today_start'` |
| Find files by name or extension | `fd` | `fd -e rs . tools/`, `fd Cargo.toml` |

Rules:
- Prefer `ast-grep` over `rg` whenever the query is about code structure — it ignores
  matches in strings/comments and handles multi-line constructs.
- Use `rg` for free text, config files (TOML, JSON, HTML, CSS) and quick identifier lookups.
- Use `fd` instead of `find`; it respects `.gitignore` (so `target/` and `dist/` are skipped).
- Always call ast-grep as `ast-grep`, not `sg` — on Debian/Ubuntu `/usr/bin/sg` is shadow-utils.
- A pattern must parse as a single AST node: `#[attr] fn f() {}` fails because Rust attributes are
  sibling nodes — use `follows`/`precedes` in an inline rule instead (see table).
- Debian's `fd` package installs the binary as `fdfind`; the hook symlinks it to `fd`.
- In Claude Code on the web, `.claude/hooks/session-start.sh` (SessionStart hook) installs
  any of these that are missing. Locally, install via `cargo install ast-grep fd-find ripgrep`
  or your package manager.

## Gotchas & Pitfalls

- **chromedriver version mismatch** — the cloud image puts a chromedriver from npm in
  `/opt/node22/bin` that targets a newer Chrome than the preinstalled Playwright Chromium,
  and no `google-chrome` is on `PATH`. `wasm-pack test --chrome` then fails with
  "cannot find Chrome binary" / "only supports Chrome version N". The SessionStart hook
  fixes both via `/opt/claude-tools/bin`; if `PATH` is missing that dir, pass
  `--chromedriver /opt/claude-tools/bin/chromedriver`.
- **Partial lockfile updates can break the leptos build.** `server_fn_macro` 0.8.12 moved to
  `syn` 3 in a patch release, but `server_fn_macro_default` 0.8.5 (pulled in by `server_fn`)
  still uses `syn` 2 and only asks for `server_fn_macro ^0.8`. A lockfile with the new
  `server_fn_macro` and the old `_default` fails with `E0277 syn::path::Path: ParseQuote is not
  satisfied` in `server_fn_macro_default`. Dependabot's grouped PRs only touch the crates they name,
  so they can produce exactly that lockfile; fix with `cargo update -p server_fn_macro_default`
  (≥ 0.8.6) or a full `cargo update`.
- **Playwright Chromium path** — newer images unpack it to `chromium-*/chrome-linux64/chrome`
  (older: `chrome-linux/`); the SessionStart hook globs both.
- **trunk via cargo-binstall** falls back to a source build that fails to compile
  `lightningcss`; `scripts/install-wasm-tools.sh` downloads the release tarballs instead.
- **Signals created in event handlers die with the handler's view scope.** A `RwSignal` created
  inside e.g. a `<Show>`-wrapped form's submit handler is owned by that scope and disposed when the
  `<Show>` hides; the next access panics (`unreachable` in release builds). Create long-lived
  signals under the `App` owner (`new_topic_signal`).
- **`<For>` children don't re-run when a row with the same key changes.** Closures inside them must
  look up current data (by id) at call time rather than capture the row.
- **Renaming a topic breaks its `?add=<name>` shortcuts** — they match by name. The rename toast
  says so.
- **Playwright `click()` can scroll `.app` sideways.** `.app` is `overflow: hidden` with the
  detail screens parked off-screen to the right; Playwright's scroll-into-view sometimes sets
  `.app.scrollLeft`, dragging those screens into view. Real taps/keys don't. In e2e scripts
  submit forms with Enter (or reset `scrollLeft`) instead of clicking.
- **`datetime-local` drops `:00` seconds from its value** ("…T09:30" instead of "…T09:30:00"),
  so compare parsed instants, not strings. Playwright's `fill()` rejects values with seconds;
  set `.value` and dispatch `input` in e2e scripts instead.
- **Service-worker caches are per origin**, shared by all tools on GitHub Pages. The shared SW
  derives its prefix from its scope (`/tools/trackit/` → `trackit-`) and only ever deletes caches
  with that prefix.
- **Screenshot comparisons need a frozen clock and blocked service workers** (Playwright
  `serviceWorkers: 'block'`, a fixed `Date`), and a short wait after filling forms: buttons
  have 150 ms colour transitions.
- **Bumping the IndexedDB version** (`DB_VERSION`) is one-way: a browser that has opened the new
  version can no longer open the page with an older build (open fails → "Storage unavailable"),
  so never roll back a deploy that bumped it. New indexes on existing stores are created by
  rexie's builder automatically; data migrations would need custom upgrade code.
- **CSP blocks inline styles and scripts.** Leptos `style="…"` attributes, `<style>` blocks or
  injected inline scripts fail silently in release builds (a `securitypolicyviolation` event).
  Playwright's `page.evaluate` is *not* subject to CSP (it runs via DevTools), so test CSP from
  a real page script. Rewriting a built `index.html` (e.g. faking a new build) changes the
  bootstrap script's hash: re-run `csp.py` afterwards.
- **Full disk in web sessions**: failed `cargo install` source builds (sem/weave) leave ~1 GB
  `/tmp/cargo-install*` directories behind; delete them when space runs out.
- **`weave setup`** rewrites `.gitattributes` with its full pattern list; only run it when
  deliberately upgrading weave. The hook only sets the driver in `.git/config`.

## sem

Semantic version control — understands code at the entity level (functions, structs, modules) via tree-sitter. MCP server is registered in `.claude/settings.json` so Claude Code can call it directly as a tool.

Key commands:
- `sem diff` / `sem diff HEAD~1` — entity-level diff with rename detection (replaces `git diff` output)
- `sem entities <file>` — list all extractable entities in a file
- `sem impact <entity>` — show cross-file dependency graph for an entity
- `sem blame <file>` — who last modified each function/struct
- `sem context <entity>` — token-budgeted context (entity + its dependencies + dependents) for LLM prompts
- `sem log <entity>` — how a single entity evolved through git history

`sem setup` (already run) wires sem as the default `git diff` driver and installs a pre-commit hook that shows the entity-level blast radius of staged changes.

## weave

Semantic merge driver — resolves merge conflicts at the entity level instead of by line numbers. Configured as the Git merge driver via `.gitattributes` (94 language patterns, already committed).

- `weave setup` — (already done) registers `weave-driver` in `.git/config` and populates `.gitattributes`
- `weave preview <branch>` — dry-run: shows which files weave would auto-resolve vs. those with real conflicts
- Falls back to standard line-level merging for unsupported formats or large files automatically
