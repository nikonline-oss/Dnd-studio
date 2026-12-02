# dnd-net

Клиент сервера сессий (ADR-0022) и подписанного каталога плагинов.

**Разрешённые зависимости (внутренние):** `dnd-protocol`, `dnd-plugin`
(проверка каталога и пакетов). В тестах также `dnd-session-server`,
`dnd-db`, `dnd-game-core` — тесты идут против настоящего сервера в том же процессе.

- `HttpClient` — создание сессии (host token + архив кампании), вход по `gm_key` или коду доступа,
  остановка, экспорт, ассеты (хэш содержимого проверяется).
- `Connection` — WS с реконнектом (backoff 1→30 с) и ping каждые 15 с; соединение мертво после 45 с
  тишины. Ответы сопоставляются с intents (`accepted` / `rejected`).
  - Офлайн ждут только чат (младше 5 мин) и движения токенов, не больше 100 штук. Остальное сразу
    получает `Offline`.
  - После реконнекта приходит снапшот, затем уходит очередь.
  - Неподтверждённые intents повторяются с тем же `intent_id`, если им можно ждать, иначе — ошибка
    `ConnectionLost`; вслепую они не переигрываются (CLAUDE.md §7).
- TLS — rustls с провайдером ring и системными сертификатами, как у Tauri.

## Каталог и ограничение получаемых данных

`CatalogClient::new` использует `CatalogLimits::default()`:

| Данные                         | Предел по умолчанию         |
| ------------------------------ | --------------------------- |
| index.json                     | 16 MiB                      |
| index.sig                      | 4 KiB (сырые байты до trim) |
| Архив пакета и его cache entry | 256 MiB                     |

`with_limits(CatalogLimits { ... })` явно задаёт другие бюджеты в Rust; IPC/UI
настройки этим изменением не добавляются. Нулевой бюджет разрешает только пустое
тело, `u64::MAX` не переполняет арифметику. Loader независимо сохраняет свои
PackageLimits: большой transfer cap не разрешает недопустимый пакет.

Внутренний `bounded_body.rs` переиспользуется каталогом и
`HttpClient::plugin_package`: Content-Length даёт ранний отказ, фактические chunks
считаются до добавления в накопленный Vec. Память не резервируется по header.
Это ограничение накопленных bytes, не обещание общего RSS или отсутствия
внутренних transport buffers. Status/error parsing остаётся у вызывающего кода:
каталог сообщает прежний Http error и новый существующий `too_large` для cap;
session package сохраняет Protocol message при превышении256MiB.

Cache читается одним открытым File: metadata — лишь ранний отказ, далее действует
bounded take(limit+1), включая рост файла после metadata. Read error/corruption/
oversize становятся cache miss. Hash/signature/manifest проверяются до записи
partial/final; отказ загрузки не уничтожает предыдущий cache. Схема имён и
существующая partial/rename concurrency policy не перепроектируются.

Подпись index проверяется перед parse; пакет — hash→signature→loader, cache hit
вновь проверяется. Ограничение не выдаёт execution grant и не меняет revoke policy.
General checked-error bodies, asset/export и WS имеют отдельные правила и этим
срезом не ограничиваются.

Public tests используют общие `tests/common/http.rs` и catalog fixtures:
header-only early rejection, exact/cap+1, chunked/no length, zero/large caps,
transport truncation, cache fallback/replacement/preservation и session package
error/hash semantics. Размеры тестовых тел малы; ответы с большим объявленным
Content-Length проверяются без выделения сотенMiB.
