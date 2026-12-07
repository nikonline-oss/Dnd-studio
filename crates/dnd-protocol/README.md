# dnd-protocol

Wire protocol: envelope, Intent/Event/Snapshot, error codes (serde + specta).

**Разрешённые зависимости (внутренние):** нет — это корень графа. Не зависит от Tauri, tokio и любого I/O.

**Этап реализации:** 1 — Фундамент

## Спецификация event envelope (EV-2.1)

`patch` — чистый модуль спецификации будущего конверта и `touched`-патчей
([ADR-0064](../../docs/adr/0064-event-envelope.md)). Он не подключён к `Event`/`EventBatch`,
не имеет `specta` и не меняет bindings.

- `TouchedPatch { object, id, schemaVersion, kind, before, after }` с проверкой формы;
- `canonical()` — отсортированные по байтам ключи, компактные разделители, только
  целые в диапазоне JavaScript `±(2^53 − 1)`, float отклоняется;
- `check_before(current)` — сравнивает канонический `before` с той же проекцией текущего
  объекта; полное состояние в сравнение не попадает (`Match` либо `Diverged`);
- `retain_visible(..)` — политика получателя та же, что у snapshot, по **полному** пути
  поля (вложенные листья `sheet_json` фильтруются, а не проходят под видимым корнем);
  патч без видимых полей и частичный `moved` отбрасываются, `seq` при этом не меняется;
- `parse_canonical(bytes)` — отвергает байты, которые этот кодировщик не произвёл бы;
  `parse_envelope(bytes)` — применяет правила конверта (версия формата, пустой список,
  дубли объектов), которые обычная десериализация пропустила бы.

Тесты и fixtures: `tests/patch.rs`, `tests/fixtures/envelope/`.

`plugin_store` ([ADR-0075](../../docs/adr/0075-plugin-store-facts.md)) описывает
приватные store/journal-факты: shared DTO/limits, final namespace validation и общий
`PluginBatchBudget` для original EventBatch. JSON encoding reused из `patch`;
protocol JS-safe gate строже SDK store. Protocol22 добавляет facts и fail-closed
invoke variant; тип намерения не запускает guest и не выдаёт execution rights.
