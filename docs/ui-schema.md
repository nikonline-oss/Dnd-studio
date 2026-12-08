# UI Schema v0 — проект авторского формата

Статус: **v0 согласован как authoring-формат** (EV-4.1). Исполняемая часть —
[`dnd_plugin::ui_schema`](../crates/dnd-plugin/src/ui_schema.rs): `FormV0::to_layout`
превращает форму в существующий `LayoutNode` и отказывает по имени всему, что runtime
выразить не может. Источник: [new.md](new.md),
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

## Решение EV-4.1

v0 — **авторский** формат, не второй runtime layout. Форма конвертируется в `LayoutNode`,
который клиент уже рендерит; старые декларативные пакеты не меняются и не перестают читаться.
Никаких «молча выброшенных» полей: что не выражается — отвергается с кодом.

### Матрица «элемент v0 → что делает адаптер»

| v0                                | Runtime                                                         | Код отказа                  |
| --------------------------------- | --------------------------------------------------------------- | --------------------------- |
| `input`                           | `Widget::Text`                                                  | —                           |
| `number`                          | `Widget::Number` (safe integers, ADR-0016)                      | —                           |
| `select`                          | `Widget::Select`                                                | —                           |
| `checkbox`                        | `Widget::Checkbox`                                              | —                           |
| `textarea`                        | `Widget::Textarea`                                              | —                           |
| `array-tags`                      | нет виджета                                                     | `ui_widget_unsupported`     |
| `readonly`                        | нет флага; вычисляемое значение — существующий способ           | `ui_readonly_unsupported`   |
| `options[]` (непустые)            | layout не несёт список опций                                    | `ui_options_unsupported`    |
| `visibility` ≠ `all`              | публичность решает схема листа (`visible_to_players`, ADR-0049) | `ui_visibility_unsupported` |
| `layout: grid-1-col / grid-2-col` | `LayoutNode::Grid { columns: 1 / 2 }`                           | —                           |
| `sections[]`                      | `LayoutNode::Section` с `label`                                 | —                           |
| `bind`                            | `LayoutNode::Field::path` (точечный путь)                       | `ui_invalid_bind`           |

Идентификаторы секций и полей уникальны в пределах формы (общий набор, не только внутри
секции). Пустая форма, Id с недопустимыми символами, `bind` вида `a..b` или глубже 8 сегментов
отвергаются.

### Лимиты

`MAX_SECTIONS = 32`, `MAX_FIELDS = 512`, `MAX_ID_BYTES = 128`, `MAX_BIND_SEGMENTS = 8`.
Неизвестные поля в JSON формы отвергаются (`deny_unknown_fields`), поэтому старый читатель не
«поймёт неправильно» новую форму.

### Что остаётся EV-4.2 и далее

Непустые `options`, `readonly` и не-`all` видимость — это реальные требования, но им нужен
носитель в runtime: список опций, флаг только-чтения и привязка к политике листа. Добавлять их
в `LayoutNode` без миграции формата нельзя, поэтому они отвергаются явно, а не теряются.
Round-trip JSON/YAML, редактор и рендерер — EV-4.2/4.3.

## Parser и черновик (EV-4.2, JSON)

Исполняемая часть — `dnd_plugin::ui_schema::parse`:

- `parse(text)` разбирает JSON-документ и возвращает либо `FormV0`, либо список
  `Diagnostic { path, code, message }`. Ошибки формы останавливают разбор (это не форма),
  смысловые собираются все сразу.
- `Draft::apply(text)` заменяет документ только при успехе. **Невалидная правка не
  перезаписывает корректный черновик** — это проверено тестом и мутацией.
- `to_json(form)` сериализует обратно; round-trip сохраняет id, порядок секций и полей,
  bind, visibility, options и оба языка.

### Политика unknown keys и подписей

JSON-поля формы закрыты (`deny_unknown_fields`): опечатка вида `"bnd"` — ошибка разбора,
а не молча проигнорированное поле.

Отдельно проверяется подпись: `Label` — untagged-перечисление, поэтому `{"ru": ...}` с
опечаткой в ключе разбирается как локализованная подпись **без языков**. Парсер сообщает
это как `ui_label_empty` с путём (`sections[1].title`, `...fields[0].label`,
`...options[0].label`), иначе автор видел бы пустую подпись без причины.

### YAML

YAML-часть **не реализована** в этом срезе: в Cargo.lock нет ни `serde_yaml`, ни
`serde_norway`, ни `yaml-rust`, а crates.io недоступен из этой среды (403). Свой мини-парсер
YAML писать нельзя — формат для авторов не должен зависеть от кустарного разбора. Решение о
зависимости вынесено отдельным вопросом; до него политика такая: комментарии не сохраняются,
форматирование нормализуется при появлении YAML.
