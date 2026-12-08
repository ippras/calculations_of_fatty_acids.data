# fatty_acid_quanta

Добавляет в CSV колонку с квантами: свёртка профилей жирных кислот по
`fatty_acid_convolution_spec.md` (версия 3.3).

## Запуск

```
cargo run --release -- data.csv --axis unsaturated_bonds --window-scheme classes --quanta-count 4 -o out.csv
cargo test
```

## Параметры

| Параметр                        | Значения                                                                 | По умолчанию |
| ------------------------------- | ------------------------------------------------------------------------ | ------------ |
| `--axis`                        | `chain_length` (nCFA), `unsaturated_bonds` (nUFA), `omega_position` (UFA-n), `delta_position` (UFA+n) | обязательно  |
| `--window-scheme`               | `identity`, `classes` (SCFA/MCFA/LCFA/VLCFA для `chain_length`, SFA/MUFA/PUFA для `unsaturated_bonds`) | `identity`   |
| `--quanta-count`                | целое N ≥ 1 (2, 4, 8, …)                                                 | 4            |
| `--column-format`               | `ron` или `compact` (вид значения в новой колонке)                       | `ron`        |
| `--column-name`                 | имя новой колонки                                                        | `Quanta`     |
| `--fatty-acid-column`           | колонка с кислотой (RON)                                                 | `FattyAcid`  |
| `--value-column`                | колонка со значением                                                     | `Value`      |
| `--profile-columns`             | колонки ключа профиля через запятую                                      | все, кроме кислоты, значения и игнорируемых |
| `--ignore-columns`              | колонки вне ключа профиля                                                | `Label`      |
| `--chain-length-class-maximums` | верхние границы SCFA, MCFA, LCFA                                         | `5,12,21`    |
| `--minimum-unsaturated-share`   | для осей позиций, %                                                      | `10`         |

Входной файл `-` читается из стандартного ввода, без `-o` результат пишется
в стандартный вывод. Несколько слоёв получаются последовательными запусками:
выход одного запуска подаётся на вход следующему с другим `--column-name`.

## Формат результата

Кванты считаются отдельно для каждого профиля (строки с одинаковым ключом,
например одинаковые `Lipid` и `Method`). Состояние профиля целиком — группы
с ненулевым числом квантов в естественном порядке и число `N` — пишется
в новую колонку RON и одинаково во всех строках профиля:

```
(quanta_count:4,groups:[(group:UnsaturationClass(Saturated),quanta:1),(group:UnsaturationClass(Monounsaturated),quanta:2),(group:UnsaturationClass(Polyunsaturated),quanta:1)])
```

С `--column-format compact` значение записывается кратко, в нотации
спецификации `{группа}:{кванты}/{N}`, группы через пробел:

```
SFA:1/4 MUFA:2/4 PUFA:1/4
```

Имена групп: `{n}CFA`, `SCFA`, `MCFA`, `LCFA`, `VLCFA`, `{n}UFA`, `SFA`,
`MUFA`, `PUFA`, `UFA-{n}`, `UFA+{n}`.

Сумма квантов по группам равна `quanta_count`. Строки без значения и
насыщенные кислоты на осях позиций в расчёте не участвуют, но получают то же
состояние, потому что принадлежат профилю.

Ячейки пустые у всего профиля, если состояния нет: ненасыщенных меньше
`--minimum-unsaturated-share` (оси позиций) или сумма значений равна нулю.

## Допущения

- Профиль — строки с одинаковыми значениями всех колонок, кроме кислоты,
  значения и `Label`. Значения нормируются на сумму внутри профиля, поэтому
  суммы 3, 2 и 1 для `Triacylglycerol([1,2,3])`, `([1,3])`, `([2])` не мешают.
- Колонка кислоты — список из одной кислоты. Из связи используется только
  `position` (Δ-положение от карбоксильного конца), поле `kind` пропускается.
- `omega_position`: `n = chain_length − max(position)`; `delta_position`:
  `n = min(position)`. Положения берутся явные, допущение о метиленовом
  чередовании не нужно.
- Типы `FattyAcid` и `UnsaturatedBond` в `src/fatty_acid.rs` — локальное
  зеркало; их можно заменить типами из основного проекта.
