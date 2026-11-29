"""Восстанавливает строки sn-1,2,3 в CSV суммированием sn-1, sn-2 и sn-3.

Для каждой комбинации метаданных, если строки sn-1,2,3 ещё нет:
    Value(1,2,3) = Value(1) + Value(2) + Value(3)

Метод (Method) может различаться между позициями: если для каждой позиции
найдена ровно одна запись, значения суммируются независимо от Method.
Ошибка возникает, если для одной и той же позиции одной и той же комбинации
метаданных найдены записи с разными Method — автоматически выбрать одну нельзя.

Пустые или нечисловые значения (например, EPSILON), а также отсутствующие
строки отдельных позиций принимаются за 0. Значения не округляются и
нормализация не выполняется. Уже существующие строки sn-1,2,3 сохраняются.
"""

from __future__ import annotations

import csv
import os
import sys
import tempfile
from decimal import Decimal, InvalidOperation
from pathlib import Path
from typing import Optional


SN_COLUMN = "StereospecificNumbers"
VALUE_COLUMN = "Value"
METHOD_COLUMN = "Method"
TOTAL_SN = "1,2,3"
POSITIONS = ("1", "2", "3")


def _to_decimal(value: Optional[str]) -> Optional[Decimal]:
    """Преобразует значение CSV в Decimal; пустое/EPSILON -> None."""
    if value is None:
        return None

    cleaned = str(value).strip()
    if not cleaned:
        return None

    # На случай десятичной запятой в отдельных файлах.
    cleaned = cleaned.replace(" ", "").replace(",", ".")
    try:
        number = Decimal(cleaned)
    except InvalidOperation:
        return None

    return number if number.is_finite() else None


def _sum_decimals(values: list[Decimal]) -> Decimal:
    """Суммирует Decimal точно, не ограничивая число знаков контекстом."""
    if not values:
        return Decimal("0")

    exponent = min([value.as_tuple().exponent for value in values] + [0])

    def to_scaled_integer(value: Decimal) -> int:
        sign, digits, value_exponent = value.as_tuple()
        coefficient = int("".join(str(digit) for digit in digits)) if digits else 0
        if sign:
            coefficient = -coefficient
        return coefficient * (10 ** (value_exponent - exponent))

    coefficient = sum(to_scaled_integer(value) for value in values)
    sign = 1 if coefficient < 0 else 0
    digits = tuple(int(char) for char in str(abs(coefficient))) if coefficient else (0,)
    return Decimal((sign, digits, exponent))


def _format_decimal(value: Decimal) -> str:
    """Форматирует Decimal полностью, не округляя; убирает только лишние нули."""
    text = format(value, "f")
    if "." in text:
        text = text.rstrip("0").rstrip(".")
    return text or "0"


def restore_sn123(input_path: str | Path) -> Path:
    """Добавляет отсутствующие строки sn-1,2,3 как сумму позиций 1, 2 и 3.

    Сопоставление выполняется по всем колонкам, кроме StereospecificNumbers,
    Value и Method. Method проверяется отдельно внутри каждой позиции:
    разные методы в разных позициях допустимы, но две записи одной позиции
    с разными Method делают выбор неоднозначным.
    """
    source = Path(input_path).expanduser().resolve()
    if not source.is_file():
        raise FileNotFoundError(f"Файл не найден: {source}")

    with source.open("r", encoding="utf-8-sig", newline="") as file:
        reader = csv.DictReader(file)
        fieldnames = reader.fieldnames
        if not fieldnames:
            raise ValueError("CSV-файл пустой или не содержит заголовка.")

        missing_columns = [
            column
            for column in (SN_COLUMN, METHOD_COLUMN, VALUE_COLUMN)
            if column not in fieldnames
        ]
        if missing_columns:
            raise ValueError(
                "В CSV отсутствуют обязательные колонки: "
                + ", ".join(missing_columns)
            )

        rows = list(reader)

    # Method намеренно исключён из ключа: данные разных позиций могут быть
    # получены разными методами, но относиться к одной и той же записи TAG.
    identity_key_columns = [
        column for column in fieldnames
        if column not in {SN_COLUMN, VALUE_COLUMN, METHOD_COLUMN}
    ]

    def make_key(row: dict[str, str], columns: list[str]) -> tuple[str, ...]:
        return tuple((row.get(column) or "").strip() for column in columns)

    # Наличие TAG проверяется независимо от Method: не создаём второй агрегат,
    # если для этой записи уже существует 1,2,3 любого происхождения.
    existing_total_keys = {
        make_key(row, identity_key_columns)
        for row in rows
        if (row.get(SN_COLUMN) or "").strip() == TOTAL_SN
    }

    # Структура: одна запись TAG -> позиция -> все строки этой позиции.
    position_rows: dict[
        tuple[str, ...], dict[str, list[dict[str, str]]]
    ] = {}
    for row in rows:
        position = (row.get(SN_COLUMN) or "").strip()
        if position not in POSITIONS:
            continue

        key = make_key(row, identity_key_columns)
        positions_for_key = position_rows.setdefault(key, {})
        positions_for_key.setdefault(position, []).append(row)

    if not position_rows and not existing_total_keys:
        raise ValueError("В файле не найдены строки sn-1, sn-2 или sn-3.")

    # Сначала выполняем полную проверку неоднозначностей по всему файлу.
    # Пока проверка не завершена успешно, новые строки не формируются и файл
    # результата не создаётся/не перезаписывается.
    ambiguity_errors: list[str] = []
    groups_already_had_total = 0

    for identity_key, positions_for_key in position_rows.items():
        # Если агрегат уже существует с любым Method, расчёт этой группы не нужен.
        if identity_key in existing_total_keys:
            groups_already_had_total += 1
            continue

        for position, candidates in positions_for_key.items():
            methods = {
                (candidate.get(METHOD_COLUMN) or "").strip()
                for candidate in candidates
            }
            if len(methods) > 1:
                method_list = ", ".join(
                    sorted(method or "(пусто)" for method in methods)
                )
                template = candidates[0]
                details = ", ".join(
                    f"{column}={template.get(column, '')}"
                    for column in identity_key_columns
                )
                ambiguity_errors.append(
                    f"sn-{position}: разные Method ({method_list}); {details}"
                )

    if ambiguity_errors:
        preview = "\n".join(
            f"  {index}. {message}"
            for index, message in enumerate(ambiguity_errors, 1)
        )
        raise ValueError(
            "Обнаружены неоднозначные позиции. Обработка CSV отменена: "
            "не создано ни одной новой строки, выходной файл не записан.\n"
            + preview
        )

    # Только после успешной проверки всех групп рассчитываем новые строки.
    calculated_rows: list[dict[str, str]] = []
    missing_position_rows = 0
    empty_or_nonnumeric_values = 0
    duplicate_same_method_rows = 0
    conflicting_same_method_groups = 0

    for identity_key, positions_for_key in position_rows.items():
        if identity_key in existing_total_keys:
            continue

        selected_rows: dict[str, dict[str, str]] = {}
        for position, candidates in positions_for_key.items():
            # Если Method одинаковый, дубликат не создаёт неоднозначности.
            # Берём первую строку CSV, остальные не суммируем.
            first = candidates[0]
            if len(candidates) > 1:
                duplicate_same_method_rows += len(candidates) - 1
                candidate_values = {
                    (candidate.get(VALUE_COLUMN) or "").strip()
                    for candidate in candidates
                }
                if len(candidate_values) > 1:
                    conflicting_same_method_groups += 1
            selected_rows[position] = first

        values: list[Decimal] = []
        for position in POSITIONS:
            position_row = selected_rows.get(position)
            if position_row is None:
                missing_position_rows += 1
                values.append(Decimal("0"))
                continue

            value = _to_decimal(position_row.get(VALUE_COLUMN))
            if value is None:
                empty_or_nonnumeric_values += 1
                values.append(Decimal("0"))
            else:
                values.append(value)

        total_value = _sum_decimals(values)

        # Шаблон берём из первой доступной позиции. Это новый расчёт,
        # поэтому Method агрегата всегда Calculated(External).
        template_row = next(iter(selected_rows.values()))
        new_row = dict(template_row)
        new_row[SN_COLUMN] = TOTAL_SN
        new_row[VALUE_COLUMN] = _format_decimal(total_value)
        if METHOD_COLUMN in fieldnames:
            new_row[METHOD_COLUMN] = "Calculated(External)"
        calculated_rows.append(new_row)

    output_path = source.with_name(source.stem + "_with_1_2_3.csv")

    # Атомарная запись: сначала полностью записываем временный файл, затем
    # заменяем итоговый. При ошибке записи частичный CSV не остаётся.
    temp_path: Optional[Path] = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w",
            encoding="utf-8-sig",
            newline="",
            dir=source.parent,
            prefix=f".{output_path.name}.",
            suffix=".tmp",
            delete=False,
        ) as file:
            temp_path = Path(file.name)
            writer = csv.DictWriter(file, fieldnames=fieldnames, extrasaction="ignore")
            writer.writeheader()
            writer.writerows(rows)
            writer.writerows(calculated_rows)
        os.replace(temp_path, output_path)
        temp_path = None
    finally:
        if temp_path is not None:
            try:
                temp_path.unlink(missing_ok=True)
            except OSError:
                pass

    print("\nВосстановление завершено.")
    print(f"Групп с исходными позициями sn-1/sn-2/sn-3: {len(position_rows)}")
    print(f"Групп, в которых sn-1,2,3 уже существовал: {groups_already_had_total}")
    print(f"Добавлено строк sn-1,2,3: {len(calculated_rows)}")
    print(
        "Отсутствующих строк отдельных позиций (принято за 0): "
        f"{missing_position_rows}"
    )
    print(f"Пустых/нечисловых значений (принято за 0): {empty_or_nonnumeric_values}")
    print(
        "Повторных строк с тем же Method (лишние строки не суммировались): "
        f"{duplicate_same_method_rows}"
    )
    print(f"Групп с разными Value при одинаковом Method (использована первая строка): {conflicting_same_method_groups}")
    print("Разные Method в разных позициях допускаются; ошибка только при разных Method внутри одной позиции.")
    print("При любой неоднозначности во всём CSV-файле результат не создаётся и не перезаписывается.")
    print("Новые агрегаты помечены Calculated(External); округление и нормализация не выполнялись.")
    print(f"Сохранено: {output_path}")

    return output_path


def choose_csv_files() -> tuple[str, ...]:
    """Открывает окно для выбора одного или нескольких CSV-файлов."""
    try:
        import tkinter as tk
        from tkinter import filedialog
    except ImportError as exc:
        raise RuntimeError(
            "Не удалось загрузить tkinter — окно выбора файлов недоступно. "
            "Передайте пути к CSV-файлам аргументами командной строки."
        ) from exc

    root = tk.Tk()
    root.withdraw()
    try:
        root.attributes("-topmost", True)
    except tk.TclError:
        pass

    try:
        selected = filedialog.askopenfilenames(
            parent=root,
            title="Выберите CSV-файлы для восстановления sn-1,2,3",
            filetypes=[("CSV-файлы", "*.csv"), ("Все файлы", "*.*")],
        )
    finally:
        root.destroy()

    return tuple(selected)


def main() -> None:
    # Можно передать несколько путей аргументами; без аргументов откроется
    # окно, в котором можно выделить сразу несколько CSV-файлов.
    input_paths = sys.argv[1:] if len(sys.argv) > 1 else choose_csv_files()
    if not input_paths:
        print("Файлы не выбраны. Расчёт отменён.")
        return

    successful: list[tuple[str, Path]] = []
    failed: list[tuple[str, str]] = []

    for input_path in input_paths:
        print(f"\n{'=' * 70}\nОбработка файла: {input_path}")
        try:
            output_path = restore_sn123(input_path)
            successful.append((input_path, output_path))
        except Exception as exc:
            failed.append((input_path, str(exc)))
            print(f"\nОшибка при обработке {input_path}: {exc}", file=sys.stderr)
            # Продолжаем обработку остальных выбранных файлов.

    print("\n\nИТОГ ОБРАБОТКИ")
    print(f"Успешно: {len(successful)} из {len(input_paths)}")
    print(f"С ошибками: {len(failed)} из {len(input_paths)}")

    for input_path, output_path in successful:
        print(f"\nГотово: {input_path}\n  Результат: {output_path}")

    for input_path, error in failed:
        print(f"\nОшибка: {input_path}\n  {error}", file=sys.stderr)

    # Показываем единое итоговое окно, а не отдельное окно для каждого файла.
    try:
        import tkinter as tk
        from tkinter import messagebox

        root = tk.Tk()
        root.withdraw()
        summary_lines = [
            f"Обработано файлов: {len(input_paths)}",
            f"Успешно: {len(successful)}",
            f"С ошибками: {len(failed)}",
        ]
        if successful:
            summary_lines.append("\nСозданные файлы:")
            summary_lines.extend(str(output_path) for _, output_path in successful)
        if failed:
            summary_lines.append("\nОшибки:")
            summary_lines.extend(f"{path}: {error}" for path, error in failed)

        message = "\n".join(summary_lines)
        if failed:
            messagebox.showwarning("Восстановление завершено с ошибками", message, parent=root)
        else:
            messagebox.showinfo("Восстановление завершено", message, parent=root)
        root.destroy()
    except Exception:
        # Итог уже выведен в консоль; отсутствие GUI не мешает расчёту.
        pass

    if failed:
        sys.exit(1)


if __name__ == "__main__":
    main()
