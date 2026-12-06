# dnd-plugin

Пакеты плагинов `.dndplugin`: безопасное чтение, валидация манифеста, правил системного плагина,
схемы и раскладки листа, компендиев и ассетов; совместимость с приложением и разрешение зависимостей.
Формат — [`docs/plugin-format.md`](../../docs/plugin-format.md).

**Внутренняя зависимость:** `dnd-protocol` — DTO и общие правила проверки данных.

Загрузчик поддерживает декларативные форматы 1/2. Проверка подписей и подписанного каталога
реализована отдельными API; исполнение кода плагинов не входит в загрузчик.
Экспериментальный [source-профиль 3](../../docs/plugin-executable-source.md) имеет отдельный
структурный inspector без установки и выполнения JS.

## API

- `read_package(bytes, PackageLimits)` / `read_package_file(path, PackageLimits)` → `PluginPackage`
  (`sha256` всего файла, `manifest`, `system: Option<SystemPackage>`, `theme`, `compendia`,
  `trigger_templates`, `assets`). Проверяет структуру и содержимое пакета.
- `PluginPackage::to_dto()` → `InstalledPluginDto` из `dnd-protocol` (то, что получит ядро).
- `inspection::inspect_executable_package(bytes, InspectionLimits)` → `ExecutableInspection`:
  content source3, строгий manifest/API1/deny-all requests, точный UTF-8 и хеши server/client.
  Результат не имеет `to_dto`; проверка не выдаёт доверие к издателю или execution grant.
- `inspection::inspect_executable_package_file(path, InspectionLimits)` → тот же inspection:
  общий bounded file reader с `read_package_file`, без возврата archive bytes или записи файлов.
- `inspection::pack_executable_directory(dir, InspectionLimits)` → `(ExecutableInspection, Vec<u8>)`:
  bounded cooperative artifact tree, deterministic capped ZIP и прежний inspector над финальными
  bytes. Не пишет output на диск; exact source bytes сохранены, authority/install не добавлены.
- `signature::verify_plugin(...)` / `signature::verify_index(...)` — явная проверка подписей
  с переданным публичным ключом. `catalog::read_index(...)` проверяет подпись до разбора индекса;
  `CatalogEntry::verify_package(...)` — хеш, подпись, содержимое и соответствие записи каталога.
- `CatalogEntry::verify_source_package(bytes, public_key, InspectionLimits)` →
  `ExecutableInspection` того же source3-профиля. Порядок: лимит архива → SHA-256 → подпись
  ADR-0060 → bounded inspector → id/version → kind. Успешная подпись данным ключом не доказывает
  происхождение `CatalogEntry` и не выдаёт grant; `revoked` не запрещает диагностическую
  проверку, а установимость по-прежнему решают `Catalog::installable`/`newest`.
- `check_app_compat(manifest, app)`, `check_install(candidate, installed, app)`,
  `resolve(manifests, app)` → `Resolution { active, deactivated }`.
- `check_data(schema, data)` — эталонная проверка данных листа по подмножеству JSON Schema
  (ядро реализует те же правила у себя: оно не зависит от этого крейта).
- Ошибки — `PluginError`, стабильные коды `code()` для UI.

## Модули загрузчика и проверки каталога

| Файл                                                               | Ответственность                                                                            |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------ |
| [package.rs](src/package.rs)                                       | Публичные типы, входы чтения, SHA-256 и прежние пути переэкспорта                          |
| [catalog/verification.rs](src/catalog/verification.rs)             | Проверка скачанного пакета и source3 по записи каталога; общий криптографический префикс   |
| [package/names.rs](src/package/names.rs)                           | Полные допустимые имена и классификация ZIP-записей; тот же whitelist использует упаковщик |
| [package/limits.rs](src/package/limits.rs)                         | `PackageLimits`, ограниченное чтение и ошибки превышения размера                           |
| [package/archive.rs](src/package/archive.rs)                       | Проверки ZIP и извлечение сырых документов и ассетов                                       |
| [package/documents.rs](src/package/documents.rs)                   | Разбор JSON, мета-схемы и правила отдельных документов                                     |
| [package/assemble.rs](src/package/assemble.rs)                     | Сборка пакета и проверки связей между документами                                          |
| [package/inspection.rs](src/package/inspection.rs)                 | Отдельный source-profile API и сборка результата без install conversion                    |
| [inspection/packing.rs](src/package/inspection/packing.rs)         | Source3 packing orchestration и финальный canonical inspector                              |
| [inspection/directory.rs](src/package/inspection/directory.rs)     | Fixed cooperative tree, type/link checks и bounded opened reads                            |
| [pack/archive.rs](src/pack/archive.rs)                             | Общий deterministic ZIP encoder, прежние legacy read/error semantics                       |
| [pack/bounded.rs](src/pack/bounded.rs)                             | Capped Write+Seek buffer для нового source packer                                          |
| [inspection/model.rs](src/package/inspection/model.rs)             | Типы/лимиты структурной инспекции                                                          |
| [inspection/manifest.rs](src/package/inspection/manifest.rs)       | Новый manifest и расширение канонических правил identity без переписывания format          |
| [inspection/strict_json.rs](src/package/inspection/strict_json.rs) | Recursive duplicate-aware JSON поверх Serde, только для нового API                         |

Публичный фасад последовательно ограничивает размер архива, вычисляет хеш, извлекает записи
и собирает пакет. Разделение модулей сохраняет порядок проверок и ошибок; лимиты чтения
и проверки документов имеют по одному определению.

## Чего крейт не делает

- **Не проверяет синтаксис выражений и костей** (`computed`, `value`/`max` ресурсов, `initiative`,
  `rolls[].dice`): это делает ядро через `dnd-expr`/`dnd-dice` при применении правил.
  Здесь только лимиты длины (1024 / 256 символов).
- Не пишет на диск и не знает о кампании: копирование пакета в кампанию по SHA-256 — забота
  вызывающего.
- `read_package` сам не проверяет подпись: успешная структурная проверка локального файла
  не доказывает доверие к издателю. Проверка подписи требует отдельного вызова с ключом;
  она не выдаёт разрешения на исполнение кода. Контракт будущего runtime —
  [отдельная спецификация](../../docs/plugin-runtime-security.md).
- Проверка каталога не решает, откуда взялся `CatalogEntry` и кому принадлежит ключ:
  `verify_package`/`verify_source_package` получают запись и публичный ключ от вызывающего,
  не сравнивают license/app_compat/зависимости и не выдают evidence, membership или grant.

## Зависимости (CLAUDE.md §3, §14)

- `jsonschema` (из §3) — без фич по умолчанию: никакого разрешения удалённых и файловых `$ref`,
  никакого TLS. Мета-схемы встроены в крейт (`schemas/`).
- `semver` — сверх §3. Обоснование: версии плагинов, `app_compat` и диапазоны зависимостей —
  semver по определению (§8); `semver` — де-факто стандарт (на нём работает Cargo, крейт от
  dtolnay, уже есть в `Cargo.lock` транзитивно), писать свой разбор диапазонов — источник ошибок.
- `zip` (deflate), `sha2`, `serde_json`, `thiserror` — уже в workspace.
