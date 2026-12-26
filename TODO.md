сортировка - сначала идет

- Experimental
- Calculated(Internal)
- Calculated(External)

Triacylglycerol([[]]) - теперь должен содержать массив массивов
то есть возможны варианты [[1,2],[2,3]]

---

нужно добавить команды расчета (Calculated(External))
Calculated(External) - это то, что посчитали мы - это (и только это) можно перезаписывать/перерасчитывать (для проверки) и тд

- когда в данном файле (Lipid=Triacylglycerol) нет блока строк Triacylglycerol([1,3]) с методом Experimental или Calculated(Internal), то его надо расчитать и дописать Triacylglycerol([1,3]) соответственно с методом Calculated(External) (у меня это было реализовано в add_sn13(2).py)
- когда в данном файле (Lipid=Triacylglycerol) нет блока строк Triacylglycerol([1,2,3]) с методом Experimental или Calculated(Internal), то его надо расчитать и дописать Triacylglycerol([1,2,3]) соответственно с методом Calculated(External) (у меня это было реализовано в restore_sn123(3).py)

py файлы - старые, с прошлыми расчетами, просто как шпоргалки - посмотри как было, реализуй для текущих реалий соответствующие команды

---

--migrate-triacylglycerol-values не нужна

помимо readme которая собирает md файлы - нужно сделать команду index которая собирает итоговый RON файл - индексирующий все csv

неверно считает Górska2023

| Доля от 1 | Name                | Английское название                         | Сокращение |
| --------- | ------------------- | ------------------------------------------- | ---------- |
| $10^{0}$  | PartsPerOne         | parts per one                               | —          |
| $10^{1}$  | PartsPerTen         | parts per ten                               | —          |
| $10^{2}$  | PartsPerHundred     | parts per hundred / percent                 | %          |
| $10^{3}$  | PartsPerThousand    | parts per thousand / per mille              | ‰          |
| $10^{4}$  | PartsPerTenThousand | parts per ten thousand / permyriad          | ‱          |
| $10^{5}$  | PartsPerTenThousand | parts per hundred thousand / per cent mille | pcm        |
| $10^{6}$  | PartsPerMillion     | parts per million                           | ppm        |
| $10^{9}$  | PartsPerBillion     | parts per billion                           | ppb        |
| $10^{12}$ | PartsPerTrillion    | parts per trillion                          | ppt        |
| $10^{15}$ | PartsPerQuadrillion | parts per quadrillion                       | ppq        |
| $10^{18}$ | PartsPerQuintillion | parts per quintillion                       | —          |
| $10^{21}$ | PartsPerSextillion  | parts per sextillion                        | —          |
| $10^{24}$ | PartsPerSeptillion  | parts per septillion                        | —          |

& 'C:\Program Files\Python312\python.exe' 'd:\git\ippras\calculations_of_fatty_acids.data\swap_columns.py' ThirdParty
