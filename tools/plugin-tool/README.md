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

| Файл                                       | Ответственность                                                     |
| ------------------------------------------ | ------------------------------------------------------------------- |
| [main.rs](src/main.rs)                     | Dispatcher, exit code и help                                        |
| [validate.rs](src/validate.rs)             | Прежний validation loop и текстовая сводка                          |
| [pack.rs](src/pack.rs)                     | Команда упаковки 1/2                                                |
| [signing.rs](src/signing.rs)               | Генерация/чтение ключа и подпись; reader ключа общий для sign/index |
| [catalog.rs](src/catalog.rs)               | Сборка и подпись индекса                                            |
| [published_at.rs](src/published_at.rs)     | UTC timestamp и календарное преобразование                          |
| [inspect_source.rs](src/inspect_source.rs) | File inspection command и JSON-сводка без source dump               |

Старые CLI regression tests — [cli.rs](tests/cli.rs), новые blackbox-сценарии —
[inspect_source.rs](tests/inspect_source.rs). Два frozen ZIP artifacts и их точный
воспроизводимый recipe — [fixtures](tests/fixtures/README.md), без новой зависимости.
