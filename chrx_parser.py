"""Read Chromatec .chrx chromatogram files and export peaks and TIC samples.

Only Python's standard library is required.
"""

from __future__ import annotations

import argparse
import csv
import glob
import math
import re
import struct
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable, Iterator, Sequence
from xml.etree import ElementTree as ET


__version__ = "0.1.0"

_CHANNEL_RE = re.compile(r"^Chromatogram/Channel_(\d+)/Channel\.xml$")
_NUMERIC_CHAR_REF_RE = re.compile(r"&#(x[0-9a-fA-F]+|[0-9]+);")


def _is_xml10_codepoint(codepoint: int) -> bool:
    """Return whether a code point is allowed in XML 1.0."""
    return (
        codepoint in (0x9, 0xA, 0xD)
        or 0x20 <= codepoint <= 0xD7FF
        or 0xE000 <= codepoint <= 0xFFFD
        or 0x10000 <= codepoint <= 0x10FFFF
    )


def parse_xml(data: bytes, *, source: str = "XML") -> ET.Element:
    """Parse XML, tolerating illegal numeric character references in CHRX files.

    Chromatec exports may append ``&#x0;`` to strings. XML 1.0 forbids that
    code point, so these invalid references are removed before parsing.
    """
    text = data.decode("utf-8-sig", errors="replace")

    def clean_reference(match: re.Match[str]) -> str:
        raw_value = match.group(1)
        codepoint = int(raw_value[1:], 16) if raw_value.lower().startswith("x") else int(raw_value)
        return match.group(0) if _is_xml10_codepoint(codepoint) else ""

    text = _NUMERIC_CHAR_REF_RE.sub(clean_reference, text)
    # Also remove raw invalid XML characters if present in the decoded text.
    text = "".join(char for char in text if _is_xml10_codepoint(ord(char)))

    try:
        return ET.fromstring(text)
    except ET.ParseError as exc:
        raise ValueError(f"Не удалось разобрать {source}: {exc}") from exc


def _text(element: ET.Element | None, path: str, default: str = "") -> str:
    if element is None:
        return default
    found = element.find(path)
    if found is None or found.text is None:
        return default
    return found.text.strip()


def _float_or_none(value: str, *, field_name: str) -> float | None:
    if not value:
        return None
    try:
        result = float(value)
    except ValueError as exc:
        raise ValueError(f"Некорректное числовое значение {field_name}: {value!r}") from exc
    if not math.isfinite(result):
        return None
    return result


def _decimal_text(value: str, decimal_separator: str) -> str:
    value = value.strip()
    if decimal_separator == "," and value:
        return value.replace(".", ",")
    return value


def _format_float(value: float, decimal_separator: str) -> str:
    result = repr(value)
    if decimal_separator == ",":
        result = result.replace(".", ",")
    return result


@dataclass(frozen=True)
class ChannelInfo:
    number: int
    name: str
    detector_type: str
    frequency: float | None
    start_time: float | None
    is_integrable: bool
    channel_xml: str
    samples_bin: str | None
    peaks_xml: str | None


class ChrxArchive:
    """Lightweight reader for a Chromatec CHRX ZIP package."""

    def __init__(self, path: Path):
        self.path = path
        try:
            self.archive = zipfile.ZipFile(path, "r")
        except (OSError, zipfile.BadZipFile) as exc:
            raise ValueError(f"Не удалось открыть CHRX-файл {path}: {exc}") from exc
        self._names = set(self.archive.namelist())
        self._channels: list[ChannelInfo] | None = None

    def close(self) -> None:
        self.archive.close()

    def __enter__(self) -> "ChrxArchive":
        return self

    def __exit__(self, exc_type, exc, traceback) -> None:
        self.close()

    @property
    def channels(self) -> list[ChannelInfo]:
        if self._channels is not None:
            return self._channels

        channels: list[ChannelInfo] = []
        for member in self._names:
            match = _CHANNEL_RE.match(member)
            if not match:
                continue

            number = int(match.group(1))
            root = parse_xml(self.archive.read(member), source=member)
            folder = f"Chromatogram/Channel_{number}"
            frequency_text = _text(root, "Samples/Frequency")
            start_text = _text(root, "Samples/StartTime")
            frequency = _float_or_none(frequency_text, field_name=f"Channel_{number}.Frequency")
            start_time = _float_or_none(start_text, field_name=f"Channel_{number}.StartTime")
            samples_path = f"{folder}/Samples.bin"
            peaks_path = f"{folder}/Peaks.xml"

            channels.append(
                ChannelInfo(
                    number=number,
                    name=_text(root, "Name", f"Channel_{number}"),
                    detector_type=_text(root, "DetectorType"),
                    frequency=frequency,
                    start_time=start_time,
                    is_integrable=_text(root, "IsIntegrable").lower() == "true",
                    channel_xml=member,
                    samples_bin=samples_path if samples_path in self._names else None,
                    peaks_xml=peaks_path if peaks_path in self._names else None,
                )
            )

        self._channels = sorted(channels, key=lambda item: item.number)
        if not self._channels:
            raise ValueError(f"В {self.path} не найдены каналы Chromatogram/Channel_N/Channel.xml")
        return self._channels

    def select_channel(self, selector: str | None) -> ChannelInfo:
        channels = self.channels
        if selector is not None:
            value = selector.strip()
            if value.isdigit():
                matches = [channel for channel in channels if channel.number == int(value)]
            else:
                matches = [channel for channel in channels if channel.name.casefold() == value.casefold()]
                if not matches:
                    matches = [channel for channel in channels if value.casefold() in channel.name.casefold()]
            if len(matches) == 1:
                return matches[0]
            if not matches:
                raise ValueError(f"Канал {selector!r} не найден. Используйте --list-channels.")
            choices = "; ".join(f"{ch.number}: {ch.name}" for ch in matches)
            raise ValueError(f"Параметр --channel={selector!r} неоднозначен: {choices}")

        tic_channels = [channel for channel in channels if "tic" in channel.name.casefold()]
        if len(tic_channels) == 1:
            return tic_channels[0]
        if len(tic_channels) > 1:
            choices = "; ".join(f"{ch.number}: {ch.name}" for ch in tic_channels)
            raise ValueError(f"Найдено несколько TIC-каналов: {choices}. Укажите --channel.")

        channels_with_peaks = [channel for channel in channels if channel.peaks_xml]
        if len(channels_with_peaks) == 1:
            return channels_with_peaks[0]
        raise ValueError("Не удалось однозначно определить TIC-канал. Укажите --channel или используйте --list-channels.")

    def read_peaks(
        self,
        channel: ChannelInfo,
        *,
        calculation: str = "Calculation",
        include_rejected: bool = False,
    ) -> list[dict[str, str]]:
        if not channel.peaks_xml:
            raise ValueError(f"У канала {channel.number} ({channel.name}) нет Peaks.xml")

        root = parse_xml(self.archive.read(channel.peaks_xml), source=channel.peaks_xml)
        rows: list[dict[str, str]] = []
        for peak in root.findall("Peak"):
            is_rejected = _text(peak, "IsReject").lower() == "true"
            if is_rejected and not include_rejected:
                continue

            calc = peak.find(calculation)
            if calc is None:
                calc = peak.find("Calculation")

            retention = _text(calc, "Time") or _text(peak, "Retention/Time/Value") or _text(peak, "Points/Top/Time")
            area = _text(calc, "Area")
            height = _text(calc, "Height")
            concentration = _text(calc, "Concentration/Value") or _text(peak, "Concentration/Value")

            rows.append(
                {
                    "name": _text(peak, "Name"),
                    "retention_time": retention,
                    "concentration": concentration,
                    "area": area,
                    "height": height,
                }
            )
        return rows

    def iter_signal(
        self,
        channel: ChannelInfo,
        *,
        frequency: float | None = None,
        start_time: float | None = None,
        time_unit: str = "min",
        sample_dtype: str = "float64",
        byte_order: str = "little",
        min_time: float | None = None,
        max_time: float | None = None,
    ) -> Iterator[tuple[float, float]]:
        if not channel.samples_bin:
            raise ValueError(f"У канала {channel.number} ({channel.name}) нет Samples.bin")

        actual_frequency = frequency if frequency is not None else channel.frequency
        actual_start = start_time if start_time is not None else channel.start_time
        if actual_frequency is None or actual_frequency <= 0:
            raise ValueError("Не задана положительная частота дискретизации: используйте --frequency.")
        if actual_start is None:
            raise ValueError("Не задано начальное время: используйте --start-time.")

        format_char = {"float64": "d", "float32": "f"}[sample_dtype]
        endian_char = {"little": "<", "big": ">"}[byte_order]
        sample_size = struct.calcsize(format_char)
        payload = self.archive.read(channel.samples_bin)
        if len(payload) % sample_size:
            raise ValueError(
                f"Размер {channel.samples_bin} ({len(payload)} байт) не кратен размеру {sample_dtype} ({sample_size} байт)."
            )

        scale = 1.0 if time_unit == "min" else 60.0
        for index, (signal_value,) in enumerate(struct.iter_unpack(endian_char + format_char, payload)):
            time_minutes = actual_start + index / (actual_frequency * 60.0)
            time_value = time_minutes * scale
            if min_time is not None and time_value < min_time:
                continue
            if max_time is not None and time_value > max_time:
                break
            yield time_value, float(signal_value)


def _channel_listing(channels: Sequence[ChannelInfo]) -> str:
    rows = ["N\tChannel\tDetectorType\tFrequency (1/s)\tStartTime (min)\tSamples\tPeaks"]
    for channel in channels:
        rows.append(
            "\t".join(
                (
                    str(channel.number),
                    channel.name,
                    channel.detector_type,
                    "" if channel.frequency is None else str(channel.frequency),
                    "" if channel.start_time is None else str(channel.start_time),
                    "yes" if channel.samples_bin else "no",
                    "yes" if channel.peaks_xml else "no",
                )
            )
        )
    return "\n".join(rows)


def _write_csv(
    path: Path,
    header: Sequence[str],
    rows: Iterable[Sequence[str]],
    *,
    delimiter: str,
    encoding: str,
) -> int:
    path.parent.mkdir(parents=True, exist_ok=True)
    count = 0
    with path.open("w", encoding=encoding, newline="") as stream:
        writer = csv.writer(stream, delimiter=delimiter, lineterminator="\n")
        writer.writerow(header)
        for row in rows:
            writer.writerow(row)
            count += 1
    return count


def _export_peaks(
    archive: ChrxArchive,
    channel: ChannelInfo,
    output_path: Path,
    *,
    calculation: str,
    include_rejected: bool,
    detector: str,
    group: str,
    unit: str,
    time_unit: str,
    min_time: float | None,
    max_time: float | None,
    decimal_separator: str,
    delimiter: str,
    encoding: str,
) -> int:
    peaks = archive.read_peaks(channel, calculation=calculation, include_rejected=include_rejected)
    scale = 1.0 if time_unit == "min" else 60.0
    time_label = "Ret. time, min" if time_unit == "min" else "Ret. time, s"

    def rows() -> Iterator[Sequence[str]]:
        for peak in peaks:
            raw_time = peak["retention_time"]
            retention = _float_or_none(raw_time, field_name="peak retention time")
            if retention is None:
                continue
            converted_time = retention * scale
            if min_time is not None and converted_time < min_time:
                continue
            if max_time is not None and converted_time > max_time:
                continue
            yield (
                peak["name"],
                group,
                _format_float(converted_time, decimal_separator),
                detector,
                _decimal_text(peak["concentration"], decimal_separator),
                unit,
                _decimal_text(peak["area"], decimal_separator),
                _decimal_text(peak["height"], decimal_separator),
            )

    return _write_csv(
        output_path,
        ("Name", "Group", time_label, "Detector", "Concentration", "Unit", "Area", "Height"),
        rows(),
        delimiter=delimiter,
        encoding=encoding,
    )


def _export_signal(
    archive: ChrxArchive,
    channel: ChannelInfo,
    output_path: Path,
    *,
    frequency: float | None,
    start_time: float | None,
    time_unit: str,
    sample_dtype: str,
    byte_order: str,
    min_time: float | None,
    max_time: float | None,
    decimal_separator: str,
    delimiter: str,
    encoding: str,
) -> int:
    rows = (
        (_format_float(time_value, decimal_separator), _format_float(signal_value, decimal_separator))
        for time_value, signal_value in archive.iter_signal(
            channel,
            frequency=frequency,
            start_time=start_time,
            time_unit=time_unit,
            sample_dtype=sample_dtype,
            byte_order=byte_order,
            min_time=min_time,
            max_time=max_time,
        )
    )
    time_label = "Time, min" if time_unit == "min" else "Time, s"
    return _write_csv(
        output_path,
        (time_label, "Signal"),
        rows,
        delimiter=delimiter,
        encoding=encoding,
    )


def _expand_inputs(values: Sequence[str], recursive: bool) -> list[Path]:
    found: list[Path] = []
    seen: set[Path] = set()
    for value in values:
        matches = glob.glob(value, recursive=recursive)
        candidates = [Path(match) for match in matches] if matches else [Path(value)]
        for candidate in candidates:
            if candidate.is_dir():
                files = candidate.rglob("*.chrx") if recursive else candidate.glob("*.chrx")
                candidates_in_dir = sorted(files)
            elif candidate.is_file():
                candidates_in_dir = [candidate]
            else:
                candidates_in_dir = []
            for path in candidates_in_dir:
                resolved = path.resolve()
                if resolved.suffix.lower() == ".chrx" and resolved not in seen:
                    found.append(resolved)
                    seen.add(resolved)
    return found


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="chrx-parser",
        description="Извлечение таблицы пиков и сигнала из сохранённых хроматограмм Chromatec (.chrx).",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter,
    )
    parser.add_argument("inputs", nargs="+", help="CHRX-файл(ы), каталог или glob-шаблон")
    parser.add_argument("-o", "--output-dir", type=Path, help="Каталог CSV-результатов")
    parser.add_argument("--recursive", action="store_true", help="Рекурсивно искать *.chrx в переданных каталогах")
    parser.add_argument("--mode", choices=("peaks", "signal", "both"), default="both", help="Что экспортировать")
    parser.add_argument("--channel", help="Номер канала, его точное имя или уникальная часть имени; по умолчанию ищется TIC")
    parser.add_argument("--list-channels", action="store_true", help="Показать каналы файла и завершить работу")
    parser.add_argument("--calculation", choices=("Calculation", "Calculation2"), default="Calculation", help="Набор рассчитанных параметров пика")
    parser.add_argument("--include-rejected", action="store_true", help="Включать пики, помеченные IsReject=true")
    parser.add_argument("--time-unit", choices=("min", "sec"), default="min", help="Единицы времени в CSV и фильтрах")
    parser.add_argument("--min-time", type=float, help="Нижняя граница времени; применяется к пикам и сигналу")
    parser.add_argument("--max-time", type=float, help="Верхняя граница времени; применяется к пикам и сигналу")
    parser.add_argument("--frequency", type=float, help="Переопределить Frequency (отсчётов в секунду) из Channel.xml")
    parser.add_argument("--start-time", type=float, help="Переопределить StartTime из Channel.xml; значение задаётся в минутах")
    parser.add_argument("--sample-dtype", choices=("float64", "float32"), default="float64", help="Тип чисел в Samples.bin")
    parser.add_argument("--byte-order", choices=("little", "big"), default="little", help="Порядок байтов Samples.bin")
    parser.add_argument("--detector", default="", help="Значение для колонки Detector в таблице пиков")
    parser.add_argument("--group", default="", help="Значение для колонки Group в таблице пиков")
    parser.add_argument("--unit", default="", help="Значение для колонки Unit в таблице пиков")
    parser.add_argument("--delimiter", choices=("comma", "semicolon", "tab"), default="comma", help="Разделитель CSV")
    parser.add_argument("--decimal-separator", choices=("dot", "comma"), default="dot", help="Десятичный разделитель в числах")
    parser.add_argument("--encoding", default="utf-8-sig", help="Кодировка CSV (по умолчанию с BOM для Excel)")
    parser.add_argument("--version", action="version", version=f"%(prog)s {__version__}")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    if args.min_time is not None and args.max_time is not None and args.min_time > args.max_time:
        parser.error("--min-time не может быть больше --max-time")
    if args.frequency is not None and args.frequency <= 0:
        parser.error("--frequency должна быть больше нуля")

    paths = _expand_inputs(args.inputs, args.recursive)
    if not paths:
        parser.error("Не найдены CHRX-файлы. Проверьте входные пути и --recursive.")

    delimiter = {"comma": ",", "semicolon": ";", "tab": "\t"}[args.delimiter]
    decimal_separator = "." if args.decimal_separator == "dot" else ","

    if args.list_channels:
        for path in paths:
            try:
                with ChrxArchive(path) as archive:
                    print(f"\n{path}")
                    print(_channel_listing(archive.channels))
            except (ValueError, OSError, zipfile.BadZipFile) as exc:
                print(f"ОШИБКА: {exc}", file=sys.stderr)
                return 2
        return 0

    for path in paths:
        if args.output_dir:
            base_output = args.output_dir if len(paths) == 1 else args.output_dir / path.stem
        else:
            base_output = path.with_suffix("")
        base_output.mkdir(parents=True, exist_ok=True)

        try:
            with ChrxArchive(path) as archive:
                channel = archive.select_channel(args.channel)
                print(f"{path.name}: канал {channel.number} — {channel.name}")

                if args.mode in ("peaks", "both"):
                    peaks_path = base_output / "peaks.csv"
                    count = _export_peaks(
                        archive,
                        channel,
                        peaks_path,
                        calculation=args.calculation,
                        include_rejected=args.include_rejected,
                        detector=args.detector,
                        group=args.group,
                        unit=args.unit,
                        time_unit=args.time_unit,
                        min_time=args.min_time,
                        max_time=args.max_time,
                        decimal_separator=decimal_separator,
                        delimiter=delimiter,
                        encoding=args.encoding,
                    )
                    print(f"  пики: {count} строк -> {peaks_path}")

                if args.mode in ("signal", "both"):
                    signal_path = base_output / "signal.csv"
                    count = _export_signal(
                        archive,
                        channel,
                        signal_path,
                        frequency=args.frequency,
                        start_time=args.start_time,
                        time_unit=args.time_unit,
                        sample_dtype=args.sample_dtype,
                        byte_order=args.byte_order,
                        min_time=args.min_time,
                        max_time=args.max_time,
                        decimal_separator=decimal_separator,
                        delimiter=delimiter,
                        encoding=args.encoding,
                    )
                    print(f"  сигнал: {count} точек -> {signal_path}")
        except (ValueError, OSError, zipfile.BadZipFile, ET.ParseError) as exc:
            print(f"ОШИБКА при обработке {path}: {exc}", file=sys.stderr)
            return 2

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
