// Odhad pohlaví nové osoby z jejího jména, aby se nemuselo pořád přepínat „neznámé“.
// Pořadí: 1. příjmení na -á (Nováková, Malá) je ženské vždy (jako v Ancestry 1),
// 2. stejné křestní jméno v rodokmenu, 3. vestavěný seznam jmen, 4. koncovka jména
// (latinské -us, ženské -a), 5. koncovka příjmení (Novotný, Kowalski / Kowalska).
// U jmen, která nosí muži i ženy (Saša), zůstane pohlaví neznámé.
// Seznam jmen je na konci souboru. Modul nemá závislosti na rozhraní, aby šel testovat samostatně (guess.test.mjs).

export type GuessedSex = "Male" | "Female";
/** Křestní jména z rodokmenu (malými písmeny, první slovo) s pohlavím jejich nositelů. */
export type TreeSexes = Record<string, string>;

const AMBIG = "?";
let table: { exact: Map<string, string>; folded: Map<string, string> } | null = null;

/** Bez diakritiky a malými písmeny (Vojtech = Vojtěch). */
function fold(s: string): string {
  return s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

function build() {
  const exact = new Map<string, string>();
  const folded = new Map<string, string>();
  const put = (map: Map<string, string>, key: string, sex: string) => {
    const was = map.get(key);
    map.set(key, was && was !== sex ? AMBIG : sex);
  };
  for (const [list, sex] of [
    [MALE, "Male"],
    [FEMALE, "Female"],
    [AMBIGUOUS, AMBIG],
  ] as const) {
    for (const w of words(list)) {
      put(exact, w.toLowerCase(), sex);
      put(folded, fold(w), sex);
    }
  }
  return { exact, folded };
}

/** Pohlaví podle vestavěného seznamu: "Male", "Female", "?" (nosí ho obě), nebo null (neznámé jméno). */
export function listSex(name: string): string | null {
  table ??= build();
  const key = name.toLowerCase();
  return table.exact.get(key) ?? table.folded.get(fold(name)) ?? null;
}

/** První křestní jméno malými písmeny („Jan Nepomuk“ → „jan“), bez uvozovek a teček. */
export function nameKey(given: string): string {
  const first = given.trim().split(/\s+/)[0] ?? "";
  return first.replace(/^[^\p{L}]+|[^\p{L}]+$/gu, "").toLowerCase();
}

function byGiven(given: string, tree: TreeSexes): GuessedSex | null {
  const key = nameKey(given);
  if (key.length < 2) return null;
  // spojená jména (Jean-Pierre) i podle první části
  const keys = key.includes("-") ? [key, key.split("-")[0]] : [key];
  for (const k of keys) {
    const fromTree = tree[k];
    if (fromTree === "Male" || fromTree === "Female") return fromTree;
    const fromList = listSex(k);
    if (fromList === AMBIG) return null;
    if (fromList) return fromList as GuessedSex;
  }
  // neznámé jméno: latinské -us je mužské (Wenceslaus), jméno na -a ženské (Ludmila)
  if (/us$/.test(key) && key.length > 3) return "Male";
  if (/a$/.test(key) && key.length > 2) return "Female";
  return null;
}

/** Příjmení na -á je vždy ženské (Nováková, Malá), jako v Ancestry 1. */
export function femaleBySurname(surname: string): boolean {
  const s = surname.trim();
  return s.length >= 2 && /á$/i.test(s);
}

function bySurname(surname: string): GuessedSex | null {
  const s = surname.trim().toLowerCase();
  if (s.length < 3) return null;
  // přídavná jména (Novotný, Dvorský) jsou mužská
  if (/ý$/.test(s)) return "Male";
  // bez diakritiky psané -ova (Novakova) a polská -ska/-cka jsou ženská, -ski/-cki mužská
  if (/(ova|ska|cka|dzka)$/.test(s)) return "Female";
  if (/(ski|cki|dzki)$/.test(s)) return "Male";
  return null;
}

/** Odhad pohlaví podle jména; null = nejde odhadnout. */
export function guessSex(given: string, surname: string, tree: TreeSexes = {}): GuessedSex | null {
  if (femaleBySurname(surname)) return "Female";
  return byGiven(given, tree) ?? bySurname(surname);
}

// Vestavěný seznam křestních jmen pro odhad pohlaví nové osoby. Sestavený pro Atavii:
// česká a slovenská jména dnešní i ze starých matrik, jejich latinské a německé zápisy
// a běžná jména dalších jazyků programu. Jména, která nosí muži i ženy, jsou v AMBIGUOUS
// a pohlaví se u nich neodhaduje. Velikost písmen nehraje roli.

export const MALE = `
Adalbert Adalbertus Adam Adamus Adolf Adolph Adrian Adrián Albert Albertus Albín Albrecht Aleš
Alexandr Alexander Alexej Alfons Alfred Alois Aloysius Aloys Ambrož Ambrosius Andrej Andreas Anděl
Antonín Anton Antonius Anastáz Arnošt Ernst Augustin Augustinus August Augustus Bartoloměj Bartholomaeus
Bartholomäus Bartolomej Bartłomiej Bedřich Benedikt Benedictus Benedict Benjamín Benjamin Bernard Bernardus Bernhard
Blažej Blasius Blasus Bohdan Bohumil Bohumír Bohuslav Boleslav Bolesław Bonifác Bořek Bořivoj Božetěch
Branislav Bronislav Bruno Břetislav Čeněk Ctibor Ctirad Cyril Cyrillus Dalibor Daniel Danielus David
Denis Dobroslav Dominik Dominicus Dušan Eduard Edvard Eduardus Emanuel Emil Erich Erik Ervín Eugen
Evžen Fabián Felix Ferdinand Ferdinandus Filip Philipp Philippus Florián Florian Florianus František Franciscus
Franz Franta Frantisek Ferenc Fridolín Fridrich Friedrich Fridericus Gabriel Gašpar Kašpar Caspar Gustav
Gerhard Georg Georgius Gregor Gregorius Hanuš Havel Gallus Heinrich Henricus Hynek Hubert Hugo Hugolín
Ignác Ignatius Ignaz Igor Ivan Ivo Jakub Jacobus Jakob Jáchym Joachim Joachimus Jan Johann Johannes Joannes
Ioannes Ján János Jaromír Jaroslav Jeroným Hieronymus Jindřich Jiří Jiri Juraj Jozef Josef Joseph Josephus
József Julius Julián Justin Kamil Karel Karl Carolus Kazimír Kilián Klement Clemens Konrád Konstantin Kristián
Kryštof Christoph Christophorus Kvido Ladislav Ladislaus Lambert Leo Leonard Leopold Leopoldus Libor Lubomír
Ľubomír Lubor Luboš Ludvík Ludwig Ludovicus Lukáš Lucas Lukas Marcel Marek Marcus Martin Martinus Matěj
Mathias Matthias Mathaeus Matthaeus Matyáš Matouš Matúš Maxmilián Maximilian Metoděj Methodius Michal Michael
Mikuláš Nicolaus Nikolaus Miloslav Miloš Milan Miroslav Mojmír Norbert Oldřich Ondřej Oskar Otakar Otokar
Ota Otto Patrik Pavel Paulus Paul Petr Petrus Peter Prokop Procopius Přemysl Radek Radim Radomír Radoslav
Radovan Rafael Raimund Richard Robert Roman Rostislav Rudolf Rudolph Řehoř Samuel Sebastián Sebastian
Sebastianus Silvestr Simon Šimon Slavomír Stanislav Stanislaus Štěpán Stephanus Stefan Štefan Svatopluk
Svatoslav Tadeáš Thaddaeus Teodor Theodor Tobiáš Tomáš Thomas Thomasius Urban Václav Wenzel Wenceslaus
Wenzeslaus Venceslaus Vaclav Valentin Valentinus Vavřinec Laurentius Lorenz Vendelín Viktor Vilém Wilhelm
Vincenc Vincentius Vinzenz Vít Vitus Vladimír Vladislav Vlastimil Vlastislav Vojtěch Vojtech Vratislav
Zbyněk Zdeněk Zdenek Zikmund Sigismund Sigmund Zoltán Žigmund Jaromil Jarmil Kornel Cornelius Damián
Erazim Erasmus Eliáš Elias Emerich Imrich Gejza Gustáv Hermann Herman Ivan Izidor Jonáš Jozue Jordán
Kajetán Klaudius Kristof Lubomil Medard Melichar Melchior Mořic Moritz Narcis Oto Pankrác Pius Polykarp
Rehoř Robin Servác Severín Teofil Timotej Tibor Tichon Valdemar Valerián Vavrinec Vendel Vincent Vojen
Xaver Xaverius Zachariáš Zdislav Zbyšek Bohuš Dobromil Drahomír Drahoslav Jaroš Kamil Lumír Milík Milivoj
Miroš Mstislav Neklan Radoš Soběslav Spytihněv Vratislav Záboj Zbyhněv Benno Bonifatius Burian Dalimil
Ondrej Peter Pavol Ľudovít Ľuboš Ľubor Jozef Juro Ďuro Mikuláš Imre István Péter Pál Mihály Sándor Tamás
Lajos Gyula Béla Géza Ödön Jenő Dezső Andrzej Krzysztof Wojciech Stanisław Tomasz Piotr Paweł Jakub Kazimierz
Władysław Zbigniew Grzegorz Mateusz Marcin Łukasz Maciej Józef Franciszek Wacław Henryk Jerzy Ryszard
John James William George Charles Henry Edward Thomas Robert Michael David Richard Joseph Frank Harry Walter
Arthur Albert Fred Frederick Samuel Ernest Alfred Louis Ralph Roy Eugene Howard Carl Raymond Kenneth Donald
Steven Stephen Paul Mark Brian Kevin Jason Matthew Gary Timothy Larry Jeffrey Scott Eric Andrew Patrick
Jean-Pierre Pierre Jacques Philippe Michel Alain Bernard Louis François Henri André Marcel René Claude-Henri
Guillaume Étienne Nicolas Antoine Julien Mathieu Sébastien Olivier Yves Gérard Jules Lucien Maurice
Hans Fritz Kurt Günter Günther Gerhard Helmut Heinz Werner Klaus Jürgen Dieter Horst Manfred Wolfgang Uwe
Rainer Bernd Ulrich Matthäus Sepp Jörg Lothar Konrad Ludwig Siegfried Walther
João José António Antonio Manuel Francisco Joaquim Luís Luiz Carlos Pedro Paulo Miguel Rui Fernando Jorge
Sérgio Ricardo Rafael Tiago Diogo Gonçalo Vasco Afonso Duarte Giuseppe Giovanni Mario Luigi Francesco
Marco Alessandro Lorenzo Matteo Juan Pablo Diego Alejandro Javier Sergio Mohamed Muhammad Ahmed Ali
Kuba Honza Jarda Pepa Pepík Láďa Ferda Vašek Venca Tonda Toník Jirka Jeník Jenda Mirek Franta Fanda
Vojta Péťa Kája Ota Mikeš Matýsek Bohouš Lojza Kryšpín Kliment Jakoubek Ilja Nikita Luca Joshua Mustafa Marián Tony Noah
Mahmud Mehmet Elia Bonaventura Kosma Juda Jona Ezra Barnaba Mykola Nikolaj Jiljí
Tadeusz Szymon Bartosz Jędrzej Walenty Wincenty Antoni Ignacy Jacek Błażej Wawrzyniec Michał Mikołaj Sławomir
Jarosław Mirosław Radosław Przemysław Zdzisław Czesław Wiesław Mieczysław Zygmunt Leszek Lech Zenon Ludwik Feliks
Hieronim Bogdan Bogusław Bronisław Cezary Cyprian Dariusz Dawid Edmund Eugeniusz Fabian Fryderyk Gerard Hipolit
Jarema Jeremi Julian Juliusz Kacper Kajetan Karol Klemens Konstanty Ksawery Leon Lucjan Łucjan Maksymilian Marceli
Maurycy Miłosz Onufry Patryk Remigiusz Roch Seweryn Sylwester Szczepan Tymoteusz Waldemar Walerian Wiktor Wit
Witold Włodzimierz Zenobiusz Ziemowit Janusz Arkadiusz Ambroży Alojzy Aleksander Aleksy Augustyn Dionizy Euzebiusz
Gabryel Gracjan Idzi Jozafat Kasper Makary Nikodem Paschalis Rajmund Romuald Tytus Zachariasz
Achim Alwin Anselm Arno Arnold Axel Balthasar Berthold Bertram Bodo Burkhard Burghard Carsten Karsten Christian
Christof Detlef Diethard Dietmar Dietrich Eberhard Eckhard Eckart Edgar Egon Ekkehard Emmerich Engelbert Erhard
Erwin Ewald Falk Friedhelm Friedolin Gebhard Gerd Gernot Gert Gilbert Gottfried Gotthard Gotthilf Gottlieb
Gottlob Götz Hannes Harald Hartmut Hartwig Heiner Heiko Helmuth Hellmut Henning Herbert Heribert Holger Ingo
Isidor Jens Jochen Jörn Jost Kaspar Kilian Knut Koloman Leonhard Leonhardt Levin Lutz Magnus Markus Max
Meinhard Meinrad Nepomuk Niklas Olaf Ortwin Oswald Otmar Ottmar Ottokar Pankraz Reiner Reinhard Reinhold Roland
Rolf Rupert Rupprecht Ruprecht Rüdiger Severin Siegbert Siegmund Silvester Stephan Sven Thaddäus Theobald Thilo
Tilo Till Timm Tobias Torsten Thorsten Udo Ulf Veit Volker Volkmar Wendelin Wilfried Willi Willy Willibald
Winfried Wolf Wolfram Zacharias Alexius Leonhardus Rochus Cyriakus Dionys Eustachius Hannß Joh Jos Friedr Wilh
Ägidius Aegidius Hinrich Klaas Harm Jobst Cord Curt Conrad Christoffel Claus Eggert Detlev Peer Jürg Urs Lenz
Hias Wastl Poldi Ferdl Schorsch
`;

export const FEMALE = `
Ada Adéla Adela Adelheid Adolfína Agáta Agatha Agnes Anežka Agnieszka Aloisie Aloysia Alžběta Alžbeta
Elisabetha Elisabeth Elizabeth Elisabetta Elżbieta Erzsébet Amálie Amalia Amalie Anastázie Anastasia Andrea
Anděla Angela Angelika Anna Anne Ann Anni Antonie Antonia Antonína Apolena Apollonia Apolonie Arnoštka Aurelie
Barbora Barbara Bára Beáta Beata Bedřiška Berta Bertha Blanka Blažena Bohdana Bohumila Bohuslava Bojana
Božena Brigita Bridget Cecílie Cecilia Cecílie Ctislava Dagmar Dana Daniela Danuše Darina Dita Dobromila
Dominika Dorota Dorothea Dorotea Drahomíra Drahoslava Edita Eleonora Eliška Ellen Elsa Else Emílie Emilie
Emilia Ema Emma Erika Ernestina Ester Estera Eugenie Eva Eve Evelína Evženie Františka Francisca Franziska
Franciszka Gabriela Gertruda Gertrud Gisela Hana Hanna Hannah Hedvika Hedwig Helena Helene Hermína Ilona
Irena Irene Iva Ivana Ivona Izabela Jana Jarmila Jaroslava Jindřiška Johanna Joanna Joana Jiřina Josefa
Josefína Josepha Josephine Józefa Judita Julie Julia Juliana Julianna Justina Kamila Karla Karolína Karolina
Caroline Kateřina Katarína Katharina Catharina Catherine Katherine Katalin Klára Clara Klára Klotilda
Kristina Christina Christine Krystyna Kunhuta Cunegundis Kunigunde Květa Květoslava Laura Lenka Leona
Leontýna Libuše Lída Lidmila Lucie Lucia Lucy Ludmila Ludmilla Luisa Luise Louise Lýdie Lydia Magdaléna
Magdalena Magdalene Madeleine Mahulena Marcela Margita Markéta Margaretha Margarethe Margaret Margit
Małgorzata Maria Marie Mária Mariana Marianna Marianne Marina Marta Martha Martina Matylda Mathilde Milada
Milena Miloslava Miluše Miroslava Monika Naděžda Natálie Natalia Nela Nikol Olga Otilie Ottilie Otýlie Pavla
Pavlína Paulina Petra Petronila Pavlína Radka Radmila Regina Renata Rosalie Rosalia Rozálie Rozálie Rosa
Rose Rozina Růžena Salomena Salomea Sára Sarah Sabina Scholastika Simona Sofie Sophie Sophia Zofia Žofie
Žofia Stanislava Stephanie Štěpánka Susanna Susanne Zuzana Svatava Světla Šárka Tamara Taťána Tereza Terezie
Theresia Therese Teresa Terézia Thekla Tekla Ursula Uršula Valerie Valérie Vanda Věra Vera Veronika Veronica
Vilemína Wilhelmina Viktorie Victoria Vlasta Vladimíra Vladislava Wenceslava Václava Zdeňka Zdenka Zdislava
Zita Zora Zoe Zuzanna Žaneta Alena Alenka Adriana Agnesa Alica Anka Apolónia Beáta Bernadeta Daniela Dorota
Ema Eleonóra Erzsébet Filoména Gizela Hedviga Ida Ilona Irena Jolana Júlia Justína Kornélia Ľudmila Ľubica
Magda Mariana Matilda Michaela Mónika Oľga Rozália Silvia Sylvie Sylva Terézia Valéria Viera Zlatica Zuzka
Anikó Erika Etelka Ibolya Ilonka Irén Jolán Judit Julianna Katalin Klára Mária Piroska Rozália Teréz Zsófia
Mariola Jadwiga Halina Barbara Bożena Danuta Grażyna Krystyna Wanda Urszula Jolanta Beata Dorota Ewa Iwona
Mary Margaret Dorothy Helen Ruth Mildred Frances Alice Florence Ethel Lillian Edna Gladys Doris Evelyn Grace
Rose Mabel Hazel Irene Louise Martha Esther Jennifer Linda Patricia Susan Deborah Karen Nancy Betty Sandra
Jessica Ashley Amanda Emily Elizabeth Olivia Sophia Isabella Abigail Chloe Charlotte Amelia
Marie-Claire Jeanne Françoise Monique Catherine Nathalie Isabelle Sylvie Christiane Madeleine Suzanne
Brigitte Céline Juliette Hélène Élise Mathilde Geneviève Thérèse Odette Simone Yvonne Josette Colette
Gertraud Hildegard Ingrid Ursel Waltraud Elfriede Erna Frieda Hedwig Herta Hertha Ilse Irmgard Liselotte
Lieselotte Margarete Renate Ruth Sieglinde Edeltraud Elfriede Anneliese
Ana Beatriz Carla Catarina Conceição Fernanda Francisca Inês Isabel Joana Leonor Lúcia Luísa Margarida
Mariana Rita Sofia Teresa Graça Rosário Fátima Giulia Francesca Chiara Giovanna Lucía Carmen Dolores Pilar
Mercedes Rocío Montserrat Inés Isabel Ingeborg Kirsten Astrid Karin Birgit
Máňa Mařenka Maruška Andula Anička Bětka Kačka Kača Terka Lojzička Pepička Fanynka Rézi Rézinka Bětuška
Lída Liduška Ludmilka Mája Majka Zdenička Zdenča Barča Dorka Johana Rozára Ráchel Rebeka Mirka Jarka Lenička
Dagmara Romana Žofka Kristýna Kristína Nikoleta Nina Noemi Olívia Patrícia Ráchel Renáta Šarlota
Beatrycze Bronisława Katarzyna Stanisława Władysława Genowefa Wiktoria Antonina Apolonia Petronela Pelagia Brygida
Józefina Kunegunda Stefania Janina Justyna Kazimiera Leokadia Łucja Marcjanna Marcelina Michalina Mieczysława
Rozalia Róża Tomira Walentyna Waleria Weronika Zenobia Aniela Balbina Cecylia Czesława Eufrozyna Ewelina Felicja
Honorata Ludwika Bogumiła Jagna
Adelgunde Afra Agathe Alberta Alma Aloisia Angelica Annemarie Annette Antje Armgard Auguste Augusta Babette
Beate Benedikta Bernadette Bernhardine Bettina Bianka Brunhilde Cäcilia Cäcilie Caecilia Carola Christa
Christel Christiana Claudia Clothilde Cordula Cornelia Crescentia Creszentia Dietlinde Dorothee Edda Edith
Eleonore Elke Elli Elly Elsbeth Emmy Erdmute Ernestine Eugenia Euphemia Euphrosina Felicitas Felizitas Franzi
Friederike Genoveva Gerda Gerlinde Gertrude Gerti Gretchen Grete Gretel Gudrun Gundula Hanne Hannelore Hedi
Heide Heidi Heidemarie Heidrun Heike Helga Henriette Henrike Hermine Hilda Hilde Hildegund Hiltrud Ilka Imma
Inge Inka Irma Irmtraud Isolde Jakobine Josefine Judith Julchen Jutta Karoline Kathrin Katrin Käthe Kreszentia
Kreszenz Kunigunda Leni Leonore Leopoldine Lina Liesbeth Lisbeth Liesl Lore Loni Lotte Ludowika Luitgard Luzia
Mali Marga Margot Margret Marlene Marlies Mathilda Mechthild Meta Minna Mizzi Nannette Notburga Ottilia Paula
Pauline Philippine Regine Reinhilde Resi Rosalinde Rosemarie Rosina Rosine Roswitha Sabine Selma Sibylla
Sibylle Sigrid Silke Stefanie Stephania Thea Theres Theresa Traude Traudl Trude Ulrike Ute Verena Viktoria
Vreni Walburga Walpurga Wilhelmine Wilma Zäzilia Barbla Trine Geesche Gesche Wiebke Antke Swantje Frauke Imke
Kunigund Margaretta Annamaria Mariechen Dorothe
`;

/** Jména, která v našich krajích nosí muži i ženy: pohlaví se neodhaduje. */
export const AMBIGUOUS = `
Saša Sasha Nikola Nicola Míša Mischa Jára Sláva Míla Mira Míra Kim Alex Alexis Dominique Claude
Camille Jean Jo Jordan Robin Andy Chris Charlie Sam Jamie Jessie Kelly Leslie Lou Toni Dani Mischka
Maxi Vlasťa Jožka Stáňa Zdena Jiřa René Renée Noa Eli Ariel Kai Luka Gabi Ali
Marian Joan
`;

/** Rozdělí seznam na jednotlivá jména. */
export function words(list: string): string[] {
  return list.split(/\s+/).filter(Boolean);
}
