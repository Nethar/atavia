# Pokyny pro práci v repozitáři

- Atavia 2 je kompletní remake programu Ancestry 1.0. Návrh a plán po etapách je
  v návrhovém dokumentu projektu; starý program je v repozitáři `nethar/ancestry`
  (adresář `Ancestry`), slouží jen jako zdroj funkcí a formátu souborů.
- Repozitář je veřejný. Nikdy necommitovat testovací rodokmeny (`.rod`, `.rodz`,
  `.rodx`, `.ged`, `.atavia`, `.ancestry`) ani jiná osobní data. Testy používají jen
  syntetická data vytvořená v kódu.
- Texty pro uživatele a komentáře česky, identifikátory v kódu anglicky.
- Texty pro uživatele (program ve všech jazycích, nápověda, web, `changes/`) nemluví v první osobě
  množného čísla („nám“, „my“, „pošlete nám“, „send us“): program dělá jeden autor. Píše se neosobně
  nebo „autorovi programu“.
- Jádro (`crates/atavia-core`) nesmí záviset na Tauri ani UI.
- Všechno, co se na GitHubu zveřejní (názvy a popisy PR, commity, komentáře, `changes/`,
  komentáře v kódu, názvy větví), obsahuje jen věcné informace: nikdy jména testerů ani
  uživatelů a nikdy „X chtěl, Y udělal“. Stačí „podle připomínky uživatele“ a co se mění.
- Program se dřív jmenoval Ancestry 2. Ve jménech souborů, cest, klíčů a identifikátorů se
  používá jen `atavia` (identifikátor `cz.nethar.atavia`). Starý název zůstává jen tam, kde jde
  o Ancestry 1 a jeho formáty, a u přípony `.ancestry`, která je týž formát jako `.atavia`
  a musí se dál otevírat. Převod ze starého identifikátoru (`src-tauri/src/rename.rs`,
  `app/src/lib/renameBridge.ts`) je dočasný.
- V cloudovém vlákně se před první prací na programu pustí na pozadí příprava:
  `nohup bash .github/scripts/cloud-setup.sh >/tmp/cloud-setup.log 2>&1 &`. Doinstaluje knihovny
  a nástroje a obnoví zkompilované závislosti. Než se začne kompilovat nebo testovat, počká se na
  `/tmp/cloud-setup.done`; kód se mezitím dá číst a psát. Pro texty, nápovědu a web není potřeba.
- **Testy běží v cloudovém vlákně, ne na GitHubu.** GitHub u PR ani po spojení nic nepouští, aby se nespotřebovával
  strojový čas dvakrát. Pouští se jen to, čeho se změna týká; všechno najednou se ověří před každým vydáním:
  1. při práci jen potřebné testy (`cargo test`, `npm run check`, jednotlivé soubory `app/e2e`),
  2. před spojením PR začlenit `origin/main` (jen když od poslední kontroly přibyl) a pustit
     `.github/scripts/pr-check.sh [soubor s popisem PR]`. Kontroly si vybere podle změněných souborů (texty, nápověda
     a web jsou hotové hned, Rust jen při změně Rustu) a na konci vypíše, které testy ovládání pustit,
  3. testy ovládání pustit přesně podle toho výpisu přes `.github/scripts/e2e-all.sh` (změna v jedné funkci = její testy
     a základní průchod, zásah do společných částí = celá sada, asi 12 minut). Nahodilý pád se má najít a opravit,
  4. mění-li se ukládání, zálohy, aktualizace nebo instalátor, skript navrhne i testy na Windows (workflow Testy ovládání
     na větvi): pustit jednou, těsně před spojením. Ostatní změny ověří na Windows jeden společný běh na `main` před vydáním
     (`gh api -X POST repos/nethar/atavia/actions/workflows/e2e.yml/dispatches -f ref=main`), který se pouští, když je
     seznam změn k vydání hotový; workflow Vydání ho uzná, pokud od něj nepřibyla změna programu. Po pádu se opakuje jen
     spadlá část (`…/actions/runs/<číslo>/rerun-failed-jobs`). Jinak se workflow ručně nepouštějí a zkušební workflow (hlavně na macOS) jen po dohodě se správcem.
  PR se spojuje, když tohle prošlo; výsledek (co běželo) se napíše do popisu PR.

## Paralelní vývoj

Na programu pracuje souběžně víc větví. Aby se nepotkávaly, platí:

- **Jedna funkce = vlastní soubory.** Každý blok má svůj adresář a sdílené soubory
  mění jen minimálně:
  - jádro: `crates/atavia-core/src/<blok>/` (moduly `gedcom`, `web`, `calendar`,
    `search`, `media` jsou už zapsané v `lib.rs`; další podmoduly patří do adresáře bloku),
  - příkazy Tauri: `app/src-tauri/src/features/<blok>.rs`; příkazy se zapisují do
    `generate_handler!` v `lib.rs` **jen do vyhrazeného místa svého bloku**,
  - rozhraní: `app/src/lib/features/<funkce>/index.ts` exportuje `feature`
    (viz `features/types.ts`). Hlavní okno je najde samo a nabídne v horní liště (Soubor, Úpravy,
    Rodokmen, Kontrola, Přehledy, Tisk a export, Nápověda; místo v nabídce určuje `app/src/lib/menu/layout.ts`,
    nezařazená funkce se ukáže podle svého `menu`) nebo jako tlačítko na kartě osoby;
    `+page.svelte` se nemění.
    Okno funkce dostane `app: AppApi` (otevřený rodokmen, vybraná osoba, `applyEdited`,
    `showTree`, `notify` …). Typy a popisky funkce patří do její složky,
  - testy ovládání: vlastní soubor `app/e2e/<funkce>.test.mjs` (vzor `about.test.mjs`,
    pomůcky v `helpers.mjs`).
- **Nabídky**: lišta v okně (`menu/MenuBar.svelte`, Windows a Linux) a systémová lišta na Macu
  (`menu/nativeMenu.ts`) se staví ze stejných dat (`menu/layout.ts`, `MenuEntry` v `menu/types.ts`).
  Položky, texty a jejich pořadí se mění jen v `layout.ts`, nikdy jen v jedné z lišt. Každá nabídka má jeden účel (popis u `LAYOUT`);
  nová položka dostane do `palette/synonyms.ts` běžná slova, podle kterých ji lidé budou hledat v poli Najít. Nový údaj
  v `MenuEntry` se doplní do `FIELDS` v `nativeMenu.ts` (jinak neprojde `npm run check`), a mění-li
  text položky, i do `plainText`. Shodu obou lišt hlídá test `e2e/menu-sync.test.mjs`.
- **Úpravy rodokmenu** jdou vždy přes `Store::edit(popis, |conn| …)`, aby fungovalo
  Zpět/Znovu a historie změn; popis kroku česky a se jménem osoby. V Tauri přes `mutate`.
- **Změny schématu databáze** (`store.rs`, `SCHEMA_VERSION`) a sdílených souborů
  (`model.rs`, `edit.rs`, `+page.svelte`, `PersonCardView.svelte`, `PersonEditor.svelte`,
  `types.ts`, `labels.ts`) jen malé a cílené; změnu schématu vždy s migrací a testem.
  Pokud blok potřebuje větší zásah do sdíleného souboru, udělá ho samostatným malým PR,
  který se spojí hned, a teprve na něm staví.
- **Větve a PR:** každý blok má vlastní větev `claude/<blok>` a menší PR do `main`
  (jeden PR = jedna ucelená část). `main` se do větve začleňuje (`git merge origin/main`,
  ne rebase sdílených větví) až před závěrečnou kontrolou a spojením. Spojuje se squash merge, až projde `pr-check.sh`
  a testy ovládání, které vypíše. Konflikt ve sdíleném
  souboru se řeší ve prospěch obou změn, nikdy zahozením cizí.
- **Číslo verze** má tvar `2.x.y`: `2` navazuje na Ancestry 2 (dřívější název), `x` se zvyšuje jen při velkých změnách
  (zatím `0`), `y` roste s každým vydáním a s novým `x` začíná znovu od `0`. `y` zvyšuje
  automat při vydání (job `version` ve workflow Vydání, `nightly.yml`, commit „Verze …“),
  **PR číslo verze nemění**, takže se kvůli verzi nemusí znovu začleňovat `main`. Verze je ve všech
  souborech najednou (`Cargo.toml`, `Cargo.lock`, `app/package.json`, `app/package-lock.json`,
  `tauri.conf.json`); nové `x` se nastaví v PR `node .github/scripts/version.mjs 2.1.0` a vyjde
  přesně jako 2.1.0 (automat nové `x` nezvyšuje, dokud nevyjde; další vydání pak 2.1.1 …).
  Ručně čísla verzí neupravovat. `pr-check.sh` ověří, že všude souhlasí. Vydání, web i program ukazují
  stejné číslo. **Spojení do `main` nic nevydává.** Workflow Vydání se spouští jen ručně
  (`workflow_dispatch`) a jen na výslovný pokyn správce; vydání pak obsahuje všechno, co se
  v `main` nasbíralo od minulé verze (vydání `nightly`), jiná vydání nejsou. Web (`site/`,
  workflow Web) nasazuje jen vydání; samostatně jen ručně na pokyn správce.
- **Seznam změn**: PR, který přináší něco nového pro uživatele (funkce, viditelná oprava, změna
  chování), přidá vlastní soubor `changes/<číslo PR>.txt` (nebo jiný krátký název bez lomítek):
  každý neprázdný řádek je jedna věta česky pro uživatele, bez technických podrobností
  a čísla verze. Každý řádek začíná druhem změny: `Nová funkce: …`, `Vylepšení: …` nebo `Oprava: …`
  (oprava = jen chyba, která dřív nefungovala; předpona se na webu odstraní, slovo „Opraveno“ do věty nepsat; viz `changes/README.md`). Do `site/zmeny.html` se řádky nepíšou, takže se PR nepotkávají; oddíly vydaných
  verzí hlídá `pr-check.sh`, opravit je smí jen PR s názvem „Seznam změn: …“ (`--oprava-seznamu-zmen`). Po vydání automat
  (job `finish` v `nightly.yml`, `.github/scripts/changelog.mjs`) přesune řádky do `site/zmeny.html`
  pod číslo verze, dá je do poznámek v okně aktualizace a soubory smaže. Interní změny (CI, testy,
  refaktoring) soubor nemají. V popisu PR dál „Pro uživatele: …“.
- **Velké novinky** (`features/whats-new/`, okno Co je nového po aktualizaci) přidává jen PR připravený před vydáním podle výběru
  správce, běžný PR ne. Novinka = záznam nahoře v `items.ts` s verzí `"next"` (číslo doplní vydání), texty ve všech jazycích
  a obrázek `img/<id>.webp` 1200 × 600. Nejvýš deset; s další se nejstarší smaže i s texty a obrázkem.
  Samo se při jednom spuštění ukáže nejvýš jedno okno, nové takové okno se hlásí přes `$lib/startWindow`.
- **Chyby programu**: část okna, která se má při chybě nahradit hláškou, se obalí `features/diagnostics/Guard.svelte`
  (karta, strom, seznam, okna funkcí a obsah `Modal` už obalené jsou). Do popisu chyby (`note`, `where`) jen názvy z kódu,
  nikdy údaje z rodokmenu. Stopu z popisu od uživatele převede na řádky zdroje `node .github/scripts/stack.mjs popis.txt`.
  Klíče v `{#each … (klíč)}` mají být jedinečné; opakovaný vykreslování nezastaví (`features/diagnostics/svelte.js`, zapojuje
  `vite.config.js`), ale testy `smoke*` a `wild-tree` na něm skončí chybou.
- **Nápověda je vždy aktuální.** PR, který mění cokoli, co uživatel v programu vidí nebo jak
  program ovládá (nová funkce, jiné tlačítko, nabídka, text, postup), v témže PR upraví nápovědu:
  text příslušné stránky v `napoveda/` (nová stránka se zapíše do `napoveda/obsah.json`; klávesové zkratky
  jsou v `zkratky.html`), obrázky v
  `site/img/napoveda/` (přefotit, ukazují-li starý stav; smyšlená rodina, žádná osobní data),
  tipy dne a kotvy F1 v `app/src/lib/features/help/texts.ts` (titulek nového okna → kapitola).
  Cesty v nabídkách se píšou přesně podle `menu/layout.ts`. Hlídá to `pr-check.sh`
  (`.github/scripts/help-check.mjs`): změna v `app/src` bez změny nápovědy neprojde, leda popis
  PR obsahuje řádek `Nápověda: beze změny, <důvod>` (jen u změn, které uživatel nepozná).
- **Stránky nápovědy**: jedna stránka = jeden úkol nebo jedno okno. Začíná tím, k čemu to je, pak kroky
  se snímky a „Hotovo“; méně časté případy patří do `<details>`. Odstavec má nejvýš asi 80 slov, víc možností
  se píše jako seznam nebo tabulka. Nadpisy jsou `h2` s `id`, na jinou kapitolu se odkazuje jen `#kotva`.
  `site/napoveda.html` a `site/napoveda/` sestavuje `node .github/scripts/help-build.mjs` (pro náhled spustit
  ručně, necommitují se). **Kotva, která jednou existovala, musí fungovat dál**: odkazují na ni starší verze
  programu a e-maily přes `napoveda.html#kotva`. Zrušená se zapíše do `napoveda/stare-odkazy.json` s náhradou.
- **Web a nápověda v dalších jazycích** (slovensky, polsky, německy a anglicky): zdrojem je čeština, překlady jsou v `preklady/<jazyk>/*.json` jako
  dvojice „český odstavec“: „překlad“ (klíč je HTML odstavce bez zbytečných mezer). `site/<jazyk>/` z nich sestavuje při nasazení
  `node .github/scripts/site-translate.mjs`, necommituje se. PR, který mění text webu nebo nápovědy, doplní v témže PR i překlady:
  `site-translate.mjs missing` vypíše chybějící, `unused` ty, jejichž český text už není (smazat). Chybějící odstavec se ukáže česky,
  `pr-check.sh` na něj jen upozorní. Stránka s jiným obsahem než česká je celá v `preklady/<jazyk>/<stránka>.html`. Pro náhled sestavit do kopie:
  `cp -r site /tmp/site && node .github/scripts/help-build.mjs /tmp/site && node .github/scripts/site-translate.mjs /tmp/site`.
  Adresy webu bere program z `webPage()` (`app/src/lib/webPage.ts`), ne napevno. Seznam změn je jen česky.
- **Návody krok za krokem** (`napoveda/navod-*.html`) provázejí celým postupem (proč a v jakém pořadí), ne jednotlivými okny:
  podrobnosti oken jen odkážou na příslušnou stránku. Ukázky `site/img/napoveda/navod-*.mp4` a `.webp` se nikdy nestříhají ručně,
  natáčí je ze skutečného programu `app/tutorials/shoot.sh` (asi 2 minuty; scénáře `app/tutorials/*.test.mjs`, titulky jsou v nich).
  PR, který viditelně změní okno z ukázky, ji přetočí. Když se přejmenuje tlačítko, upraví se jeden řádek scénáře.
- **Obrázky programu na webu** (`site/img/*.webp` na úvodní stránce a ve Funkcích) fotí stejně `app/tutorials/web/shoot.sh`
  (asi půl minuty); smyšlená rodina je ve scénáři vedle něj.
- **Ukázky videí na úvodní stránce** (`site/video/`, v dalších jazycích `site/video/<jazyk>/`) ukládá z okna Video a obrázky
  `app/tutorials/web/videos.sh` (asi 6 minut, jazyk přes `TUTORIAL_LANG`); rodina je v `video-family.mjs` vedle něj.
  Přetočí se, když se změní vzhled nebo texty videa.
- **Obrázky a videa v dalších jazycích** (`site/img/<jazyk>/` se stejnými názvy jako české) fotí a natáčejí tytéž scénáře s proměnnou
  `TUTORIAL_LANG=en` (`de`, `pl`, `sk`): program běží v tom jazyce a české popisky ve scénáři převádí `app/tutorials/lang.mjs` podle textů
  programu. Titulky a psané údaje jsou v `app/tutorials/lang/<jazyk>.json`; nový titulek se doplní do všech. Jména osob a obcí zůstávají.
  Víc jazyků najednou: `app/tutorials/lane.sh <jméno> <příkaz>`. Obrázky nápovědy fotí
  `app/tutorials/help/shoot.sh` (scény podle jména obrázku v `*.mjs`, jednotlivé přes `HELP_ONLY="lista okno"`), kreslené obrázky instalace
  překládá `node app/tutorials/help/install.mjs`. Přefocují se před vydáním, ne při každé změně. Web vezme obrázek
  v jazyce stránky sám (`site-translate.mjs`); když chybí, nechá český a připíše pod něj, že je z české verze.
- **Ukázkové rodokmeny** (`site/ukazky.html`): rodokmeny, knihy rodu a weby z nich nejsou v repozitáři, ale jako soubory
  vydání s tagem `ukazky` (`<klíč>.atavia`, `<klíč>-kniha.pdf`, `<klíč>-web.zip`). Weby přidá při nasazení
  `.github/scripts/samples.sh`; když některý ve vydání chybí, web se nenasadí.
- **Soubory ke stažení na vlastní doméně** (`https://atavia.nethar.cz/soubory/…`): vydání a workflow Web je z GitHubu kopírují do
  úložiště skriptem `.github/scripts/files-cloudflare.sh`, na webu je vydává a počítá `.github/cloudflare/functions/soubory`. Soubory dál
  patří do vydání (`nightly`, `ukazky`), kopie vznikne sama; `site/update/soubory.json` a `latest.json` zapisuje jen vydání.
- **Web a seznam funkcí** (`site/`, sekce „Co je nového“) jinak upravuje jen správce `main`.

## Překlady

Program je v jazycích cs, sk, en, de, pl, fr, pt (`app/src/lib/i18n`). Zdrojem je čeština.

- **Společné texty** (hlavní okno, názvy událostí a vztahů …) jsou v `i18n/cs.ts`,
  ostatní jazyky ve stejně stavěných `sk.ts`, `en.ts` …; v komponentě `t().sekce.klíč`.
  Názvy událostí, údajů a vztahů se berou přes `labels.ts` (`eventLabel` …), ne přímo.
- **Texty funkce** patří do `features/<funkce>/texts.ts`:
  `export const tx = localized({ cs: {…}, sk: {…}, en: {…} })`, v komponentě `tx().klíč`.
  Do `cs.ts` se texty funkcí nepřidávají, aby se větve nepotkávaly.
- Texty s čísly nebo jmény jsou funkce (`found: (n: number) => …`); množné číslo
  a rod si řeší každý jazyk ve své funkci (čeština a slovenština: `pluralCs`).
- Nepřekládat doslova: text má znít jako v rodopisném programu daného jazyka
  (biřmování = confirmation, oddávající = officiant …). U víceznačných klíčů
  napsat do `cs.ts` komentář, kde se text zobrazuje.
- **Texty z jádra** (hlášky, kroky historie, shrnutí, PDF, exporty) jsou v
  `crates/atavia-core/src/i18n/cs.rs` jako dvojice `("oblast.klíč", "šablona {parametr}")`,
  ostatní jazyky ve stejně stavěných `sk.rs`, `en.rs` … (ve všech stejné klíče).
  V kódu `tr!("klíč", parametr = hodnota)`, s množným číslem `trn!("klíč", n)`
  (tvary `klíč#one`, `#few`, `#many`, `#other`), podle pohlaví `trs!("klíč", Some(sex))`
  (tvary `klíč@m`, `@f`, `@u`). Jazyk jádru nastavuje rozhraní (`set_language`).
  Test `keys_exist` hlídá, že každý použitý klíč je v `cs.rs`. Příkazy v `app/src-tauri`
  berou hlášky také odtud (`atavia_core::tr!`).
- Názvy příbuzenských vztahů se netvoří z katalogu, ale pravidly jazyka v
  `crates/atavia-core/src/kin/<jazyk>.rs` (`cs.rs`, `sk.rs`, `en.rs`, `de.rs`, `fr.rs`, `pl.rs`, `pt.rs`; jazyky bez vlastního souboru zatím `en.rs`);
  nový jazyk přidá soubor a větev v `kin/mod.rs`.
- Lidové názvy výročí svatby (`wedding.N`) se berou jen z vlastního jazyka (bez
  náhrady češtinou); jazyk uvede jen ta výročí, která jeho tradice zná.
- **Každý nový nebo změněný text se překládá hned, v témže PR, do všech jazyků** (sk, en, de, pl, fr, pt)
  podle `app/src/lib/i18n/GLOSSARY.md`; při změně významu českého textu se upraví i jeho překlady.
  Chybějící překlad by se ukázal česky, proto na něm `pr-check.sh` skončí chybou: `node .github/scripts/translations.mjs --strict`
  (rozhraní i jádro, vypíše chybějící klíče) a test jádra `all_texts_are_translated`. Text, který je ve všech
  jazycích stejný (zkratka, jen parametry), se zapíše do `SAME_EVERYWHERE` ve skriptu.
