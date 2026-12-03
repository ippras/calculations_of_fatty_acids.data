"""Восстанавливает строки sn-1,2,3 в CSV, суммируя значения sn-1, sn-2 и sn-3.

Для каждой комбинации метаданных, если строки sn-1,2,3 ещё нет:
    Value(1,2,3) = Value(1) + Value(2) + Value(3)

Пустые или нечисловые значения (например, EPSILON), а также отсутствующие
строки отдельных позиций принимаются за 0. Значения не округляются и
нормализация не выполняется. Уже существующие строки sn-1,2,3 сохраняются.
"""

from __future__ import annotations

import csv
import sys
from decimal import Decimal, InvalidOperation
from pathlib import Path
from typing import Optional


SN_COLUMN = "StereospecificNumbers"
VALUE_COLUMN = "Value"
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

    Позиции сопоставляются с учётом всех метаданных, включая Method, чтобы
    не смешивать данные разных методов. Однако при проверке наличия готовой
    строки 1,2,3 колонка Method не учитывается: уже существующая строка TAG
    любого метода предотвращает создание второго агрегата.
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
            column for column in (SN_COLUMN, VALUE_COLUMN) if column not in fieldnames
        ]
        if missing_columns:
            raise ValueError(
                "В CSV отсутствуют обязательные колонки: "
                + ", ".join(missing_columns)
            )

        rows = list(reader)

    # Для сопоставления позиционных строк Method учитывается: нельзя
    # складывать sn-1/sn-2/sn-3, полученные разными методами.
    position_key_columns = [
        column for column in fieldnames if column not in {SN_COLUMN, VALUE_COLUMN}
    ]
    # Для проверки уже существующего TAG Method исключается. Иначе один и тот
    # же Triacylglycerol мог бы присутствовать дважды: Experimental и
    # Calculated(Internal).
    identity_key_columns = [
        column for column in fieldnames
        if column not in {SN_COLUMN, VALUE_COLUMN, "Method"}
    ]

    def make_key(row: dict[str, str], columns: list[str]) -> tuple[str, ...]:
        return tuple((row.get(column) or "").strip() for column in columns)

    existing_total_keys = {
        make_key(row, identity_key_columns)
        for row in rows
        if (row.get(SN_COLUMN) or "").strip() == TOTAL_SN
    }

    # Для каждой комбинации метаданных и Method храним строки позиций.
    position_rows: dict[tuple[str, ...], dict[str, dict[str, str]]] = {}
    for row in rows:
        position = (row.get(SN_COLUMN) or "").strip()
        if position not in POSITIONS:
            continue

        key = make_key(row, position_key_columns)
        positions_for_key = position_rows.setdefault(key, {})
        if position in positions_for_key:
            raise ValueError(
                f"Найдено несколько строк sn-{position} с одинаковыми метаданными. "
                "Нельзя однозначно восстановить sn-1,2,3. Проверьте дубликаты для: "
                + ", ".join(
                    f"{column}={row.get(column, '')}" for column in position_key_columns
                )
            )
        positions_for_key[position] = row

    if not position_rows and not existing_total_keys:
        raise ValueError("В файле не найдены строки sn-1, sn-2 или sn-3.")

    calculated_rows: list[dict[str, str]] = []
    groups_already_had_total = 0
    missing_position_rows = 0
    empty_or_nonnumeric_values = 0

    generated_identity_keys: set[tuple[str, ...]] = set()

    for key, positions_for_key in position_rows.items():
        # TAG уже существует при любых значениях Method — второй агрегат
        # для той же комбинации остальных метаданных не создаём.
        template_row = next(iter(positions_for_key.values()))
        identity_key = make_key(template_row, identity_key_columns)
        if identity_key in existing_total_keys:
            groups_already_had_total += 1
            continue

        # Если для одной и той же записи есть позиционные данные сразу с
        # несколькими Method, выбор источника неоднозначен. Не создаём
        # дублирующиеся Calculated(Internal) строки и просим проверить данные.
        if identity_key in generated_identity_keys:
            raise ValueError(
                "Для одной комбинации метаданных найдены позиционные строки "
                "с несколькими значениями Method, но отсутствует строка 1,2,3. "
                "Нельзя однозначно выбрать источник для суммирования. Проверьте: "
                + ", ".join(
                    f"{column}={template_row.get(column, '')}"
                    for column in identity_key_columns
                )
            )

        values: list[Decimal] = []
        for position in POSITIONS:
            position_row = positions_for_key.get(position)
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

        # Используем одну из исходных строк как шаблон. Сама сумма является
        # расчётной, поэтому Method новой строки — Calculated(Internal).
        new_row = dict(template_row)
        new_row[SN_COLUMN] = TOTAL_SN
        new_row[VALUE_COLUMN] = _format_decimal(total_value)
        if "Method" in fieldnames:
            new_row["Method"] = "Calculated(Internal)"
        calculated_rows.append(new_row)
        generated_identity_keys.add(identity_key)

    output_path = source.with_name(source.stem + "_with_1_2_3.csv")
    with output_path.open("w", encoding="utf-8-sig", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=fieldnames, extrasaction="ignore")
        writer.writeheader()
        writer.writerows(rows)
        writer.writerows(calculated_rows)

    print("\nВосстановление завершено.")
    print(f"Групп с исходными позициями sn-1/sn-2/sn-3: {len(position_rows)}")
    print(f"Групп, в которых sn-1,2,3 уже существовал: {groups_already_had_total}")
    print(f"Добавлено строк sn-1,2,3: {len(calculated_rows)}")
    print(f"Отсутствующих строк отдельных позиций (принято за 0): {missing_position_rows}")
    print(f"Пустых/нечисловых значений (принято за 0): {empty_or_nonnumeric_values}")
    print("Существующие агрегаты любого Method не изменялись и не дублировались.")
    print("Новые агрегаты помечены Calculated(Internal); округление и нормализация не выполнялись.")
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
