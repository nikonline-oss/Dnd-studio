# UI Schema v0 — проект авторского формата

Статус: **предложение**, EV-4.1. Источник: [new.md](new.md),
очередь: [Evolution](plugin-evolution-plan.md). Это не новый принятый wire-format
и не замена текущих JSON Schema / LayoutNode / SheetNode.

## Данные из предложения

| Узел       | Поля и ожидаемая роль                                                               |
| ---------- | ----------------------------------------------------------------------------------- |
| Form       | `id`, `layout`: grid-1-col/grid-2-col, `sections[]`                                 |
| Section    | `id`, `title`, `fields[]`                                                           |
| Field      | `id`, `label`, `bind`, `ui`, `visibility[]`, `options?`, `validation?`, `readonly?` |
| Bind       | Путь в sheet JSON, например stats.hp.current; точная грамматика ещё не утверждена   |
| Visibility | Примеры [all] либо [gm,owner]; owner — отношение владения, не новая роль сессии     |
| Validation | min/max/required для UI; серверная проверка схемы остаётся обязательной             |

Кандидаты виджетов из всех версий текста: input, number, select, checkbox,
textarea, array-tags, readonly; дополнительно упомянуты Array, Grid-Section и
«Ссылка на предмет». Список, значения по умолчанию и поддержка item references
должны быть едиными после EV-4.1, а не зависеть от конкретной страницы источника.

Пример **авторского черновика**, не принимаемый нынешним загрузчиком как layout:

```json
{
  "id": "sheet.example.character",
  "layout": "grid-2-col",
  "sections": [
    {
      "id": "stats",
      "title": "Stats",
      "fields": [
        {
          "id": "hp",
          "label": "HP",
          "bind": "stats.hp",
          "ui": "number",
          "visibility": ["all"]
        }
      ]
    }
  ]
}
```

Имена HP и example относятся к данным примера; ядро не знает этой характеристики.

## Что зафиксировать до parser/renderer

- Адаптер авторской схемы в существующий layout либо новая версия runtime layout;
  таблица соответствия grid/section/field/computed/list и поведения старых пакетов.
- RU/EN Label вместо потери второго языка; область уникальности id и ограничения
  глубины/длины/количества узлов. Поведение unknown properties — явное.
- Readonly: widget либо flag, их совместимость, вычисляемый источник и запрет записи.
  Select: тип option/value, пустой выбор, enum и schema validation. Number: safe
  integers по ADR-0016. Arrays/tags и ссылки на предметы — отдельные типовые кейсы.
- Bind: безопасный доступ к вложенным данным, разрешённые пути и проверка типа;
  ошибки отображаются с указанием поля, не теряют предыдущий корректный документ.
- Visibility: матрица gm/co_gm/owner/other-player/spectator, отсутствие данных в
  фактическом payload по ADR-0049. Скрыть input в React недостаточно.
- JSON как runtime representation; YAML как вариант authoring. Отсутствие layout
  координат в примере и требование сохранять grid coords в источнике согласовать
  до DnD. Round-trip сохраняет семантику id/order/bind/visibility/options/localization;
  требование сохранять YAML comments/format определяется отдельно.

EV-4.2 реализует parser/adapter/round-trip и диагностирует невалидные документы;
EV-4.3 — renderer и авторитетную видимость. EV-4.4/4.5 добавляют canvas/inspector
к одному draft model, а не к отдельным несогласованным копиям JSON/YAML.
