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
- `retain_visible(..)` — политика получателя та же, что у snapshot; полностью скрытый
  объект исчезает из конверта, `seq` при этом не меняется;
- `parse_canonical(bytes)` — отвергает байты, которые этот кодировщик не произвёл бы.

Тесты и fixtures: `tests/patch.rs`, `tests/fixtures/envelope/`.
