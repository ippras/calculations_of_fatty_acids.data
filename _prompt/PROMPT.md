Из таблиц [TABLE 1, TABLE 2] нужно создать следующиего вида csv:

`{Lipid=Total}{Index=1}{Name=Commodity}.csv`

```
DOI,Index,Date,Genus,Species,Name,Lipid,Method,Label,FattyAcid,Value
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Palmitic,"{""Carbon"":16,""Indices"":[]}",9.01
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.13
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Heptadecanoic,"{""Carbon"":17,""Indices"":[]}",0.11
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Stearic,"{""Carbon"":18,""Indices"":[]}",2.88
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",22.24
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",44.91
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Pinolenic,"{""Carbon"":18,""Indices"":[{""Index"":5,""Triple"":false,""Parity"":false},{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.41
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Eicosenoic (cis-11),"{""Carbon"":20,""Indices"":[{""Index"":11,""Triple"":false,""Parity"":false}]}",0.12
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Linolenic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false},{""Index"":15,""Triple"":false,""Parity"":false}]}",0.65
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,"Eicosadienoic (cis-8,11)","{""Carbon"":20,""Indices"":[{""Index"":8,""Triple"":false,""Parity"":false},{""Index"":11,""Triple"":false,""Parity"":false}]}",0.79
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,"Eicosadienoic (cis-11,14)","{""Carbon"":20,""Indices"":[{""Index"":11,""Triple"":false,""Parity"":false},{""Index"":14,""Triple"":false,""Parity"":false}]}",2.72
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Sciadonic,"{""Carbon"":20,""Indices"":[{""Index"":5,""Triple"":false,""Parity"":false},{""Index"":11,""Triple"":false,""Parity"":false},{""Index"":14,""Triple"":false,""Parity"":false}]}",14.50
10.1016/j.indcrop.2019.111917,1,2020-01-01,Torreya,Torreya grandis,Mufei,Total,Experimental,Juniperonic,"{""Carbon"":20,""Indices"":[{""Index"":5,""Triple"":false,""Parity"":false},{""Index"":11,""Triple"":false,""Parity"":false},{""Index"":14,""Triple"":false,""Parity"":false},{""Index"":17,""Triple"":false,""Parity"":false}]}",0.44
```

Из таблиц [Table 2] нужно создать следующиего вида csv:

`{Lipid=Triacylglycerol}{Index=1}{Name=Commodity}.csv`

```
DOI,Index,Date,Genus,Species,Name,Lipid,StereospecificNumbers,Method,Label,FattyAcid,Value
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Myristic,"{""Carbon"":14,""Indices"":[]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Palmitic,"{""Carbon"":16,""Indices"":[]}",0.07
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.002
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Stearic,"{""Carbon"":18,""Indices"":[]}",0.048
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.278
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.587
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Linolenic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false},{""Index"":15,""Triple"":false,""Parity"":false}]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Arachidic,"{""Carbon"":20,""Indices"":[]}",0.003
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Eicosenoic (cis-11),"{""Carbon"":20,""Indices"":[{""Index"":11,""Triple"":false,""Parity"":false}]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Behenic,"{""Carbon"":22,""Indices"":[]}",0.007
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Erucic (cis-13),"{""Carbon"":22,""Indices"":[{""Index"":13,""Triple"":false,""Parity"":false}]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Lignoceric,"{""Carbon"":24,""Indices"":[]}",0.003
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Palmitic,"{""Carbon"":16,""Indices"":[]}",0.109
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.006
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Stearic,"{""Carbon"":18,""Indices"":[]}",0.019
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.171
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.7
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Palmitic,"{""Carbon"":16,""Indices"":[]}",0.014
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.004
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Stearic,"{""Carbon"":18,""Indices"":[]}",0.012
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.315
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.657
```

---

Из таблиц [2, 3, 4] нужно создать следующиего вида csv (по одному файлу для каждого):

Из таблиц нужно создать следующиего вида csv (по одному файлу для каждого):

прочерки оставляй пустыми

Calculated - то, что может быть получено на основе имеющихся в базе данных (Internal - авторы сами посчитали, External - мы посчитали).

`{Lipid=Triacylglycerol}{Index=1}{Name=Commodity}.csv`

```
DOI,Index,Date,Genus,Species,Name,Lipid,StereospecificNumbers,Method,Label,FattyAcid,Value
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Myristic,"{""Carbon"":14,""Indices"":[]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Palmitic,"{""Carbon"":16,""Indices"":[]}",0.07
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.002
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Stearic,"{""Carbon"":18,""Indices"":[]}",0.048
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.278
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.587
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Linolenic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false},{""Index"":15,""Triple"":false,""Parity"":false}]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Arachidic,"{""Carbon"":20,""Indices"":[]}",0.003
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Eicosenoic (cis-11),"{""Carbon"":20,""Indices"":[{""Index"":11,""Triple"":false,""Parity"":false}]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Behenic,"{""Carbon"":22,""Indices"":[]}",0.007
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Erucic (cis-13),"{""Carbon"":22,""Indices"":[{""Index"":13,""Triple"":false,""Parity"":false}]}",0.001
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,"1,2,3",Experimental,Lignoceric,"{""Carbon"":24,""Indices"":[]}",0.003
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Palmitic,"{""Carbon"":16,""Indices"":[]}",0.109
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.006
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Stearic,"{""Carbon"":18,""Indices"":[]}",0.019
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.171
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,1,Experimental,Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.7
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Palmitic,"{""Carbon"":16,""Indices"":[]}",0.014
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.004
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Stearic,"{""Carbon"":18,""Indices"":[]}",0.012
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.315
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,2,Experimental,Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.657
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,3,Calculated(Internal),Palmitic,"{""Carbon"":16,""Indices"":[]}",0.09
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,3,Calculated(Internal),Palmitoleic,"{""Carbon"":16,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.005
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,3,Calculated(Internal),Stearic,"{""Carbon"":18,""Indices"":[]}",0.087
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,3,Calculated(Internal),Oleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false}]}",0.312
10.1007/s11746-997-0016-1,1,1997-08-01,Helianthus,Helianthus annuus,Commodity,Triacylglycerol,3,Calculated(Internal),Linoleic,"{""Carbon"":18,""Indices"":[{""Index"":9,""Triple"":false,""Parity"":false},{""Index"":12,""Triple"":false,""Parity"":false}]}",0.513
```

---
Нужно пройтись рекурсивно по всем `csv` - проверить каждый.
Для папок, непосредстаенно в колотых расположены `csv` - создать README.md.

```
# [Álvarez‐Ortega1997](https://doi.org/10.1007/s11745-997-0106-0)

- Total

    1. **RHA-274**: _Helianthus annuus_
    2. **HA-OL9**: _Helianthus annuus_
    3. **CAS-5**: _Helianthus annuus_
    4. **CAS-12**: _Helianthus annuus_
    5. **CAS-3**: _Helianthus annuus_
    6. **CAS-4**: _Helianthus annuus_
    7. **CAS-8**: _Helianthus annuus_

- Triacylglycerol

    1. **RHA-274**: _Helianthus annuus_
    2. **HA-OL9**: _Helianthus annuus_
    3. **CAS-5**: _Helianthus annuus_
    4. **CAS-12**: _Helianthus annuus_
    5. **CAS-3**: _Helianthus annuus_
    6. **CAS-4**: _Helianthus annuus_
    7. **CAS-8**: _Helianthus annuus_

```

Вот примерно так выглядит стркутура каталога сейчас (будет увеличиваться)

```
- ThirdParty/Álvarez‐Ortega1997
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Total}{Index=1}{Name=RHA-274}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Total}{Index=2}{Name=HA-OL9}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Total}{Index=3}{Name=CAS-5}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Total}{Index=4}{Name=CAS-12}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Total}{Index=5}{Name=CAS-3}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Total}{Index=6}{Name=CAS-4}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Total}{Index=7}{Name=CAS-8}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Triacylglycerol}{Index=1}{Name=RHA-274}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Triacylglycerol}{Index=2}{Name=HA-OL9}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Triacylglycerol}{Index=3}{Name=CAS-5}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Triacylglycerol}{Index=4}{Name=CAS-12}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Triacylglycerol}{Index=5}{Name=CAS-3}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Triacylglycerol}{Index=6}{Name=CAS-4}.csv
- ThirdParty/Álvarez‐Ortega1997/{Lipid=Triacylglycerol}{Index=7}{Name=CAS-8}.csv
- ThirdParty/Álvarez‐Ortega1997/README.md
- ThirdParty/Banares2026
- ThirdParty/Banares2026/{Lipid=Triacylglycerol}{Index=1}{Name=Andean lupin}.csv
- ThirdParty/Banares2026/README.md
- ThirdParty/Brockerhoff1966
- ThirdParty/Brockerhoff1966/{Lipid=Triacylglycerol}{Index=1}{Name=Peanut}.csv
- ThirdParty/Brockerhoff1966/{Lipid=Triacylglycerol}{Index=2}{Name=Rapeseed}.csv
- ThirdParty/Brockerhoff1966/{Lipid=Triacylglycerol}{Index=3}{Name=Soybean}.csv
- ThirdParty/Brockerhoff1966/{Lipid=Triacylglycerol}{Index=4}{Name=Linseed}.csv
- ThirdParty/Brockerhoff1966/{Lipid=Triacylglycerol}{Index=5}{Name=Corn}.csv
- ThirdParty/Brockerhoff1966/{Lipid=Triacylglycerol}{Index=6}{Name=Olive}.csv
- ThirdParty/Brockerhoff1966/{Lipid=Triacylglycerol}{Index=7}{Name=Cacao butter}.csv
- ThirdParty/Brockerhoff1966/README.md
- ThirdParty/Brockerhoff1966/TEMP.md
- ThirdParty/Dubois2007
- ThirdParty/Dubois2007/{Lipids=Total}{Index=1}{Name=Cuphea}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=2}{Name=Cuphea}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=3}{Name=Coconut}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=4}{Name=Palm kernel}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=5}{Name=Cuphea}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=6}{Name=Cuphea}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=7}{Name=Cuphea}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=8}{Name=Cambodia nut}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=9}{Name=Babassu}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=10}{Name=Palm}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=11}{Name=Pili nut}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=12}{Name=Cocoa butter}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=13}{Name=Shea butter}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=14}{Name=Mango seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=15}{Name=Olive}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=16}{Name=Hazelnut}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=17}{Name=Macadamia nut}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=18}{Name=Avocado}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=19}{Name=Apricot kernel}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=20}{Name=Chufa}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=21}{Name=Adjouaba}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=22}{Name=Crambe}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=23}{Name=Rapeseed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=24}{Name=Belize}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=25}{Name=White mustard seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=26}{Name=Peanut}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=27}{Name=Rice bran}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=28}{Name=Oats}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=29}{Name=Buckwheat}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=30}{Name=Pistachio}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=31}{Name=Maple tree (silver)}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=32}{Name=Ratanjyot}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=33}{Name=Argan}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=34}{Name=Gokhru}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=35}{Name=Maple tree (sugar)}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=36}{Name=Sea buckthorn berry}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=37}{Name=Grape seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=38}{Name=Evening primrose}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=39}{Name=Melon seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=40}{Name=Tobacco}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=41}{Name=Paprika seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=42}{Name=Safflower}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=43}{Name=Salicorn}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=44}{Name=Thumba}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=45}{Name=Blackcurrant seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=46}{Name=Cotton seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=47}{Name=Black cumin}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=48}{Name=Watermelon seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=49}{Name=Cactus pear}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=50}{Name=Amaranth}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=51}{Name=Niger seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=52}{Name=Walnut}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=53}{Name=Lupin}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=54}{Name=Sunflower}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=55}{Name=Corn}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=56}{Name=Wheat germ}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=57}{Name=Artichoke}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=58}{Name=Sesame}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=59}{Name=Pumpkin seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=60}{Name=Onion}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=61}{Name=Cumin}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=62}{Name=Borage}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=63}{Name=Quinoa}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=64}{Name=Amaranth}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=65}{Name=Amaranth}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=66}{Name=African bean}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=67}{Name=Kenaf}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=68}{Name=Soybean}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=69}{Name=Hemp}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=70}{Name=Fenugreek}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=71}{Name=Cranberry seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=72}{Name=Camelina}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=73}{Name=Linseed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=74}{Name=Perilla}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=75}{Name=Stock}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=76}{Name=Purslane}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=77}{Name=Chia}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=78}{Name=Raspberry seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=79}{Name=Sea buckthorn seed}.csv
- ThirdParty/Dubois2007/{Lipids=Total}{Index=80}{Name=Salicorn}.csv
- ThirdParty/Dubois2007/README.md
- ThirdParty/Górska2023
- ThirdParty/Górska2023/{Lipid=Neutral}{Index=1}{Name=Cranberry seed oil}.csv
- ThirdParty/Górska2023/{Lipid=Neutral}{Index=2}{Name=Black currant seed oil}.csv
- ThirdParty/Górska2023/{Lipid=Neutral}{Index=3}{Name=Strawberry seed oil}.csv
- ThirdParty/Górska2023/{Lipid=Triacylglycerol}{Index=1}{Name=Cranberry Seed Oil}.csv
- ThirdParty/Górska2023/{Lipid=Triacylglycerol}{Index=2}{Name=Black Currant Seed Oil}.csv
- ThirdParty/Górska2023/{Lipid=Triacylglycerol}{Index=3}{Name=Strawberry seed oil}.csv
- ThirdParty/Górska2023/README.md
- ThirdParty/Kralan2015
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=1}{Name=Sivri}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=2}{Name=Mincane}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=3}{Name=Yassıbadem}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=4}{Name=Tombul}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=5}{Name=Allahverdi}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=6}{Name=Kuş}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=7}{Name=Uzunmusa}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=8}{Name=Acı}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=9}{Name=Kan}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=10}{Name=Cavcava}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=11}{Name=İncekara}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=12}{Name=Palaz}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=13}{Name=Foşa}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=14}{Name=Kalınkara}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=15}{Name=Karafındık}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=16}{Name=Çakıldak}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=17}{Name=Kargalak}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=18}{Name=Yuvarlakbadem}.csv
- ThirdParty/Kralan2015/{Lipid=Triacylglycerol}{Index=19}{Name=Bolu}.csv
- ThirdParty/Kralan2015/README.md
- ThirdParty/Martinez-Force2004
- ThirdParty/Martinez-Force2004/{Lipids=Neutral}{Index=1}{Name=Rice}.csv
- ThirdParty/Martinez-Force2004/{Lipids=Neutral}{Index=2}{Name=Soybean}.csv
- ThirdParty/Martinez-Force2004/{Lipids=Neutral}{Index=3}{Name=Walnut}.csv
- ThirdParty/Martinez-Force2004/{Lipids=Neutral}{Index=4}{Name=Hazelnut}.csv
- ThirdParty/Martinez-Force2004/{Lipids=Neutral}{Index=5}{Name=Olive}.csv
- ThirdParty/Martinez-Force2004/{Lipids=Neutral}{Index=6}{Name=Sunflower (RHA-274)}.csv
- ThirdParty/Martinez-Force2004/{Lipids=Neutral}{Index=7}{Name=Sunflower (CAS-3)}.csv
- ThirdParty/Martinez-Force2004/README.md
- ThirdParty/Meng2020
- ThirdParty/Meng2020/{Lipid=Total}{Index=1}{Name=Mufei}.csv
- ThirdParty/Meng2020/{Lipid=Total}{Index=2}{Name=Zhimafei}.csv
- ThirdParty/Meng2020/{Lipid=Total}{Index=3}{Name=Xiangyafei}.csv
- ThirdParty/Meng2020/{Lipid=Total}{Index=4}{Name=Xifei}.csv
- ThirdParty/Meng2020/{Lipid=Triacylglycerol}{Index=1}{Name=Mufei}.csv
- ThirdParty/Meng2020/{Lipid=Triacylglycerol}{Index=2}{Name=Zhimafei}.csv
- ThirdParty/Meng2020/{Lipid=Triacylglycerol}{Index=3}{Name=Xiangyafei}.csv
- ThirdParty/Meng2020/{Lipid=Triacylglycerol}{Index=4}{Name=Xifei}.csv
- ThirdParty/Meng2020/README.md
- ThirdParty/Montesano2018
- ThirdParty/Montesano2018/{Lipid=Total}{Index=1}{Name=Berrettina}.csv
- ThirdParty/Montesano2018/{Lipid=Triacylglycerol}{Index=1}{Name=Berrettina}.csv
- ThirdParty/Montesano2018/README.md
- ThirdParty/Reske1997
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=1}{Name=Commodity}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=2}{Name=High oleic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=3}{Name=High linoleic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=4}{Name=High stearic high oleic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=5}{Name=High palmitic high oleic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=6}{Name=High palmitic high linoleic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=7}{Name=Commodity}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=8}{Name=Low saturate}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=9}{Name=High linoleic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=10}{Name=High palmitic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=11}{Name=High stearic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=12}{Name=High saturate}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=13}{Name=Low saturate high linoleic}.csv
- ThirdParty/Reske1997/{Lipid=Triacylglycerol}{Index=14}{Name=High palmitic high linoleic}.csv
- ThirdParty/Reske1997/README.md
- ThirdParty/Serrano‐Vega2005
- ThirdParty/Serrano‐Vega2005/{Lipid=Total}{Index=1}{Name=RHA-274}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Total}{Index=2}{Name=CAS-3}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Total}{Index=3}{Name=CAS-5}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Total}{Index=4}{Name=CAS-12}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Total}{Index=5}{Name=CAS-18}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Total}{Index=6}{Name=CAS-25}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Total}{Index=7}{Name=CAS-31}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Triacylglycerol}{Index=5}{Name=CAS-18}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Triacylglycerol}{Index=6}{Name=CAS-25}.csv
- ThirdParty/Serrano‐Vega2005/{Lipid=Triacylglycerol}{Index=7}{Name=CAS-31}.csv
- ThirdParty/Serrano‐Vega2005/README.md
- ThirdParty/Sharma2009
- ThirdParty/Sharma2009/{Lipid=Triacylglycerol}{Index=1}{Name=M. elengi}.csv
- ThirdParty/Sharma2009/{Lipid=Triacylglycerol}{Index=2}{Name=P. aculeata}.csv
- ThirdParty/Sharma2009/README.md
- ThirdParty/Wolff1998
- ThirdParty/Wolff1998/_Wolff1998_Table1.csv
- ThirdParty/Wolff1998/{Lipid=Total}{Index=1}{Name=English yew}.csv
- ThirdParty/Wolff1998/{Lipid=Total}{Index=2}{Name=Taxus cuspidata}.csv
- ThirdParty/Wolff1998/{Lipid=Total}{Index=3}{Name=Chinese yew}.csv
- ThirdParty/Wolff1998/{Lipid=Total}{Index=4}{Name=Chinese nutmeg yew}.csv
- ThirdParty/Wolff1998/README.m
```
