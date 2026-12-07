from datetime import datetime
from pathlib import Path

import polars as pl
import polars_fatty_acid as fatty_acid

CATALOG_DIRECTORY = Path(r"D:\git\ippras\calculations_of_fatty_acids.data\ThirdParty")

# Поддиректория с текущими датой и временем
OUTPUT_DIRECTORY = CATALOG_DIRECTORY / datetime.now().strftime("%Y-%m-%d_%H-%M-%S")

# Всё, чего нет в этом словаре, читается как String
SCHEMA_OVERRIDES = {
    "Index": pl.Int64,
    "Year": pl.Int64,
    "Month": pl.Int64,
    "Day": pl.Int64,
    "RetentionTime": pl.Float64,
    "Area": pl.Float64,
    "Height": pl.Float64,
    "Value": pl.Float64,
    "MassPerDryWeight": pl.Float64,
    "DryWeight": pl.Float64,
    "Mass": pl.Float64,
}


def read_catalog_file(path: Path) -> pl.DataFrame:
    return fatty_acid.read_fatty_acid_csv(
        path,
        fatty_acid_column="FattyAcid",
        infer_schema=False,
        schema_overrides=SCHEMA_OVERRIDES,
    )


# def recalculate_columns(frame: pl.DataFrame) -> pl.DataFrame:
#     """Recalculate Value, Mass and MassPerDryWeight using Area ratios."""

#     is_internal_standard = pl.col("Mass").is_not_null()

#     # Площадь и масса внутреннего стандарта для каждого Index
#     internal_standard_area = (
#         pl.when(is_internal_standard).then(pl.col("Area")).max().over("Index")
#     )

#     internal_standard_mass = (
#         pl.when(is_internal_standard).then(pl.col("Mass")).max().over("Index")
#     )

#     # Сумма Area без внутреннего стандарта
#     # area_sum = (
#     #     pl.when(~is_internal_standard)
#     #     .then(pl.col("Area"))
#     #     .otherwise(None)
#     #     .sum()
#     #     .over("Index")
#     # )

#     # Нормализация Area
#     # value = pl.col("Area") / area_sum
#     value = (
#         pl.when(~is_internal_standard)
#         .then(
#             pl.col("Area")
#             / pl.col("Area").filter(~is_internal_standard).sum().over("Index")
#         )
#         .otherwise(pl.lit(None, dtype=pl.Float64))
#     )

#     # Расчёт массы через отношение площадей
#     mass = pl.col("Area") / internal_standard_area * internal_standard_mass

#     return frame.with_columns(
#         value.alias("Value"),
#         is_internal_standard.alias("InternalStandard"),
#         mass.alias("Mass"),
#         pl.when(is_internal_standard)
#         .then(pl.lit(None, dtype=pl.Float64))
#         .otherwise(pl.col("DryWeight"))
#         .alias("DryWeight"),
#         pl.when(is_internal_standard)
#         .then(pl.lit(None, dtype=pl.Float64))
#         .otherwise(mass / pl.col("DryWeight"))
#         .alias("MassPerDryWeight"),
#     )


# def write_catalog_file(frame: pl.DataFrame, path: Path) -> None:
#     # CSV не умеет вложенные типы: List(Struct) обратно в RON-текст
#     frame.with_columns(
#         fatty_acid.fatty_acid_list_to_ron_list(pl.col("FattyAcid")).alias("FattyAcid")
#     ).write_csv(path, float_scientific=False)


# Создаём директорию для результатов
OUTPUT_DIRECTORY.mkdir(parents=True, exist_ok=False)

for path in sorted(CATALOG_DIRECTORY.glob("*.csv")):
    frame = read_catalog_file(path);

    # frame = recalculate_columns(frame).select(
    #     "ID",
    #     "Index",
    #     "Year",
    #     "Month",
    #     "Day",
    #     "Genus",
    #     "Species",
    #     "Name",
    #     "Tags",
    #     "CultivationCondition",
    #     "URL",
    #     "Lipid",
    #     "Method",
    #     "Label",
    #     "FattyAcid",
    #     "RetentionTime",
    #     "Area",
    #     "Height",
    #     "Value",
    #     "Mass",
    #     "InternalStandard",
    #     "DryWeight",
    #     "MassPerDryWeight",
    # )

    output_path = OUTPUT_DIRECTORY / path.name
    # write_catalog_file(frame, output_path)
    print(f"{path.name} -> {output_path}")
    print(frame)
