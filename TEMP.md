

1. [Gunstone2002]
2. [Gunstone2007]
   - Shukla, V.J.S., Inform, 8, 152–162, 1997
   - [Caro2004](https://doi.org/10.1002/ejlt.200400955)
   - [Dourtoglou2003](https://doi.org/10.1007/s11746-003-0677-1)
   - [Laakso1990](https://doi.org/10.1007/BF02544346)

`ron fmt --width=1024 .\ThirdParty\index.ron`
`ron fmt --width=1024 .\Self\Microalgae\index.ron`

`cargo run -- --root=../../ThirdParty/ --labels=common --overwrite`
`cargo run -- --root=../../ThirdParty/ --sort-columns`
`cargo run -- --root=../../ThirdParty/ --readme`
`cargo run -- --root=../../ThirdParty/ --check`
`cargo run -- --root=../../ThirdParty/ --fix`

`cargo run -- --root=../../Self/Sidorov2014 --migrate-legacy-format`
`cargo run -- --root=../../ThirdParty/ --calculate-sn123`
`cargo run -- --root=../../ThirdParty/ --migrate-triacylglycerol-values`

cargo run -- --root=../../Self/Microalgae --sort-columns
cargo run -- --root=../../Self/Microalgae --labels=common --overwrite
cargo run -- --root=../../Self/Microalgae --check
cargo run -- --root=../../Self/Microalgae --fix

cargo run -- --root=../../ThirdParty --readme
cargo run -- --root=../../ThirdParty --index


`^(.+)` => `"[""IPPRAS"",""Microalgae""]",$1`
`"[""IPPRAS"",""Microalgae""]",ID` => `Tags,ID`

`cargo run -- out.csv --column-format=compact --axis=chain_length --window-scheme=classes --quanta-count=1 --column-name=C1 -o out.csv`
`cargo run -- out.csv --column-format=compact --axis=unsaturated_bonds --window-scheme=classes --quanta-count=1 --column-name=U1 -o out.csv`
`cargo run -- out.csv --column-format=compact --axis=delta_position --quanta-count=1 --column-name=A1 -o out.csv`
`cargo run -- out.csv --column-format=compact --axis=omega_position --quanta-count=1 --column-name=O1 -o out.csv`
