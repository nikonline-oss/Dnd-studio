# 0008. Соглашения `dnd-db`

- Статус: Принято. Дополнено 2026-10-21 (покрытие запросов, append-only со ссылками).
- Дата: 2026-10-21

## Контекст

ADR-0002 выбрал SQLite. Нужно зафиксировать, как именно пишем схему и запросы, чтобы клиент и сервер
не разошлись и CI не зависел от живой БД.

## Решение

- **Только runtime-запросы sqlx** (`query`, `query_as`, `query_scalar`); макросы `query!` не используем —
  не нужен `DATABASE_URL` и `.sqlx`-кэш в CI. Корректность SQL покрывают интеграционные тесты, форму
  схемы — insta-снапшот `sqlite_schema`.
- Миграции встраиваются `sqlx::migrate!`: `migrations/campaign` (файл кампании = файл сессии) и
  `migrations/server` (`server.sqlite`). Только вперёд. Файл от более новой версии приложения →
  `DbError::SchemaTooNew`.
- Таблицы `STRICT`; id — UUID-строки; время — unix-мс; булевы — `INTEGER 0/1` с `CHECK`; JSON — `TEXT`
  с `CHECK (json_valid(...))`; enum-значения — snake_case-имена из `dnd-protocol` (общий serde-кодек).
- У изменяемых сущностей `version INTEGER NOT NULL DEFAULT 1`. В `installed_plugins` колонка `version` —
  semver плагина (§6), версия строки — `row_version`.
- `chat_messages`, `dice_rolls`, `event_log`, `audit_log` — append-only, защищены триггерами.
- Метаданные кампании — ключи `campaign_meta`: `campaign.name`, `campaign.description`,
  `campaign.version`, `campaign.token_inspector` (только когда политика отличается от базовой,
  ADR-0061), `campaign.item_states` (только когда набор состояний отличается от встроенного,
  ADR-0062), `campaign.visibility` (только когда переключатели отличаются от умолчаний схемы,
  ADR-0063), `local.user_id`.
- Проекция: `event_log` (строка на событие) и таблицы обновляются в одной транзакции.
- Открытие: `PRAGMA quick_check` (read-only соединение) → бэкап, если есть неприменённые миграции →
  миграции. Бэкапы — `VACUUM INTO` в `<имя>.backups/backup-<unix_ms>-<причина>.sqlite`, хранится 5.
  Восстановление переименовывает повреждённый файл в `*.corrupt` (для диагностики), не удаляет.

## Последствия

- Опечатка в SQL ловится тестами, а не компилятором.
- Время передаётся в `dnd-db` параметром (`now_ms`), чтобы тесты были детерминированными.

## Рассмотренные альтернативы

- `query!` с офлайн-кэшем: проверка на этапе компиляции, но лишний артефакт в репозитории и
  обязательная перегенерация при каждом изменении схемы.

## Дополнение (2026-10-21): покрытие запросов и append-only со ссылками

- **Каждый runtime-запрос покрыт тестом на реальной SQLite** (файл во временной папке или
  `:memory:`). Тест `query_inventory_matches_adr_0008` (`crates/dnd-db/tests/queries.rs`) считает
  вхождения `sqlx::query` во всех исходниках `src/`, включая вложенные модули: добавили запрос
  без теста и без строки ниже — CI падает. Общие операции `campaign/store/json.rs` считаются
  по конкретным вызовам `load` и `upsert_versioned` с SQL, а не по двум местам исполнения.
- `build.rs` в `dnd-db` пересобирает крейт при изменении `migrations/`: `sqlx::migrate!` встраивает
  миграции при компиляции, а cargo сам эту папку не отслеживает.
- Append-only таблицы со ссылкой `ON DELETE SET NULL` (`chat_messages.sender_user_id`,
  `dice_rolls.user_id`, `audit_log.session_id`): триггер запрета `UPDATE` пропускает ровно одно
  изменение — обнуление этой ссылки при удалении родителя; любые другие правки запрещены
  (миграции campaign 0002 и server 0002). До исправления удалить пользователя с историей чата
  или сессию с аудитом было невозможно — нашёл тест `server_db_opens_migrates_and_enforces_constraints`.

| Запрос                                                               | Где                                          | Тест                                                                                                                         |
| -------------------------------------------------------------------- | -------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `INSERT pending_ops`                                                 | `insert_pending`                             | `queries.rs::offline_intents_are_ordered_and_conflicts_can_be_rebased_or_discarded`                                          |
| `SELECT pending_ops ORDER BY id`                                     | `pending_ops`                                | `queries.rs::offline_intents_are_ordered_and_conflicts_can_be_rebased_or_discarded`                                          |
| `UPDATE pending_ops status/conflict`                                 | `mark_pending_conflict`                      | `queries.rs::offline_intents_are_ordered_and_conflicts_can_be_rebased_or_discarded`                                          |
| `UPDATE pending_ops intent/base_version`                             | `rebase_pending_op`                          | `queries.rs::offline_intents_are_ordered_and_conflicts_can_be_rebased_or_discarded`                                          |
| `DELETE pending_ops`                                                 | `delete_pending_op`                          | `queries.rs::offline_intents_are_ordered_and_conflicts_can_be_rebased_or_discarded`                                          |
| `SELECT intent_receipt WHERE intent_id`                              | `accepted_intent`                            | `intent_receipts.rs::a_no_op_receipt_is_remembered_after_a_reopen`                                                           |
| `SELECT event_log WHERE intent_id` (fallback)                        | `accepted_intent`                            | `engine.rs::a_durable_retry_after_the_cache_expires_never_rewinds_a_token`                                                   |
| `INSERT intent_receipt`                                              | `insert_receipt`                             | `intent_receipts.rs::an_empty_batch_records_a_receipt_and_keeps_the_sequence`                                                |
| `SELECT intent_receipt ORDER BY at_ms`                               | `recent_intents`                             | `intent_receipts.rs::the_window_is_ordered_by_arrival_so_fresh_no_ops_are_not_dropped`                                       |
| `INSERT state_checkpoint`                                            | `save_state_checkpoint`                      | `state_checkpoints.rs::a_new_campaign_starts_with_a_genesis_checkpoint_that_matches_its_state`                               |
| `DELETE state_checkpoint` (retention)                                | `save_state_checkpoint`                      | `state_checkpoints.rs::retention_keeps_the_newest_bases_and_never_rewrites`                                                  |
| `SELECT state_checkpoint ORDER BY seq DESC LIMIT 1`                  | `latest_state_checkpoint`                    | `state_checkpoints.rs::a_checkpoint_that_does_not_belong_to_the_journal_is_dropped`                                          |
| `SELECT state_checkpoint WHERE seq <= ?`                             | `state_checkpoint_at`                        | `state_checkpoints.rs::retention_keeps_the_newest_bases_and_never_rewrites`                                                  |
| `SELECT event FROM event_log ORDER BY seq`                           | `journal_chain`                              | `state_checkpoints.rs::replay_from_the_checkpoint_matches_the_live_projection`                                               |
| `SELECT event FROM event_log WHERE seq <= ?`                         | `journal_chain_at`                           | `state_checkpoints.rs::the_cadence_writes_a_checkpoint_after_the_committed_batch`                                            |
| `DELETE FROM <rebuilt table>` (×21)                                  | `rebuild_projection`                         | `projection_rebuild.rs::rebuilding_reproduces_the_incremental_projection`                                                    |
| `SELECT seq, batch_seq, event, created_at FROM event_log`            | `rebuild_projection`                         | `projection_rebuild.rs::a_voided_sequence_disappears_from_the_tables_but_stays_in_the_journal`                               |
| `SELECT event FROM event_log` (voided set)                           | `voided_sequences`                           | `void.rs::a_gm_undoes_the_last_batch_and_the_tables_follow`                                                                  |
| `SELECT seq, event … DESC LIMIT 64` (boundary)                       | `last_scene_end`                             | `void.rs::closing_a_scene_emits_only_the_boundary`                                                                           |
| `SELECT COUNT(*) FROM event_log WHERE seq BETWEEN`                   | `batch_exists`                               | `void.rs::a_missing_target_and_a_crossed_scene_boundary_are_refused`                                                         |
| `SELECT seq, event FROM event_log WHERE seq >` (dependents)          | `has_surviving_dependents`                   | `void.rs::a_batch_with_surviving_dependents_cannot_be_undone`                                                                |
| `SELECT event FROM event_log WHERE seq BETWEEN` (boundaries)         | `range_contains_scene_end`                   | `void.rs::a_missing_target_and_a_crossed_scene_boundary_are_refused`                                                         |
| `DELETE FROM state_checkpoint WHERE seq >=`                          | `prune_checkpoints_from`                     | `void.rs::the_checkpoint_over_the_undone_facts_is_dropped`                                                                   |
| `UPDATE pending_ops SET projected`                                   | `mark_projected`                             | desktop `remote.rs::host_join_and_play_through_the_server`, `backup.rs` migration test                                       |
| `PRAGMA quick_check`                                                 | `connect::quick_check`                       | `backup.rs`: corrupted / non-database file                                                                                   |
| `sqlite_schema` EXISTS `_sqlx_migrations`                            | `has_pending_migrations`                     | `schema.rs::campaign_schema`, `backup.rs::pending_migrations_trigger_a_backup`                                               |
| `SELECT version FROM _sqlx_migrations`                               | `has_pending_migrations`                     | `backup.rs::campaign_from_previous_schema_is_backed_up_and_upgraded`                                                         |
| `VACUUM INTO ?`                                                      | `backup::vacuum_into`                        | `backup.rs::backups_are_rotated`, `archive.rs::export_and_import_round_trip`                                                 |
| `INSERT INTO users`                                                  | `CampaignDb::create`                         | `projection.rs::create_and_reopen_keeps_meta_and_local_user`                                                                 |
| `PRAGMA wal_checkpoint(TRUNCATE)`                                    | `CampaignDb::checkpoint`                     | `queries.rs::checkpoint_empties_the_wal`                                                                                     |
| `SELECT … FROM users WHERE id`                                       | `local_user`                                 | `projection.rs::create_and_reopen_keeps_meta_and_local_user`                                                                 |
| `SELECT COALESCE(MAX(seq), 0)`                                       | `last_seq`                                   | `queries.rs::every_event_kind_is_projected`, projection proptest                                                             |
| `SELECT intent_id, MAX(seq) … GROUP BY`                              | (removed: receipts, ADR-0070)                | —                                                                                                                            |
| `SELECT * FROM maps` / `tokens`                                      | `load_state`                                 | `queries.rs::every_event_kind_is_projected`, projection proptest                                                             |
| `SELECT … FROM characters`                                           | `load_state`                                 | `projection.rs::character_owners_are_loaded`                                                                                 |
| `SELECT … FROM users`                                                | `load_state`                                 | `queries.rs::characters_and_users_are_projected_and_loaded`                                                                  |
| `INSERT … ON CONFLICT` `characters`                                  | `upsert_character`                           | `queries.rs::characters_and_users_are_projected_and_loaded` (insert и update)                                                |
| `DELETE FROM characters`                                             | `project_event`                              | `queries.rs::characters_and_users_are_projected_and_loaded` (delete, reload)                                                 |
| `SELECT … FROM journal_entries`                                      | `load_state`                                 | `queries.rs::journal_entries_are_projected_and_loaded`                                                                       |
| `INSERT … ON CONFLICT` `journal_entries`                             | `upsert_journal_entry`                       | `queries.rs::journal_entries_are_projected_and_loaded` (`created_at` не меняется)                                            |
| `DELETE FROM journal_entries`                                        | `project_event`                              | `queries.rs::journal_entries_are_projected_and_loaded`                                                                       |
| `INSERT INTO chat_messages`                                          | `insert_chat_message`                        | `queries.rs::chat_messages_and_rolls_are_stored_and_paged`                                                                   |
| `INSERT INTO dice_rolls`                                             | `insert_chat_message`                        | `queries.rs::chat_messages_and_rolls_are_stored_and_paged`                                                                   |
| `SELECT … chat_messages JOIN dice_rolls`                             | `read_chat_history`                          | `queries.rs::history_filters_before_limit_for_every_role` (роли, страницы)                                                   |
| `WITH visible … dice_rolls JOIN chat_messages … GROUP BY`            | `roll_statistics`                            | `queries.rs::roll_statistics_*` (роли, история, имена, грани)                                                                |
| `INSERT INTO assets`                                                 | `insert_asset`                               | `queries.rs::assets_are_registered_and_loaded` (уникальность `type`+`usage`+`sha256`, ADR-0027)                              |
| `SELECT … FROM assets`                                               | `load_state`                                 | `queries.rs::assets_are_registered_and_loaded`                                                                               |
| `INSERT INTO event_log`                                              | `project`                                    | `queries.rs::every_event_kind_is_projected`, `project_is_atomic`                                                             |
| `DELETE FROM maps` (+ FK cascade)                                    | `project_event`                              | `queries.rs::every_event_kind_is_projected`                                                                                  |
| `UPDATE tokens SET x, y`                                             | `project_event`                              | `queries.rs::every_event_kind_is_projected` (включая неизвестный токен)                                                      |
| `DELETE FROM tokens`                                                 | `project_event`                              | `queries.rs::every_event_kind_is_projected`                                                                                  |
| `INSERT … ON CONFLICT` `campaign_meta`                               | `set_meta`                                   | `queries.rs::every_event_kind_is_projected`                                                                                  |
| `DELETE FROM campaign_meta`                                          | `write_campaign_meta` (ADR-0061, 0062, 0063) | `queries.rs::token_inspector_policy_is_projected_and_loaded`, `queries.rs::item_states_and_effects_are_projected_and_loaded` |
| `SELECT value FROM campaign_meta`                                    | `get_meta`                                   | `queries.rs::every_event_kind_is_projected`                                                                                  |
| `INSERT … ON CONFLICT` `maps`                                        | `upsert_map`                                 | `queries.rs::every_event_kind_is_projected` (insert и update)                                                                |
| `UPDATE maps SET fog = json_insert(…)`                               | `project_event`                              | `queries.rs::fog_is_appended_reset_and_loaded` (порядок, неизвестная карта)                                                  |
| `UPDATE maps SET fog = ?`                                            | `project_event`                              | `queries.rs::fog_is_appended_reset_and_loaded` (сброс; переименование не трогает)                                            |
| `INSERT … ON CONFLICT` `combats`                                     | `project_event`                              | `queries.rs::combats_and_combatants_are_projected_and_loaded` (один бой на карту)                                            |
| `DELETE FROM combats` (+ FK cascade)                                 | `project_event`                              | `queries.rs::combats_and_combatants_are_projected_and_loaded`                                                                |
| `INSERT … ON CONFLICT` `combatants`                                  | `project_event`                              | `queries.rs::combats_and_combatants_are_projected_and_loaded` (insert и update)                                              |
| `DELETE FROM combatants`                                             | `project_event`                              | `queries.rs::combats_and_combatants_are_projected_and_loaded`                                                                |
| `SELECT … FROM combats` / `combatants`                               | `load_state`                                 | `queries.rs::combats_and_combatants_are_projected_and_loaded` (SET NULL токена)                                              |
| `INSERT … ON CONFLICT` `journal_folders`                             | `project_event`                              | `queries.rs::journal_folders_are_projected_loaded_and_cascade` (переименование)                                              |
| `DELETE FROM journal_folders` (+ cascade)                            | `project_event`                              | `queries.rs::journal_folders_are_projected_loaded_and_cascade` (записи внутри)                                               |
| `SELECT … FROM journal_folders`                                      | `load_state`                                 | `queries.rs::journal_folders_are_projected_loaded_and_cascade`                                                               |
| `INSERT … ON CONFLICT` `tokens`                                      | `upsert_token`                               | `queries.rs::every_event_kind_is_projected` (insert и update)                                                                |
| `INSERT … ON CONFLICT` `users`                                       | `project_event`                              | `queries.rs::joined_users_are_projected_and_redacted_events_refused`                                                         |
| `INSERT … ON CONFLICT` `installed_plugins`                           | `project_event`                              | `queries.rs::plugins_and_the_system_are_projected_and_loaded` (замена версии)                                                |
| `DELETE FROM installed_plugins`                                      | `project_event`                              | `queries.rs::plugins_and_the_system_are_projected_and_loaded`                                                                |
| `SELECT dto FROM installed_plugins`                                  | `load_state`                                 | `queries.rs::plugins_and_the_system_are_projected_and_loaded`                                                                |
| `SELECT … FROM plugin_store WHERE plugin_sha256 = ?`                 | `apply` (store)                              | `plugin_store.rs::an_invalid_final_namespace_rolls_back_receipt_pending_and_earlier_projection_writes`                       |
| `INSERT … ON CONFLICT` `plugin_store`                                | `apply` (store)                              | `plugin_store.rs::rebuild_and_void_reproduce_store_facts_without_executing_a_plugin`                                         |
| `DELETE FROM plugin_store`                                           | `apply` (store)                              | `plugin_store.rs::null_delete_restart_checkpoints_and_uninstall_share_the_same_state`                                        |
| `SELECT … FROM plugin_store` (all namespaces)                        | `store::load`                                | `plugin_store.rs::rebuild_uses_original_batch_markers_for_surviving_plugin_facts`                                            |
| `INSERT … ON CONFLICT` `boards`                                      | `project_event`                              | `queries.rs::boards_are_projected_loaded_and_cascade` (переименование)                                                       |
| `DELETE FROM boards` (+ cascade)                                     | `project_event`                              | `queries.rs::boards_are_projected_loaded_and_cascade` (узлы и рёбра)                                                         |
| `INSERT … ON CONFLICT` `board_nodes`                                 | `upsert_board_node`                          | `queries.rs::boards_are_projected_loaded_and_cascade`                                                                        |
| `UPDATE board_nodes SET dto = json_set`                              | `project_event`                              | `queries.rs::boards_are_projected_loaded_and_cascade` (перемещение)                                                          |
| `DELETE FROM board_nodes` (+ cascade)                                | `project_event`                              | `queries.rs::boards_are_projected_loaded_and_cascade` (рёбра узла)                                                           |
| `INSERT … ON CONFLICT` `board_edges`                                 | `project_event`                              | `queries.rs::boards_are_projected_loaded_and_cascade`                                                                        |
| `DELETE FROM board_edges`                                            | `project_event`                              | `queries.rs::boards_are_projected_loaded_and_cascade`                                                                        |
| `SELECT dto FROM boards` / `board_nodes` / `board_edges`             | `load_state`                                 | `queries.rs::boards_are_projected_loaded_and_cascade`                                                                        |
| `INSERT … ON CONFLICT` `zones`                                       | `project_event`                              | `queries.rs::zones_are_projected_loaded_and_go_with_their_map`                                                               |
| `DELETE FROM zones` (+ cascade с картой)                             | `project_event`                              | `queries.rs::zones_are_projected_loaded_and_go_with_their_map`                                                               |
| `SELECT dto FROM zones`                                              | `load_state`                                 | `queries.rs::zones_are_projected_loaded_and_go_with_their_map`                                                               |
| `INSERT … ON CONFLICT` `triggers`                                    | `project_event`                              | `queries.rs::triggers_are_projected_loaded_and_deleted` (срабатывание `once`)                                                |
| `DELETE FROM triggers`                                               | `project_event`                              | `queries.rs::triggers_are_projected_loaded_and_deleted`                                                                      |
| `SELECT dto FROM triggers`                                           | `load_state`                                 | `queries.rs::triggers_are_projected_loaded_and_deleted`                                                                      |
| `INSERT … ON CONFLICT` `token_effects`                               | `project_event`                              | `queries.rs::effects_are_projected_loaded_and_removed`                                                                       |
| `DELETE FROM token_effects`                                          | `project_event`                              | `queries.rs::effects_are_projected_loaded_and_removed`                                                                       |
| `SELECT dto FROM token_effects`                                      | `load_state`                                 | `queries.rs::effects_are_projected_loaded_and_removed`                                                                       |
| `INSERT … ON CONFLICT` `roll_requests`                               | `project_event`                              | `queries.rs::roll_requests_are_projected_loaded_and_updated`                                                                 |
| `SELECT dto FROM roll_requests`                                      | `load_state`                                 | `queries.rs::roll_requests_are_projected_loaded_and_updated`                                                                 |
| `INSERT … ON CONFLICT` `library_folders`                             | `project_event`                              | queries.rs::library_folders_and_sounds_are_projected                                                                         |
| `DELETE FROM library_folders` (+ cascade, `assets.folder_id` → NULL) | `project_event`                              | queries.rs::library_folders_and_sounds_are_projected                                                                         |
| `SELECT dto FROM library_folders`                                    | `load_state`                                 | queries.rs::library_folders_and_sounds_are_projected                                                                         |
| `UPDATE assets SET folder_id, original_name`                         | `project_event`                              | queries.rs::library_folders_and_sounds_are_projected                                                                         |
| миграции `server` (`open_server_db`)                                 | `connect::open_server_db`                    | `queries.rs::server_db_opens_migrates_and_enforces_constraints`                                                              |
| `INSERT INTO sessions`                                               | `ServerDb::insert_session`                   | `server_index.rs::sessions_are_stored_listed_and_change_state` (уникальность id)                                             |
| `SELECT … FROM sessions WHERE id`                                    | `ServerDb::session`                          | `server_index.rs::sessions_are_stored_listed_and_change_state`                                                               |
| `SELECT … FROM sessions WHERE state`                                 | `ServerDb::sessions_in`                      | `server_index.rs::sessions_are_stored_listed_and_change_state` (порядок)                                                     |
| `SELECT COUNT(*) FROM sessions`                                      | `ServerDb::count_sessions_in`                | `server_index.rs::sessions_are_stored_listed_and_change_state`                                                               |
| `UPDATE sessions SET state`                                          | `ServerDb::set_session_state`                | `server_index.rs::sessions_are_stored_listed_and_change_state`                                                               |
| `UPDATE sessions SET last_activity`                                  | `ServerDb::touch_session`                    | `server_index.rs::sessions_are_stored_listed_and_change_state` (только вперёд)                                               |
| `INSERT INTO participants`                                           | `ServerDb::insert_participant`               | `server_index.rs::participants_are_found_by_token_within_their_session`                                                      |
| `SELECT … FROM participants WHERE token`                             | `ServerDb::participant_by_token`             | `server_index.rs::participants_are_found_by_token_within_their_session` (изоляция)                                           |
| `UPDATE participants SET status`                                     | `ServerDb::set_participant_status`           | `server_index.rs::participants_are_found_by_token_within_their_session`                                                      |
| `SELECT COUNT(*) FROM participants`                                  | `ServerDb::count_participants`               | `server_index.rs::participants_are_found_by_token_within_their_session`                                                      |
| `INSERT INTO audit_log`                                              | `ServerDb::audit`                            | `server_index.rs::audit_is_appended`                                                                                         |
| `DELETE FROM token_effects`                                          | `project_event`                              | `queries.rs::effects_are_projected_loaded_and_removed`                                                                       |
| `DELETE FROM token_effects` (по токену)                              | `project_event`                              | `queries.rs::effects_go_away_with_their_token_and_map`                                                                       |
| `DELETE FROM token_effects` (по карте через tokens)                  | `project_event`                              | `queries.rs::effects_go_away_with_their_token_and_map`                                                                       |
| `INSERT … ON CONFLICT DO NOTHING` `campaign_meta`                    | `init_plugin_entropy_seed`                   | `plugin_entropy.rs::the_seed_is_absent_until_initialized_then_stored_and_reopened`                                           |

## Дополнение (2026-10-21): имена авторов в истории

- `chat_messages.sender_name` и `dice_rolls.user_name` хранят имя автора **на момент записи**
  (миграция campaign 0003, существующие строки заполнены из `users`). Поля неизменяемы, как и вся
  строка. После удаления пользователя ссылка становится `NULL`, а имя остаётся.
- UI чата и бросков (этап 2a) показывает это имя, когда `sender_user_id`/`user_id` равен `NULL`;
  DTO сообщений и бросков в протоколе обязаны его нести.
- Имена колонок повторяют пары ссылок: `sender_user_id` → `sender_name`, `user_id` → `user_name`.

## Дополнение: ADR-0034

`plugin_runtime`: SELECT dto и UPSERT состояния ожиданий покрыты
`queries.rs::plugin_runtime_is_projected_and_loaded` (реальная SQLite, запись,
повторное чтение и замена пустым состоянием).

`event_log`: SELECT диапазона для дельты после реконнекта (ADR-0053) покрыт
`crates/dnd-db/tests/runtime_store.rs` и серверными тестами `resync_*`; колонка `batch_seq`
добавлена миграцией 0026, старые строки читаются как отдельные батчи.

Всего runtime-запросов: 125. Приватный seed плагинов (`plugin.dice.seed.v1`, ровно 64 lowercase hex) хранится в `campaign_meta`: `init_plugin_entropy_seed` вставляет строку через `ON CONFLICT DO NOTHING` и читает победителя на том же соединении, поэтому повторный и параллельный вызовы не меняют seed (`plugin_entropy.rs`). Удаление эффектов вместе с картой или токеном (ADR-0024)
добавило два запроса при слиянии; они покрыты тестами проекции зон и токенов.

`items`: SELECT dto, UPSERT и DELETE покрыты `queries.rs::item_instances_survive_reload_updates_and_deletion` (создание, обновление зарядов и состояния, повторное чтение, удаление).

Каскадное удаление эффектов с токеном и картой: `queries.rs::effects_go_away_with_their_token_and_map`.
