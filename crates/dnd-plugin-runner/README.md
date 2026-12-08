# dnd-plugin-runner

Один запуск плагина от проводного intent до авторитетного коммита (ADR-0078, EV-1.3).

Крейт существует потому, что три части нельзя смешивать: `dnd-plugin-host` владеет границей
процесса и не знает о кампании; `dnd-plugin-adapter` превращает отчёт гостя в факты и не делает
I/O; `dnd-db` владеет единственной транзакцией и не знает о процессах. Здесь они встречаются.

## Порядок шагов

`Runner::invoke(engine, envelope, actor, now_ms, source)`:

1. **Полномочие** — только `gm`/`co_gm`; проверяется до recall, чтобы отказ не раскрывал
   существование чужого принятого intent.
2. **Recall** — повтор принятого intent возвращает сохранённый исход, не доходя до пакета и
   гостя; тот же id с другими данными — `intent_id_reused`.
3. **Идентичность пакета** — плагин установлен, `archive_sha256` совпадает с
   `expected_archive_sha256`; иначе отказ без запуска.
4. **Guest** — одноразовый helper-процесс получает персональный `ctx.view` и свои committed
   строки store.
5. **Эффекты** — adapter перепроверяет отчёт против committed-строк и бюджета.
6. **Коммит** — `engine.commit_plugin_run` пишет факты **и** receipt в одной транзакции;
   рассылка — только после возврата.

## Что этот срез не делает

- `ctx.cache` не пишется: кэш производный (ADR-0066), adapter проверяет форму и отбрасывает.
- `ctx.dice.roll` использует стабильную энтропию кампании: seed хранится в метаданных БД
  кампании под ключом `plugin.dice.seed.v1`, читается до любого обращения к ОС и не
  ротируется. Из seed и ограниченного контекста (intent id, legacy payload hash, sha256
  исходника) выводятся attempt и pad; каждый бросок пишется фактом `PluginDiceRolled`
  в том же коммите (ADR-0079). `ctx.rng.next` пока отказывает. Это не публичная гарантия
  честности: seed приватный для БД кампании.
- Пользовательские пакеты не запускаются: `AllowedSource` имеет только `internal_fixture`.
- Tauri-команда и session-server пока не вызывают runner — это EV-1.3d.

## Пример

```rust
let runner = Runner::new(host, "campaign-a", EffectLimits::new(64, 64 * 1024)?);
let result = runner.invoke(&mut engine, &envelope, &actor, now_ms, &source).await?;
match result.outcome {
    IntentOutcome::Accepted { seq } => { /* broadcast result.batch after commit */ }
    IntentOutcome::Rejected { reason } => { /* nothing was written */ }
}
```

## Проверки

```bash
cargo build -p dnd-plugin-host --bin dnd-plugin-helper
cargo test -p dnd-plugin-runner
```

Тесты идут на реальном файле SQLite и реальном helper-процессе. Если helper не собран, тест
падает с явной подсказкой, а не пропускается молча.
