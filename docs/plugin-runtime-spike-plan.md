# Стенд runtime EV-0.2: ограниченный исследовательский срез

Статус: **конкретный план до кода**. Основание:
[контракт](plugin-runtime-contract.md), [очередь Evolution](plugin-evolution-plan.md),
карточка EV-0.2 `t-aceda9ca`. Решение о запуске фиксируется отдельным уведомлением.

## Цель и границы

Получить воспроизводимые измерения rquickjs: JS exception, interrupt deadline,
VM allocation/stack limit, fresh state и восстановление supervisor. Сравнить
thread и child-process execution на одном конечном corpus. Это dev-only tool,
не production PluginHost и не доказательство полной OS sandbox изоляции.

Добавляются только `tools/spike-plugin-runtime/`, workspace member/dependency и
обусловленные lockfile changes. В game-core/DB/protocol/Tauri/server/UI изменений
нет; пакеты1/2, RPC, кампании, authoritative RNG/store и trust model прежние.
rquickjs — только зависимость инструмента; выбрать проверенный stable release
и явно записать cargo features. Начальный кандидат0.15.0 без custom allocator;
перед добавлением сверить registry и API. Bytecode и native modules не принимаются.

## Модули

| Модуль            | Ответственность                                                                   |
| ----------------- | --------------------------------------------------------------------------------- |
| main              | Разбор ограниченных CLI mode/case, exit code и выдача отчёта                      |
| corpus            | Фиксированные JS source cases и ожидаемая категория результата                    |
| executor          | Новый Runtime/Context на вызов, лимиты, SDK restrictions, structured result       |
| worker            | Выполнение case в отдельном потоке; без CampaignDb/IPC/service handles            |
| supervisor        | Child lifetime/deadline/kill/wait, ограниченный stdout/stderr и result validation |
| report            | Версионированный JSON outcome/измерения/платформа/config, без выдуманных метрик   |
| integration tests | CLI public scenarios, ожидаемые результаты и recovery                             |

Разделять файлы по этой ответственности, без универсального job framework.
Один свежий realm на вызов; никаких сохранённых guest counters или JS handles
между запросами. Thread failures исследуются внутри disposable child: зависание
или авария исследуемого потока не должны повесить test runner/CLI supervisor.

## Corpus и гарантии измерений

| Case        | Проверяемый результат                                                                |
| ----------- | ------------------------------------------------------------------------------------ |
| healthy     | Предсказуемое простое значение; latency отдельно от process startup                  |
| exception   | Guest error, затем исправный вызов работает                                          |
| loop        | Interrupt по wall deadline; parent deadline — независимая страховка                  |
| recursion   | Ограниченный отказ стека, не бесконечный тест                                        |
| memory      | Лимит VM allocations с выбранным allocator; вывод не приравнивается к RSS            |
| output      | Ограничение guest result/pipe bytes до JSON parse                                    |
| forbidden   | Нет предоставленных network/FS/native modules/timers; Date/random запрещены в стенде |
| fresh-state | Два вызова не разделяют изменённые globals/closure state                             |
| worker-exit | Parent видит неожиданный exit и способен выполнить следующий healthy                 |
| deadline    | Намеренно задержанный worker останавливается parent, затем reaped                    |

Если недоступна RSS/CPU метрика, писать null/unsupported с пояснением, а не
заменять elapsed wall time показателем CPU. Порог100ms/50MB из new.md не объявлять
доказанным без измерения; test thresholds допускают startup/platform overhead.

Parent запускает только собственный helper с известными case/mode аргументами,
очищает environment, не передаёт секреты/пользовательские пути, закрывает stdin,
читает ограниченные output pipes. Внешний timeout включает kill+wait; reader
threads завершаются после закрытия child pipes. Нельзя потерять child/zombie
после ошибки parse/pipe/timeout. Guest не управляет shell command, FS loader или
именем исполняемого файла. Опасные memory/loop cases не исполняются без внешнего
supervisor deadline.

## Проверки и результат

1. До изменений сохранить HEAD/dependency tree, существующий baseline уже62
   tests. Новые tests проверяют CLI outcomes, recovery и отсутствие общего JS state.
2. Сначала bounded happy/error path, затем hostile cases, затем measurements.
   Нельзя выдавать все guest exceptions за успешное прохождение memory/stack quota.
3. Проверить `cargo fmt`, Clippy, targeted tool tests, crate boundaries и неизменность
   dependency tree production crates; cargo features/lock changes перечислить.
4. Один полный CI+desktop build на законченный срез, коммит/hash в карточке,
   статус verify. Linux результаты не объявляются проверкой Windows/macOS/native UI.
5. Опубликовать отчёт с точной командой/config/platform, corpus outcomes и
   ограничениями. Исследование может закончиться no-go; не подключать executor
   к игре автоматически по зелёным unit tests.

Вне этого среза: очередь/мультиплексирование production host, staged authoritative
store/effects/RNG, no-op receipt fix, offline/Safe Mode integration, signature и
executable package format. Их acceptance уже описан в контракте и EV-* tasks;
стенд не подменяет реализацию этих гарантий. Если возникнет необходимость
расширить эти границы — новое конкретное уведомление до такой правки.
