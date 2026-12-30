# Data přibalená k jádru

## gazetteer.zip

Seznam obcí, jejich částí, okresů a krajů Česka a Slovenska se souřadnicemi
pro hledání souřadnic míst bez internetu (Správa míst).

- Zdroj: [GeoNames](https://www.geonames.org) (`export/dump/CZ.zip`, `SK.zip`
  a `alternatenames/CZ.zip`, `SK.zip`), licence
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Upraveno: vybrána jen obydlená místa a správní celky, úřední názvy v češtině
  a slovenštině, další názvy jen v jazycích cs, sk, de, hu, pl, la a historické.
- Soubor `places.tsv` v archivu: řádky
  `název \t šířka \t délka \t druh \t okres \t kraj \t stát \t obyvatel \t další názvy`,
  další názvy oddělené `|` ve tvaru `název~jazyk~od~do`.
- Sestavení: `node gazetteer.mjs <adresář se staženými soubory> places.tsv`, pak
  `TZ=UTC touch -t 202001010000 places.tsv && zip -9 -X gazetteer.zip places.tsv`.
- Maďarské a německé názvy slovenských obcí doplňuje [Wikidata](https://www.wikidata.org)
  (licence CC0): dotaz `gazetteer-hu.rq` na <https://query.wikidata.org> uložený jako CSV
  a před zabalením `node gazetteer-hu.mjs wikidata.csv places.tsv`.
