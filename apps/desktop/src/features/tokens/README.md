# Инспектор токена

`TokenInspector.tsx` остаётся координатором snapshot/campaign/selection, доступных
получателю полей, шапки и секций. Серверные правила видимости и token look не меняются.

| Модуль                     | Ответственность                                           |
| -------------------------- | --------------------------------------------------------- |
| `TokenForm.tsx`            | Draft имени/rotation, свойства токена, update/delete      |
| `TokenEffect.tsx`          | Effect row, condition/duration, локальный clock и removal |
| `tokenInspectorFields.ts`  | Общие legacy BASE_FIELDS и полный порядок полей           |
| `tokenUpdateRequest.ts`    | Общая сборка update_token и тип patch из Intent           |
| `TokenInspectorPolicy.tsx` | UI campaign/token reveal/conceal и effect hints           |

У формы, каждого effect row и policy form сохраняются отдельные mutations/error/pending.
В координатор новый submit не добавлен. Форма имеет прежний key token.id:version:
данные той же версии сохраняют draft, новый id/version перемонтирует форму.
Name trim/blur/Enter/no-op, пустое имя, rounded rotation и finite guard, custom scales,
порядок/nullable disposition, visibility и DOM/ids/aria остаются прежними.
Delete вызывает mutate и сразу onDeleted/selectToken(null), не дожидаясь ack/rejection.

`tokenUpdateRequest` используется формой, policy choose и двумя context updates
`TokenList.tsx`. Шесть полей получают прежнее значение ?? null; false/0/пустая строка
сохраняются. Inspector отсутствует без переданного значения, null/объект и пустой
override не заменяются друг другом. ID/version берутся из переданного TokenDto;
trim/no-op/permissions, snapshot и callbacks остаются у вызовов. Create, delete и
remove_token_effect сохраняют прежние команды и версии.

Общие поля используются координатором и policy form в исходном порядке. GM видит
все поля; Player/Spectator используют полученный view, а старый server без него —
базовый набор. Policy read/choice/reveal/conceal/effect precedence не меняются;
нормализованный Policy выведен через Required из существующего DTO.

Каждый TokenEffect сохраняет собственный useNow: начальный null, немедленный tick
в passive effect, interval 30_000 и cleanup при unmount. Game time читает campaign
clock; real time использует Date.now/ceil/clamp. Все пять duration, locale/condition
fallback и effect.id key сохранены; глобального таймера или новых expiry правил нет.

`tokenInspectorTestSetup.tsx` переиспользуется прежними inspector и новыми form/effect
сценариями. `TokenInspector.form.test.tsx` проверяет роли, legacy fields, payload,
draft/remount, rotation/error и delete до ack. `TokenInspector.effects.test.tsx`
проверяет duration, locale, interval/cleanup и отдельные pending states. Policy и
context menu тесты сохраняют собственные mocks и проверяют полный payload/порядок.
Новые сценарии прошли до и после переноса. Ручная/native-приёмка остаётся владельцу.
