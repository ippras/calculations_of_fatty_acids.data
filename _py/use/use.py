from pathlib import Path

import polars as pl
import polars_fatty_acid as fatty_acid

CATALOG_DIRECTORY = Path(r"D:\git\ippras\calculations_of_fatty_acids.data\ThirdParty")

# Всё, чего нет в этом словаре, читается как String
SCHEMA_OVERRIDES = {
    "Index": pl.Int64,
    "Year": pl.Int64,
    "Month": pl.Int64,
    "Day": pl.Int64,
    "RetentionTime": pl.Float64,
    "Area": pl.Float64,
    "Height": pl.Float64,
    # "Value": pl.Float64,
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
    ).with_columns(pl.lit(path.relative_to(CATALOG_DIRECTORY).as_posix()).alias("FID"))


frames = [
    read_catalog_file(path)
    for path in sorted(CATALOG_DIRECTORY.rglob("*.csv"))
    if not any(
        part.startswith("_") for part in path.relative_to(CATALOG_DIRECTORY).parts
    )
]

if frames:
    frame = pl.concat(frames, how="diagonal_relaxed")
    frame = (
        frame.filter(pl.col("Lipid") == "Triacylglycerol([1,2,3])")
        # .group_by("FID")
        # .agg(pl.all())
    )
    print(frame)
    frame.select("FID").sort(["FID"]).unique().write_csv("out.csv", float_scientific=False)
    # frame.with_columns(
    #     fatty_acid.fatty_acid_list_to_ron_list(pl.col("FattyAcid")).alias("FattyAcid")
    # ).sort(["FID", "ID", "Index"]).select(
    #     [
    #         "FID",
    #         "ID",
    #         "Index",
    #         "Year",
    #         "Genus",
    #         "Species",
    #         "Name",
    #         "Lipid",
    #         "Method",
    #         "Label",
    #         "FattyAcid",
    #         "Value",
    #         "Group",
    #     ]
    # ).write_csv(
    #     "out.csv", float_scientific=False
    # )
else:
    frame = pl.DataFrame()
    print("CSV-файлы не найдены.")
