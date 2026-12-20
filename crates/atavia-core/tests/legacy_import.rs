//! Převod starých rodokmenů na syntetických datech (skutečné rodokmeny se do repozitáře nedávají).

use std::io::Write;

use atavia_core::import_legacy_file;
use atavia_core::legacy::LegacyError;

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Novákovi</Name><Author>Test</Author><UserDefined><User1>Přezdívka</User1><User2/><User3/><User4/><User5/></UserDefined><ActivePerson>3</ActivePerson></General>
<Photos><Photo><IDNumber>0</IDNumber><Name>Svatba</Name><Year>1915</Year></Photo><Photo><IDNumber>1</IDNumber><PathIfLinked>C:\fotky\dum.jpg</PathIfLinked><Name>Dům</Name></Photo></Photos>
<Documents/><Files/>
<Groups><Group><Name>Linie</Name><Members><MemberNumber>1</MemberNumber><MemberNumber>3</MemberNumber></Members></Group></Groups>
<People>
<Person><Number>1</Number><ID>A1</ID><FirstName>Jan</FirstName><LastName>Novák</LastName><Gender>M</Gender><Locked>false</Locked><IsLiving>false</IsLiving>
<Birth><Date>12.3.1890</Date><Place>Brno</Place></Birth><Death><Date>okolo 1950</Date><Place>Brno</Place><Cause>stáří</Cause></Death><Head>true</Head>
<Occupation Primary="true"><Text>pekař</Text><From>1910</From><To>1950</To></Occupation><InsertDate>17.10.2004 14:05:22</InsertDate><LastChange>1.11.2006 9:44:46</LastChange>
<User1>Honza</User1><AdditionalText><TextLine>poznámka</TextLine></AdditionalText><Photos><PhotoNumber>0</PhotoNumber><PhotoNumber>1</PhotoNumber></Photos></Person>
<Person><Number>2</Number><ID>A2</ID><FirstName>Marie</FirstName><LastName>Nováková</LastName><BirthName>Dvořáková</BirthName><Gender>F</Gender><Locked>false</Locked><IsLiving>false</IsLiving><Head>false</Head><InsertDate/><LastChange/></Person>
<Person><Number>3</Number><ID>A3</ID><FirstName>Petr</FirstName><LastName>Novák</LastName><Gender>M</Gender><Locked>false</Locked><IsLiving>true</IsLiving><Birth><Date>1920</Date></Birth><Head>false</Head><Father>1</Father><Mother>2</Mother><InsertDate/><LastChange/></Person>
<Person><Number>4</Number><ID>A4</ID><FirstName>Eva</FirstName><LastName>Nováková</LastName><Gender>F</Gender><Locked>false</Locked><IsLiving>true</IsLiving><Birth><Date>1918</Date></Birth><Head>false</Head><Father>1</Father><Mother>2</Mother><InsertDate/><LastChange/></Person>
<Person><Number>5</Number><ID>A5</ID><FirstName>Karel</FirstName><Gender>M</Gender><Locked>false</Locked><IsLiving>true</IsLiving><Head>false</Head><Father>-2</Father><Mother>4</Mother><InsertDate/><LastChange/></Person>
</People>
<Partnerships><Partnership><Partner1>1</Partner1><Partner2>2</Partner2><Tag1>0</Tag1><Tag2>0</Tag2><Type>1</Type><WeddingDate>5.5.1915</WeddingDate><WeddingPlace>Brno</WeddingPlace><Witnesses>Josef, Anna</Witnesses></Partnership></Partnerships>
<Trees/></Ancestry>"#;

fn write_rodz(path: &std::path::Path, password: Option<&str>) {
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let mut options = zip::write::SimpleFileOptions::default();
    if let Some(pw) = password {
        options = options.with_aes_encryption(zip::AesMode::Aes256, pw);
    }
    zip.start_file("project.rodx", options).unwrap();
    zip.write_all(XML.as_bytes()).unwrap();
    zip.start_file("photos\\photo0.jpg", options).unwrap();
    zip.write_all(b"FOTO").unwrap();
    zip.start_file("heads\\head1.jpg", options).unwrap();
    zip.write_all(b"HLAVA").unwrap();
    zip.finish().unwrap();
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("atavia-legacy-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn imports_rodz_archive() {
    let path = temp("novakovi.rodz");
    write_rodz(&path, None);
    let (store, report) = import_legacy_file(&path, None).unwrap();
    assert_eq!(report.people, 5);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    // rodina Jan + Marie (sňatek) a rodina neznámý otec + Eva
    assert_eq!(report.families, 2);
    assert_eq!(store.meta("name").unwrap().as_deref(), Some("Novákovi"));
    assert_eq!(
        store.meta("custom1_label").unwrap().as_deref(),
        Some("Přezdívka")
    );

    let people = store.person_summaries().unwrap();
    let jan = people.iter().find(|p| p.given == "Jan").unwrap();
    assert_eq!(jan.birth.as_deref(), Some("12.3.1890"));
    assert_eq!(jan.death.as_deref(), Some("okolo 1950"));
    let marie = people.iter().find(|p| p.given == "Marie").unwrap();
    assert_eq!(marie.birth_surname, "Dvořáková");
    let petr = people.iter().find(|p| p.given == "Petr").unwrap();
    assert_eq!(
        store.meta("active_person").unwrap(),
        Some(petr.id.to_string())
    );

    let stats = store.stats().unwrap();
    // fotka v archivu, fotka odkazem, portrét Jana
    assert_eq!(stats.media, 3);
    assert_eq!(stats.groups, 1);
    std::fs::remove_file(&path).ok();
}

#[test]
fn password_protected_rodz() {
    let path = temp("heslo.rodz");
    write_rodz(&path, Some("tajne"));
    assert!(matches!(
        import_legacy_file(&path, None),
        Err(atavia_core::ImportError::Legacy(
            LegacyError::PasswordRequired
        ))
    ));
    let (store, _) = import_legacy_file(&path, Some("tajne")).unwrap();
    assert_eq!(store.stats().unwrap().people, 5);
    std::fs::remove_file(&path).ok();
}

#[test]
fn imports_rod_with_media_directory() {
    let path = temp("stary.rod");
    let text = "Ancestry - ulozeny stav - nemente!\r\nAutor\r\nverze 1.0.20\r\n<obecne>\r\n[nazev]\r\nStarý\r\n\
[fotky]\r\n1\r\n0\r\nFoto\r\n1920\r\n0\r\n\
<osoba>\r\n[cislo]\r\n1\r\n[jmeno]\r\nJan\r\n[prijmeni]\r\nNovák\r\n[pohlavi]\r\n1\r\n[zije]\r\n0\r\n[hlava]\r\n1\r\n[foto]\r\n1\r\n0\r\n\
<osoba>\r\n[cislo]\r\n2\r\n[jmeno]\r\nPetr\r\n[pohlavi]\r\n1\r\n[otec]\r\n1\r\n";
    let bytes = encoding_rs::WINDOWS_1250.encode(text).0;
    std::fs::write(&path, &bytes).unwrap();
    let media_dir = path.with_extension("");
    std::fs::create_dir_all(media_dir.join("foto")).unwrap();
    std::fs::create_dir_all(media_dir.join("hlavy")).unwrap();
    std::fs::write(media_dir.join("foto/foto0.jpg"), b"FOTO").unwrap();
    std::fs::write(media_dir.join("hlavy/hlava1.jpg"), b"HLAVA").unwrap();

    let (store, report) = import_legacy_file(&path, None).unwrap();
    assert_eq!(report.format, "rod");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(store.meta("name").unwrap().as_deref(), Some("Starý"));
    assert_eq!(report.people, 2);
    assert_eq!(report.families, 1);
    assert_eq!(store.stats().unwrap().media, 2);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn person_card_shows_relatives() {
    let path = temp("karta.rodz");
    write_rodz(&path, None);
    let (store, _) = import_legacy_file(&path, None).unwrap();
    let people = store.person_summaries().unwrap();
    let id = |given: &str| people.iter().find(|p| p.given == given).unwrap().id;

    let petr = store.person_card(id("Petr")).unwrap().unwrap();
    assert_eq!(petr.person.name, "Petr Novák");
    assert_eq!(petr.parents.len(), 1);
    let parents = &petr.parents[0];
    assert_eq!(parents.father.as_ref().unwrap().id, id("Jan"));
    assert_eq!(parents.mother.as_ref().unwrap().id, id("Marie"));
    assert_eq!(parents.siblings.len(), 1);
    assert_eq!(parents.siblings[0].id, id("Eva"));
    assert!(petr.groups.iter().any(|g| g == "Linie"));

    let jan = store.person_card(id("Jan")).unwrap().unwrap();
    assert!(jan.person.portrait.is_some());
    assert_eq!(jan.unions.len(), 1);
    let union = &jan.unions[0];
    assert_eq!(union.kind, "married");
    assert_eq!(union.partner.as_ref().unwrap().id, id("Marie"));
    // děti seřazené podle data narození: Eva (1918) před Petrem (1920)
    let children: Vec<_> = union.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(children, ["Eva Nováková", "Petr Novák"]);
    let wedding = union.events.iter().find(|e| e.kind == "marriage").unwrap();
    assert_eq!(wedding.date, "5.5.1915");
    assert_eq!(wedding.place, "Brno");
    let death = jan.events.iter().find(|e| e.kind == "death").unwrap();
    assert_eq!(death.details[0].value, "stáří");
    let custom = jan.attributes.iter().find(|a| a.kind == "custom1").unwrap();
    assert_eq!(custom.label.as_deref(), Some("Přezdívka"));
    assert_eq!(custom.value, "Honza");
    assert_eq!(jan.media.len(), 2);
    let stored = jan.media.iter().find(|m| m.has_data).unwrap();
    assert_eq!(
        store.media_content(stored.id).unwrap().unwrap().data,
        b"FOTO"
    );
    let linked = jan.media.iter().find(|m| !m.has_data).unwrap();
    assert_eq!(linked.linked_path.as_deref(), Some("C:\\fotky\\dum.jpg"));
    let portrait = store
        .media_content(jan.person.portrait.unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(portrait.data, b"HLAVA");

    // Karel má neznámého otce: v rodině je jen matka.
    let karel = store.person_card(id("Karel")).unwrap().unwrap();
    assert!(karel.parents[0].father.is_none());
    assert!(karel.father_unknown);
    assert_eq!(karel.parents[0].mother.as_ref().unwrap().id, id("Eva"));
    std::fs::remove_file(&path).ok();
}

/// Ancestry 1 při přepnutí formátu data zapsalo neznámá data jako „?“, i úmrtí žijících
/// osob (samo ho u žijících nezobrazovalo). Po převodu nesmí žijící osoba mít úmrtí „?“.
#[test]
fn question_mark_dates_are_unknown() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><General><Name>Otazníky</Name></General><People>
<Person><Number>1</Number><ID>1</ID><FirstName>Jan</FirstName><LastName>Novák</LastName><Gender>M</Gender><Locked>false</Locked><IsLiving>true</IsLiving><Birth><Date>?</Date></Birth><Death><Date>?</Date></Death><Head>false</Head></Person>
<Person><Number>2</Number><ID>2</ID><FirstName>Marie</FirstName><LastName>Nováková</LastName><Gender>F</Gender><Locked>false</Locked><IsLiving>true</IsLiving><Birth><Date>3.4.1950</Date></Birth><Death><Date> ?.?.? </Date></Death><Head>false</Head></Person>
<Person><Number>3</Number><ID>3</ID><FirstName>Josef</FirstName><LastName>Novák</LastName><Gender>M</Gender><Locked>false</Locked><IsLiving>false</IsLiving><Death><Date>?</Date><Place>Brno</Place></Death><Head>false</Head></Person>
</People>
<Partnerships><Partnership><Partner1>1</Partner1><Partner2>2</Partner2><Tag1>0</Tag1><Tag2>0</Tag2><Type>1</Type><WeddingDate>?</WeddingDate></Partnership></Partnerships>
</Ancestry>"#;
    let path = temp("otazniky.rodz");
    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file("project.rodx", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap();

    let (store, _) = import_legacy_file(&path, None).unwrap();
    let people = store.person_summaries().unwrap();
    let jan = people.iter().find(|p| p.given == "Jan").unwrap();
    assert!(jan.living);
    assert_eq!(jan.birth, None);
    assert_eq!(jan.death, None);
    let marie = people.iter().find(|p| p.given == "Marie").unwrap();
    assert!(marie.living);
    assert_eq!(marie.birth.as_deref(), Some("3.4.1950"));
    assert_eq!(marie.death, None);
    // zemřelý s místem úmrtí: událost zůstane, jen bez data „?“
    let josef = people.iter().find(|p| p.given == "Josef").unwrap();
    assert!(!josef.living);
    let card = store.person_card(josef.id).unwrap().unwrap();
    let death = card.events.iter().find(|e| e.kind == "death").unwrap();
    assert_eq!(death.date, "");
    assert_eq!(death.place, "Brno");
    std::fs::remove_file(&path).ok();
}
