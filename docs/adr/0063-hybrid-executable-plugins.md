# 0063. Гибридные исполняемые плагины — предложение

- Статус: **Предложено, не принято**
- Дата: 2026-12-01
- Источник: [new.md](../new.md)
- План и карточки: [Evolution](../plugin-evolution-plan.md)

## Контекст

Владелец предлагает authoring TypeScript-триггеров, отдельную Studio, SDK,
расширенный журнал/replay/void и новое представление форм. Текущее приложение
уже исполняет декларативные механики по ADR-0023 и сохраняет атомарные события;
тезис источника об отсутствии кода к репозиторию не относится.

Номер 0062 уже принадлежит инвентарю. Формат пакетов 2 тоже существует;
исполняемые пакеты нельзя без согласования выдавать за прежний декларативный v2.

## Предлагаемое направление

Сохранить декларативные manifest/schema/assets и совместимость существующих
пакетов, добавить ограниченный host для собранного JS. Исследовать rquickjs,
отдельный thread/process, bounded очередь, лимиты и типизированный host API.
Системные правила остаются в плагине, авторитет — в одинаковом локальном/серверном
pipeline. Store writes и host effects сначала проходят проверку, затем один
атомарный commit-before-broadcast; прямого доступа JS к CampaignDb нет.

Это направление **не отменяет** пока ADR-0001/0005/0023 и CLAUDE.md §9.
Окончательный выбор границы runtime и гарантий изоляции должен явно перечислить,
какие пункты заменяются, как проверяется совместимость и как откатывается активация.

## Решения до реализации

- Место runtime относительно чистого ядра, session-server и Tauri; роль client.ts.
- Уровень изоляции/ресурсы и переносимость; thread/catch_unwind не достаточное
  основание считать безопасными все native crashes и исчерпание памяти.
- Версия исполняемого формата и feature negotiation; v1/v2 legacy fixtures.
- Обобщённый SDK вместо системных HP/AC в host, доверие и permissions.
- Event envelope/provenance, приватность, staged effects и однократный RNG audit.
- Точные контракты replay/миграций и activation policy после исследования.

Детальные альтернативы/границы/проверки — EV-0.1–0.3 на доске. Ни один пункт
не объявляется реализованным или согласованным только после публикации ADR.

## Техническая подготовка EV-0.1

[Контракт runtime](../plugin-runtime-contract.md) связывает предложение с текущими
entrypoints, фазами submit/commit, legacy baseline и критериями стенда EV-0.2.
В нём отдельно разобраны RNG до commit, пустой accepted batch без durable receipt,
Safe Mode до pending materialization, late results и несохранённый VM heap.
Техническая рецензия этого документа не принимает продуктовые решения и не
разрешает автоматически интегрировать executor в действующую кампанию.

Направления очередности, совместимости инвентаря и матрицы void согласованы
делегированными ответами: [журнал решений](../plugin-evolution-decisions.md).
Первый dev-only стенд и его ограничения: [отчёт](../plugin-runtime-spike-report.md).

Модель и границы будущей защиты: [security contract](../plugin-runtime-security.md),
[adversarial catalogue](../plugin-runtime-security-cases.md). Это согласование
требований EV-0.3 без реализации OS sandbox/новых grant API. ADR целиком остаётся
предложением до реализации/приёмки отдельных последующих контрактов.

## Структурная инспекция source-профиля 3

По `n-2a5f1f4c33c7`, `t-56c96130` реализуется отдельный
[узкий inspector](../plugin-executable-source.md) content manifest и фиксированных
JS sources. Это не новый install/runtime путь: legacy formats 1/2 сохраняются,
source остаётся данными, результат не имеет install conversion. Полный hybrid3,
SDK/grants/OS isolation/activation и итоговая приёмка ADR этим подсрезом не закрыты.

`t-74871dbc` / `n-1386d123efb9` добавляет к инспекции файловый API и отдельную
CLI-команду. Source остаётся данными; legacy signing/install и статус всего ADR
не меняются. [Команды и границы](../../tools/plugin-tool/README.md).

`t-9fe9f1f7` / `n-87473b85b757` добавляет `CatalogEntry::verify_source_package`:
прежний криптографический префикс ADR-0060, затем source3-инспектор и сверка
`id`/`version`/`kind`. Это diagnostic verification, а не происхождение записи,
членство в каталоге, evidence или execution grant; старый `verify_package`
и install-политика не меняются.

## Упаковка прежнего inspect-only профиля

EV-1.5f (`t-66bdc268`, `n-943804254309`) добавляет reproducible pack-source для
[того же узкого content source3](../plugin-executable-source.md). Bounded directory
reads и capped ZIP writer завершаются прежним inspector над финальными bytes;
source не нормализуется, не исполняется и не превращается в install DTO. Legacy
pack1/2 bytes и loader admission сохранены. Это authoring artifact path, не принятие
hybrid3 целиком, не SDK/grant/OS gate и не разрешение активации.

EV-1.5g (`t-0abe9e99`, `n-c058584cc20c`) завершает ограниченный offline authoring
сценарий pack-source → sign-source → existing library verification. Новый CLI
сначала инспектирует source3, затем подписывает фактические id/version/archive hash
прежним ADR-0060; общая signing grammar/crypto сохраняет legacy contracts. Detached
record не становится trusted publisher evidence или execution grant; index/installer
по-прежнему source3 не принимают. Статус полного ADR остаётся «Предложено».
