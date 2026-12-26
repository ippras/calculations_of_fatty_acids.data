import csv
import sys
from pathlib import Path


def process_csv(path: Path) -> bool:
    with path.open("r", encoding="utf-8-sig", newline="") as file:
        rows = list(csv.reader(file))

    if not rows:
        print(f"Пропущен: {path} (пустой файл)")
        return False

    header = rows[0]

    # Ищем соседние колонки Label,FattyAcid в любом месте.
    position = next(
        (
            i
            for i in range(len(header) - 1)
            if header[i:i + 2] == ["Label", "FattyAcid"]
        ),
        None,
    )

    if position is None:
        print(f"Пропущен: {path} (нет соседних колонок Label,FattyAcid)")
        return False

    # Меняем местами найденные колонки во всех строках.
    for row in rows:
        if len(row) > position + 1:
            row[position], row[position + 1] = (
                row[position + 1],
                row[position],
            )

    with path.open("w", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerows(rows)

    print(f"Преобразован: {path} (колонки {position + 1}, {position + 2})")
    return True


def main():
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".")

    if not root.is_dir():
        raise SystemExit(f"Каталог не найден: {root}")

    files = sorted(root.rglob("*.csv"))

    converted = sum(process_csv(path) for path in files)

    print()
    print(f"Всего CSV: {len(files)}")
    print(f"Преобразовано: {converted}")
    print(f"Пропущено: {len(files) - converted}")


if __name__ == "__main__":
    main()
