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

