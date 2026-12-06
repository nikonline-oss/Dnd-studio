# 0068 — Общий бюджет эффектов SDK и ограниченное кодирование

Статус: **Предложено для исполнения внутренних фикстур**. План `n-569dfc8f8eb1`
согласован агентом-рецензентом по делегированию владельца. Карточки `t-92b63c64`
и `t-a8407283`, родитель `t-08087527`. Активация пакетов и ADR-0063 не меняются.

## Контекст

Лимит VM и cap готового кадра не ограничивали накопление Rust-списков журнала и
cache writes. Повторный set одного ключа обходил ограничение количества cache entries;
delete отсутствующих ключей копил tombstones. Клонирование batch и `to_vec` выполнялись
до проверки кадра. Кроме того, преобразование typed Rust String происходило до
dispatch: пойманная ошибка UTF-8 ключа позволяла сохранить прежние staged effects.

## Решение

- `effect_count` и `effect_bytes` обязательны и положительны в `HostPolicy`,
  `ResolvedPolicy` и `GuestBudget`. В candidate v0: 4096 вызовов / 1 MiB. Они независимы
  от `cache_entries` и `result_bytes`. None/0 в policy отказывают до spawn, нули в
  helper — до создания SDK/Runtime. `SdkState::new` теперь явно получает эти два
  дополнительных аргумента; ноль сразу создаёт poisoned state. Безлимитного пути нет.
- Общий Counter считает каждый `store.set/delete`, `cache.set`, `journal.record`.
  Overwrite, eviction и delete отсутствующего ключа ничего не возвращают в бюджет.
  Reads его не расходуют. Байты — сумма JSON отдельных effect objects существующего
  codec: op/key/value либо namespace/type/payload. Array/envelope overhead ограничен
  отдельно через `result_bytes`.
- Remaining count и размер сырого JSON проверяются до его разбора. После прежних
  проверок значений bounded counting Serialize резервирует точную стоимость до
  накопления. Отказ `effects_limit` может опередить прежний per-value отказ для входа
  за новым cap. Внутри новых лимитов прежние коды и store quotas сохраняются.
  Первый отказ уничтожает batch даже при catch; поздние операции сохраняют его код.
- Bridge принимает JS String, получает engine-owned CString и проверяет длину/UTF-8
  без полного owned Rust copy. Ошибки конверсии тоже записывают poison: key_invalid,
  journal_type_invalid или not_json. Ответ get ограничен 64 KiB + 256 байт конверта;
  его переполнение даёт value_too_large, ошибка кодирования — not_json, с откатом batch.
  Snapshot admission не ужесточается неявно. Guest result проверяется по длине перед
  копированием в Rust; чрезмерный результат остаётся OutputLimit.
- Один bounded JSON writer служит counting sink и Vec encoder. Report целиком
  кодируется до первого stdout byte. Переполнение даёт пустой OutputLimit report;
  если и он не помещается — helper error без partial frame. Прочие ошибки сериализации
  и I/O не выдаются за переполнение. Consuming `into_effects` / `into_changes` устраняют
  лишнее клонирование batch. Совместимые snapshot-методы effects()/changes() сохранены.
- Host тем же Counter проверяет count/bytes конечного batch перед accept. Историю
  overwritten store calls восстановить из него нельзя: cumulative calls обеспечивает
  helper, final batch independently проверяет host. Дополнительного history protocol нет.
- Request version **3**, report version **3**. Helper проверяет exact request version
  до state/snapshot clones/Runtime/eval; обязательные поля не имеют serde defaults.
  Протокол кампании20, d.ts/ctx, Cargo/lockfiles и БД не меняются.

## Границы

Лимит JSON bytes не равен лимиту allocator capacity или RSS. VM-side stringify и
ToCString flattening относятся к памяти VM; входной snapshot ограничен кадром, но
данный Counter не измеряет все его копии. Standalone Overlay вне SDK не получает
новую квоту вызовов. OS-права и общий RSS требуют отдельных adapters; запуск остаётся
InternalFixtures-only. Исправление LRU в отдельном срезе `t-c01fce52` описано в
[ADR-0066](0066-store-and-cache.md): очередь обращений сохраняет прежний TTL и бюджеты.

## Альтернатива

Связать retention с result_bytes: меньше полей, но wire output и накопление нельзя
настраивать независимо, а count потребовал бы скрытой формулы. Выбраны явные бюджеты.

## Проверки

Публичные SDK и helper fixtures проверяют exact/+1 count и bytes, повторные записи,
absent deletes, mixed budget, UTF-8/escaping, first poison, oversized raw JSON/get,
missing/zero fields и wrong request version до исполнения, полный fallback frame и
отсутствие stdout при слишком маленьком cap. Encoding сравнивается с serde JSON.
Возврат старых no-charge, typed bridge и uncapped report должен ломать регрессии.
Прежние assertions сохраняются; меняются только constructor/config helpers.
