import csv
import re
import sys
from pathlib import Path


DOI_PATTERN = re.compile(r'^\(doi:"([^"]+)"\)$')


def convert_id(value: str, index: str) -> str:
    value = value.strip()
    index = index.strip()

    match = DOI_PATTERN.fullmatch(value)
    if not match:
        raise ValueError(f"Некорректный DOI ID: {value!r}")

    if not index.isdigit():
        raise ValueError(f"Некорректный Index: {index!r}")

    doi = match.group(1)

    return f'(external:(doi:"{doi}",index:{int(index)}))'


def process_csv(path: Path) -> bool:
    with path.open("r", encoding="utf-8-sig", newline="") as file:
        reader = csv.reader(file)
        rows = list(reader)

    if not rows:
        print(f"Пропуск пустого файла: {path}")
        return False

    header = rows[0]

    if len(header) < 2 or header[:2] != ["ID", "Index"]:
        print(f"Пропуск (первые колонки не ID,Index): {path}")
        return False

    converted = [["ID", *header[2:]]]

    try:
        for line_number, row in enumerate(rows[1:], start=2):
            if len(row) < 2:
                raise ValueError(
                    f"Строка {line_number}: ожидались колонки ID и Index"
                )

            new_id = convert_id(row[0], row[1])
            converted.append([new_id, *row[2:]])

    except ValueError as error:
        print(f"Ошибка в {path}: {error}")
        return False

    with path.open("w", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerows(converted)

    print(f"Преобразован: {path}")
    return True


def main():
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".")

    if not root.is_dir():
        raise SystemExit(f"Каталог не найден: {root}")

    files = sorted(root.rglob("*.csv"))

    converted = 0
    skipped = 0

    for path in files:
        if process_csv(path):
            converted += 1
        else:
            skipped += 1

    print()
    print(f"Всего CSV: {len(files)}")
    print(f"Преобразовано: {converted}")
    print(f"Пропущено: {skipped}")


if __name__ == "__main__":
    main()