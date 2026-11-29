# Проверка names.*.ron по страницам (полные HTML)

## Результат сверки с AOCS Table 1 и Table 3
- Все 165 записей FTL сверены со структурой в Table 1 (в том числе `see …`-строки). Совпали все, кроме двух случаев ниже.
- Обратная проверка: ни одной «простой» цепочки из Table 1 (без OH/Me/oxo/Cp/P/diacid), отсутствующей в FTL, нет. Из Table 1 в FTL не попали только циклопропановые (Cascarillic, Dihydromalvalic, Dihydrosterculic, Lactobacillic, Malvalic, Sterculic, Sterculynic), и это правильно.
- Имена из Table 1 для существующих в FTL структур, которых не было в FTL: Dihomolinolenic (добавлено в names.en.ron), Sciadopinolenic (было), аббревиатуры DHA/DPA/EPA/GLA (уже были).

## Расхождения FTL со страницей
1. **Calendulic**: на странице `Calendulic → see α-calendic` (`8c10c12t`), в FTL он был синонимом β-Calendic (`8c10c12c`). В RON перенесён к α-Calendic.
2. **Thynnic**: страница даёт только `26:6 (probably n-3)`, без позиций. Позиции 8,11,14,17,20,23 и тип связи `e` в FTL — допущение, на странице их нет.
3. Dehydromatricaric: на странице `2,4a6a8a-10:4` (конфигурация связи 2 не указана); в FTL это `e2`.

## Имена без источника на страницах (sources: [])
Dihomo-α-linolenic (на странице «Dihomolinolenic»), аббревиатуры ALA, DALA, DGLA.
Источник только byrdwell.com: Hendecanoic, Eicosanoic, Eicosapentaenoic, Docosapentaenoic, Docosahexaenoic, Tetracosahexaenylic (это систематические/описательные имена, не тривиальные).

## Странности страниц
- Moroctic: структура `4c8c12c15c-20-4` (опечатка), систематическое имя «4,7,12,15».
- (R)-/(S)-Lamenallenic: одна и та же структура, R/S в α-нотации не выражается → оба имени под одним ключом.
- Русская колонка Table 3: Caproleic «Каротиноидная», Isotridecenoic «Изодеценовая», Thalictric «яТаликтрова» — явные ошибки; Крепениновая стоит и у Agonandoic, и у Crepenynic; Ксименовая — и у Ximenynic, и у Ximenic; «Цис-вакценовая» у Palmitvaccenic. Все оставлены как есть с комментарием `//`.
- byrdwell содержит простые кислоты, которых нет в FTL: 15:0, 19:0, 21:0, 23:0, 29:0, 31:0, 36:0 и безымянные ди-/полиены (22:2, 24:2–5, 26:2–6 и др.).
