# Source-пакет format 3: структурная инспекция

Срез EV-1.5c, `t-56c96130`, согласован через `n-2a5f1f4c33c7` агентом по поручению
владельца. Это первый узкий профиль для чтения метаданных и исходников. Он не
определяет весь будущий hybrid format 3, не реализует SDK и не разрешает установку
или исполнение JS. [ADR-0063](adr/0063-hybrid-executable-plugins.md) остаётся
предложением; [security contract](plugin-runtime-security.md) сохраняет все gates.

Декларативный [формат 1/2](plugin-format.md), `PLUGIN_FORMAT = 2`, обычный
`read_package` и действующие способы установки не меняются.

## Публичный API и результат

`dnd_plugin::inspection::inspect_executable_package(bytes, InspectionLimits)`
возвращает отдельный `ExecutableInspection`:

- `sha256` — SHA-256 всего оригинального ZIP;
- `manifest` — `ExecutableManifest` с общей `metadata: Manifest`, `api_version`,
  `permissions` и `entrypoints`; `metadata.format` остаётся **3**;
- `server` и необязательный `client` — `SourceModule { path, sha256, source }`.

`Manifest` здесь служит общей моделью идентичности. Сам по себе этот публично
конструируемый тип не является подтверждением допуска к установке. Результат
инспекции не содержит `PluginPackage`, не имеет `to_dto`, `Deref` или преобразования
в install DTO. Формат не переписывается 3→2, исполняемые поля не отбрасываются для
передачи пакета старому установщику. Запрет `to_dto` проверяет public compile-fail
doctest. File API и `plugin-tool inspect-source` добавлены отдельным EV-1.5d ниже;
Прежний pack и installer/backend dispatch по-прежнему source3 не принимают; отдельная
упаковка EV-1.5f описана ниже.

Модуль возвращает данные, а не authority token: изменённый вручную результат или
его копия не становятся publisher evidence, execution grant или разрешением SDK.
Проверка app compatibility и установленного набора зависимостей сюда не входит.

## Единственный распознаваемый профиль

ZIP содержит только файлы:

| Полное имя          | Требование                                              |
| ------------------- | ------------------------------------------------------- |
| `manifest.json`     | Обязателен                                              |
| `modules/server.js` | Обязателен и объявлен в `entrypoints.server`            |
| `modules/client.js` | Присутствует ровно при объявленном `entrypoints.client` |

Порядок записей произвольный. Папки-записи, включая `modules/`, в этом узком
профиле не принимаются; старые разрешённые directories форматов 1/2 сохранены.
Не принимаются другие имена, регистр, расширения, URL, дополнительные вложенные пути, `.ts`,
bytecode, source maps, `system.json`, темы, sheet/compendia/triggers/forms/objects
или произвольный source metadata. Отсутствующий объявленный модуль — `missing_file`,
необъявленный client — `unexpected_file`. Server не может быть опущен.

Полный hybrid-профиль с декларативными payloads, authoring/source maps и формами
требует отдельного контракта и проверки их содержимого. Нынешний inspector не
объявляет неподдерживаемые файлы «проверенными» и не обещает всю будущую грамматику формата 3.

## Манифест

```json
{
  "format": 3,
  "id": "example-source",
  "name": { "ru": "Пример", "en": "Example" },
  "version": "1.0.0",
  "kind": "content",
  "authors": ["Example author"],
  "license": "MIT",
  "app_compat": "^0.1",
  "dependencies": {},
  "apiVersion": 1,
  "permissions": { "network": [], "storage": [], "rpc": [] },
  "entrypoints": { "server": "modules/server.js" }
}
```

В этом профиле `format` строго `3`, `kind` строго `content`, `apiVersion` строго `1`.
Это structural API marker `INSPECTION_API_VERSION`, не заявление о реализованном
runtime SDK. `version` остаётся semver-версией плагина; отдельного второго поля
`pluginVersion` нет. Object schema, protocol, runtime и storage versions сюда
не добавлены и не приравниваются к `apiVersion`.

`permissions` обязателен, все три ключа тоже обязательны и допускают только пустые
массивы. Непустые и неизвестные requests отклоняются. Это deny-all профиль;
распознаваемые запросы и grants для будущего SDK требуют отдельного решения.
`entrypoints` обязателен: server — только `modules/server.js`, client при наличии —
только `modules/client.js`. Имена экспортов и import resolution не определяются.

Правила id, Label, authors/license/attribution, semver/app range и dependencies
переиспользуются из канонической встроенной
[manifest schema](../crates/dnd-plugin/schemas/manifest.schema.json). Новый validator
один раз расширяет **доверенную схему**, заменяя ограничения format/kind и добавляя
три новых поля с required. Исходный документ не переписывается, старая схема не
редактируется. После schema validation выполняются typed deserialization и общий
semantic guard запрета зависимости от самого себя.

До schema validation Serde visitor строит Value без повторяющихся JSON-ключей.
Дубли запрещены рекурсивно, в том числе эквивалентные escaped keys вроде
`apiVersion`/`\u0061piVersion`. Сохраняются recursion budget `serde_json` и byte cap;
trailing JSON запрещён, имя duplicate key в диагностике ограничено 80 символами.
Неизвестные поля во всех структурированных объектах отклоняются. Правила обработки
дублирующихся ключей в старом API не изменены.

## ZIP, лимиты и точные байты

Один [ZIP traversal](../crates/dnd-plugin/src/package/archive.rs) обслуживает fixed
legacy wrapper и явный source profile. Общие проверки количества записей,
согласованности local/central headers, дубликатов, overlap, шифрования, symlink,
CRC и размеров выполняются до разбора манифеста. В новом профиле разрешённые имена
выбирает код, а не содержимое манифеста; повторной распаковки/переупаковки нет.

`InspectionLimits::DEFAULT` содержит неизменённый `PackageLimits::DEFAULT` и
`max_source_bytes = 1 MiB` на каждый модуль. PackageLimits ограничивает compressed
archive 256 MiB, число entries 5000, manifest 16 MiB и суммарные распакованные bytes 512 MiB.
Source cap независим от JSON/asset cap; оба модуля входят в aggregate. Размеры
считаются по реально прочитанным bytes, без доверия к заголовкам и предварительного
выделения памяти по ним. Caller может задавать меньшие или большие пределы.
Это byte budgets, не доказательство общего RSS/CPU или OS sandbox.

UTF-8 проверяется строго, без lossy replacement, trim, удаления BOM или изменения
переводов строк. Пустой source разрешён, в том числе при source cap 0. Хеш модуля
считается по оригинальным bytes; `source.as_bytes()` возвращает те же bytes.

JS синтаксис не проверяется. Ошибочный JS, infinite loop и import statement остаются
неисполненным текстом. Никакой import не разрешается по сети или ФС. Client module
тоже не запускается и не получает полномочий правил.

## Отказы и границы приёмки

Используются прежние stable codes: `invalid_archive`, `too_large`, `unexpected_file`,
`unsafe_entry`, `missing_file`, `unsupported_format`, `invalid_manifest`,
`invalid_document`, а для файлового API также `io`. ZIP может отклонить unsupported encryption раньше собственного
attribute check и вернуть `invalid_archive`. Невалидный UTF-8 source возвращает
`invalid_document` с именем файла.

Новый API отказывает формату1/2. Старый отказывает format3 и JS по прежнему порядку:
например, лишний JS даёт `unexpected_file` до проверки manifest format. Legacy
packer не начинает включать JS и выдаёт прежние bytes при добавлении `modules/`.

Публичные сценарии: [manifest/source tests](../crates/dnd-plugin/tests/inspection.rs),
[ZIP/limits tests](../crates/dnd-plugin/tests/inspection_archive.rs),
[общие fixtures](../crates/dnd-plugin/tests/common/inspection.rs).
Отдельно остаются SDK/OS launch gate, реестр доверенных ключей, evidence/grants,
активация и Safe Mode; проверка подписи конкретным ключом добавлена отдельным API
каталога (EV-1.5e), но не является допуском к установке. Успех
инспекции не объявляет эти пункты выполненными и не принимает ADR-0063 целиком.

## Файловый API и CLI: EV-1.5d

`t-74871dbc`, `n-1386d123efb9`:
`inspection::inspect_executable_package_file(path, InspectionLimits)` возвращает
`ExecutableInspection`, используя прежний byte inspector. Общий private reader
с декларативным `read_package_file` сохраняет порядок File::open → metadata cap →
actual bounded read. Дополнительный byte уже учитывается внутри `read_limited`;
вызывающий передаёт исходный cap. Старый API возвращает прежний tuple с archive
bytes, новый — только результат инспекции. Входной файл не записывается.

Лимиты ограничивают объём, не длительность filesystem I/O; новый filesystem
sandbox или гарантия отсутствия гонок с внешним writer не заявляются.

```bash
cargo run -p dnd-plugin-tool -- inspect-source artifact.dndplugin
```

Команда принимает один file path и выдаёт один JSON summary format1 с identity,
package/API versions, archive hash и путями/UTF-8 byte lengths/hash модулей в
server/client порядке. Source не выводится и не исполняется; фиксированные
`structural_only:true`, `install_supported:false`, `executed:false`,
`trust_verified:false` описывают результат команды, не policy или authority.
`summary_format`, package format и API marker — разные версии.

В inspect-source directory/stdin/URL fetch/packing/dialect dispatch не подключены. Ошибки дают
ненулевой exit code и пустой stdout. Детали полей и команды —
[README plugin-tool](../tools/plugin-tool/README.md),
[file API tests](../crates/dnd-plugin/tests/inspection_file.rs),
[CLI tests](../tools/plugin-tool/tests/inspect_source.rs).
Старые validate/sign/index продолжают отказывать source3; SDK/grants/activation
остаются отдельными задачами.

## Каталог и подпись source3: EV-1.5e

`t-9fe9f1f7`, `n-87473b85b757`:
`CatalogEntry::verify_source_package(bytes, public_key, InspectionLimits)` возвращает
обычный `ExecutableInspection` того же content-профиля 3. Порядок отказов:
лимит сжатого архива → SHA-256 против `sha256` записи → прежняя подпись ADR-0060
(`id`/`version`/`hash`) → bounded inspector → совпадение фактических `id`/`version` →
совпадение `kind`. Прочие лимиты, схема, UTF-8 и source-правила проверяет инспектор
после криптографии; JS не разбирается и не исполняется.

Старый `CatalogEntry::verify_package` сохраняет свой порядок `hash`/`signature` →
`read_package` и по-прежнему отказывает format3. Оба метода используют один приватный
криптографический префикс и одну проверку `id`/`version`; домен подписи
`dndstudio-plugin-v1`, hex-политика и размеры полей не менялись. Выделенный
[модуль проверки](../crates/dnd-plugin/src/catalog/verification.rs) содержит только
эти методы; разбор индекса, запросы и отзыв остаются в `catalog.rs`.

Границы: `CatalogEntry` и публичный ключ — данные вызывающего. Успешная подпись не
доказывает происхождение записи, членство в каталоге или доверие к `key_id`, не
создаёт evidence-токен и не выдаёт право исполнения. `revoked = true` не блокирует
диагностическую проверку; установимость и обновления по-прежнему решают
`Catalog::installable`/`newest`. License, `app_compat` и зависимости не сравниваются
с индексом: возвращается фактический manifest. `CatalogClient` продолжает вызывать
legacy-путь и source3 не принимает; эта проверка не расширяет CLI подписи, installer
или грамматику source-профиля.

Публичные сценарии: [source verification tests](../crates/dnd-plugin/tests/source_verification.rs)
(точные source/hash/BOM/CRLF, порядок ошибок, подмена и чужая подпись, identity после
повторной подписи, kind, отзыв, лимиты и сквозная цепочка индекса).

## Воспроизводимая упаковка: EV-1.5f

`t-66bdc268`, `n-943804254309` добавляют отдельный
`inspection::pack_executable_directory(dir, InspectionLimits)` →
`(ExecutableInspection, Vec<u8>)` и команду:

```bash
cargo run -p dnd-plugin-tool -- pack-source artifact-dir [-o source.dndplugin]
```

Это тот же content/API1/deny-all профиль, не полный hybrid3. Structural apiVersion1
не приравнивается runtime SDK_VERSION0. Единственная semantic validation — прежний
inspector над окончательными bytes; возвращённый archive hash описывает именно их.
Manifest и modules сохраняют точные bytes, включая допустимые whitespace/CRLF/BOM
модулей. JS остаётся текстом даже при loop/invalid syntax; `.ts` не компилируется.

Вход — кооперативный artifact tree: root содержит только `manifest.json` и directory
`modules`, внутри — только `server.js` и необязательный `client.js`. Физический
контейнер `modules/` не добавляется записью в ZIP. README, hidden files, вложенные
directories, source maps, формы и другие payloads отклоняются. Обязательность
server/client и client declaration проверяет inspector. Observable root/modules/file
symlink и special file отклоняются до open. Завершающие `/` и `/.` не обходят root
check; ancestor symlink выбранного пути допускается. Canonicalization для default
output выполняется после library root check.

После проверки типа каждый opened regular file читается одним handle: metadata
advisory + actual bounded read, без preallocation по длине. Manifest использует
max_json_bytes, module — max_source_bytes; cap чтения не больше remaining aggregate.
max_entries считает ZIP files (2/3). Sorted names, fixed timestamp и Deflated
обеспечивают воспроизводимость. Общий encoder reused с legacy pack; старый whitelist,
ленивое чтение и bytes1/2 сохранены. Новый Write+Seek buffer ограничивает полный ZIP
до роста логических bytes, включая gaps, backpatch и finish/central directory.
Перезапись заголовка не расходует cap дважды; превышение сохраняет too_large.

Library не пишет output. CLI после validation создаёт новый файл через create_new,
отказывая existing file/symlink. Default — рядом с canonical source directory, вне
strict tree, включая вызов с `.`. Ошибка write/flush даёт ненулевой exit и best-effort
cleanup newly-created artifact в кооперативной destination. Это не atomic replacement
или crash-durability. Hostile path replacement/TOCTOU/root confinement, блокирующий
filesystem I/O и общий allocator/RSS этим срезом не решены.

Успешный stdout — прежняя structural JSON summary format1 плюс `output_path`.
Raw source не выводится; trust_verified/executed/install_supported остаются false.
Inspect-source сохраняет прежние 11 полей и точные stdout bytes. Старые
validate/pack/sign/index не начинают принимать source3. Signing CLI, registry/evidence,
installer, grants и executable activation остаются отдельными задачами.

Проверки: [library](../crates/dnd-plugin/tests/source_packing.rs),
[CLI](../tools/plugin-tool/tests/pack_source.rs), trait Write/Seek boundaries в
[bounded writer](../crates/dnd-plugin/src/pack/bounded.rs). Frozen legacy archives,
старые help/inspect summaries сверяются с baseline; отдельные мутации writer cap и
source normalization обязаны обнаруживаться тестами.

## Detached authoring подпись: EV-1.5g

По `n-c058584cc20c` отдельный CLI `sign-source --key <pkcs8> --package <file>`
подписывает уже существующий content source3. После разбора flags и чтения явно
выбранного ключа единственный `inspect_executable_package_file` со стандартными
лимитами проверяет исходный архив. Фактические manifest `id`/`version` и полный
archive `sha256` передаются прежнему транскрипту `dndstudio-plugin-v1`. Повторного
чтения или пересборки ZIP ради подписи нет; BOM/CRLF, loop/invalid JS остаются
неисполняемыми данными. Неподдержанные формат/API/permissions, duplicate JSON,
неверный UTF-8 и превышение archive cap не дают signing record.

Stdout содержит ровно `id`, `version`, `sha256`, `signature` — тот же компактный
detached JSON record с newline, что у legacy `sign`. Исходники и приватный ключ
не выводятся; ошибок достаточно для ненулевого exit с пустым stdout. Команда
не меняет входы и не создаёт файлов. Key reader и его границы остаются прежними:
это выбранный автором PKCS#8 file, без нового bounded/hostile-key ingress контракта.

Общая грамматика signing arguments сохраняет legacy precedence/last-wins/значения
flags. Общий signer используется `sign`, `index` и `sign-source`, общий record —
двумя single-package командами. Domain, hex и типы подписываемых полей не менялись;
старые команды по-прежнему отвергают source3. `published_at` не меняется: точное
сравнение старых/новых index bytes, signature и stdout проводится только для пары
с одинаковым `generated_at`, без нормализации и с ограниченным повтором.

Публичный [CLI сценарий](../tools/plugin-tool/tests/sign_source.rs) проверяет
pack-source → sign-source → прежний `CatalogEntry::verify_source_package`,
подмены key/id/version/hash/bytes и структурные отказы. Detached record не является
evidence-токеном, доказательством membership/trusted registry или разрешением
исполнения. `index-source`, полный hybrid3, grants, Safe Mode и activation остаются
отдельными незавершёнными задачами EV-1.5; подпись не меняет install admission.
