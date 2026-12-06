# plugin-tool

CLI для авторов `.dndplugin` и публикации подписанного каталога (ADR-0006/0060).

**Внутренняя зависимость:** `dnd-plugin`. Правила чтения/упаковки/подписей переиспользуются
из библиотеки, отдельного CLI-загрузчика нет.

| Команда                                                                 | Результат                                                                                       |
| ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `validate <dir-or-.dndplugin>...`                                       | Структурная проверка декларативных пакетов 1/2; каталог сначала упаковывается прежним whitelist |
| `pack <dir> [-o <file.dndplugin>]`                                      | Воспроизводимая упаковка 1/2 и проверка результата до записи                                    |
| `keygen -o <key.pkcs8>`                                                 | Создание Ed25519 PKCS#8; публичный ключ в stdout, приватный — в файл                            |
| `sign --key <pkcs8> --package <file>`                                   | Подпись транскрипта id/version/hash декларативного пакета                                       |
| `index --key <pkcs8> --base-url <url> --out <index.json> <packages...>` | Подписанный индекс и отдельная подпись его точных байтов                                        |
| `pack-source <dir> [-o <file.dndplugin>]`                               | Воспроизводимая упаковка inspect-only source3 без установки/исполнения                          |
| `sign-source --key <pkcs8> --package <file>`                            | Отдельная detached подпись проверенного source3 по прежнему транскрипту ADR-0060                |
| `inspect-source <file.dndplugin>`                                       | Только JSON-сводка структурной инспекции content source-профиля3                                |
| `help`, `--help`, `-h`                                                  | Список команд                                                                                   |

`validate` проверяет формат и декларативные документы. Применимость правил в ядре,
совместимость с версией приложения/установленными зависимостями и подпись требуют
своих проверок. Структурный успех не является разрешением на активацию.
Старые `validate`/`pack`/`sign`/`index` не начинают поддерживать JS или format3.

## Инспекция source-файла

```bash
cargo run -p dnd-plugin-tool -- inspect-source artifact.dndplugin
```

Ровно один локальный file path, стандартные `InspectionLimits::DEFAULT`. Нет stdin,
сетевого получения URL, упаковки directory или автоматического выбора диалекта.
Неверные аргументы/файл/архив/формат дают ненулевой exit code и пустой stdout.

Успешный stdout — один компактный JSON с newline: `summary_format:1`,
`structural_only:true`, `install_supported:false`, `executed:false`,
`trust_verified:false`, `package_format`, `api_version`, `id`, `version`, `sha256`
и `modules:[{path,bytes,sha256}]` в порядке server/client. Отсутствующий client не
включается; `bytes` — UTF-8 bytes, не количество символов. Исходники и прочие поля
манифеста в stdout не попадают. Boolean-поля описывают эту команду, не grants.

JS остаётся текстом, в том числе loop или ошибочный синтаксис. Подпись, trust,
SDK, установка и исполнение не подключены. Полный профиль и ошибки —
[в контракте](../../docs/plugin-executable-source.md).

## Модули

| Файл                                             | Ответственность                                                     |
| ------------------------------------------------ | ------------------------------------------------------------------- |
| [main.rs](src/main.rs)                           | Dispatcher, exit code и help                                        |
| [validate.rs](src/validate.rs)                   | Прежний validation loop и текстовая сводка                          |
| [pack_source.rs](src/pack_source.rs)             | Отдельная source3-команда с create_new output                       |
| [pack_arguments.rs](src/pack_arguments.rs)       | Общая грамматика directory/output для обеих pack-команд             |
| [source_summary.rs](src/source_summary.rs)       | Общие structural summary fields без source dump                     |
| [pack.rs](src/pack.rs)                           | Команда упаковки 1/2                                                |
| [signing.rs](src/signing.rs)                     | Генерация/чтение ключа и подпись; reader ключа общий для sign/index |
| [sign_source.rs](src/sign_source.rs)             | Bounded source inspection и detached authoring подпись              |
| [signing_arguments.rs](src/signing_arguments.rs) | Общая грамматика key/package для двух signing-команд                |
| [package_signature.rs](src/package_signature.rs) | Общий package transcript signer и detached JSON record              |
| [catalog.rs](src/catalog.rs)                     | Сборка и подпись индекса                                            |
| [published_at.rs](src/published_at.rs)           | UTC timestamp и календарное преобразование                          |
| [inspect_source.rs](src/inspect_source.rs)       | File inspection command и JSON-сводка без source dump               |

Старые CLI regression tests — [cli.rs](tests/cli.rs), новые blackbox-сценарии —
[inspect_source.rs](tests/inspect_source.rs). Два frozen ZIP artifacts и их точный
воспроизводимый recipe — [fixtures](tests/fixtures/README.md), без новой зависимости.

## Упаковка source-профиля3

```bash
cargo run -p dnd-plugin-tool -- pack-source artifact-dir [-o out.dndplugin]
```

Это отдельная команда существующего content source3/API1/deny-all профиля. Корень
artifact-dir содержит только manifest.json и modules directory с server.js и
необязательным client.js; README/hidden files/extra subdirs/.ts/maps отклоняются.
Modules не исполняются и не компилируются. Library packer ограничивает opened reads,
aggregate/entry/encoded ZIP bytes и проверяет результат прежним inspector.

Output создаётся только после validation через create_new: existing file/symlink
сохраняется. Default `<id>-<version>.dndplugin` — рядом с canonical source directory,
в том числе для `pack-source .`. Ошибки аргументов/input/output дают ненулевой exit
без success summary. Write/flush failure — best-effort cleanup нового artifact, без
обещания atomic publication/durability. Tree и destination кооперативные: observable
links/special files отказывают, hostile TOCTOU/root confinement не гарантируются.

Stdout: те же 11 structural summary fields, что у inspect-source, плюс output_path.
Raw source не печатается, trust_verified/executed/install_supported false. Legacy
pack и validate/sign/index не меняют whitelist/admission. Подробнее —
[контракт source3](../../docs/plugin-executable-source.md#воспроизводимая-упаковка-ev-15f).

## Подпись source-профиля3

```bash
cargo run -p dnd-plugin-tool -- sign-source --key author.pkcs8 --package source.dndplugin
```

Команда читает явно выбранный Ed25519 PKCS#8 прежним reader ключа, затем один раз
читает архив через `inspect_executable_package_file(InspectionLimits::DEFAULT)`.
После успешной проверки подписывает фактические `id`, `version`, SHA-256 исходных
archive bytes по ADR-0060. Source не нормализуется, не компилируется и не исполняется.
Key ingress остаётся прежним чтением выбранного автором файла, без новых лимитов
или гарантий для враждебной файловой системы.

Stdout — один компактный JSON с newline и ровно `id`, `version`, `sha256`, `signature`.
Это тот же detached record, что у `sign`; `signature` — 128 lower-case hex characters.
Private key и source в вывод не попадают. Команда не пишет файлов и не меняет inputs;
ошибки аргументов/ключа/структуры/лимитов дают ненулевой exit и пустой stdout.

Общий parser сохраняет прежний порядок: parse flags → required key → read key →
required package → read/inspect package. Повторные flags используют последнее значение,
значения, начинающиеся с `--`, не переосмысливаются как flags. Crypto helper общий
для `sign`, `index`, `sign-source`; прежние domain/transcript и legacy stdout/index
bytes сохранены. `index` по-прежнему принимает только декларативные пакеты 1/2.

Detached подпись можно проверить через прежние `signature::verify_plugin` и
`CatalogEntry::verify_source_package`. Создание подписи не доказывает доверие к ключу,
происхождение записи или членство в каталоге и не выдаёт execution grant. Нового
`index-source`, установки или активации нет. Сквозные сценарии и структурные отказы —
[sign_source tests](tests/sign_source.rs); фикстуры корректных stored ZIP собраны
[маленьким test helper](tests/common/mod.rs), без новой зависимости.
