//! Příbuzní a pojmenování vztahů na vymyšlené rodině.

use atavia_core::gedcom::{self, GedcomImportOptions};
use atavia_core::kin::Kin;
use atavia_core::{
    Name, NameKind, PersonData, PersonId, PersonRef, Relative, RelativeSource, Sex, Store,
    UnionKind, tree::TreeOptions,
};

fn data(given: &str, sex: Sex) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Testovací".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

struct T(Store);

impl T {
    fn person(&mut self, given: &str, sex: Sex) -> PersonId {
        self.0.create_person(&data(given, sex)).unwrap()
    }
    fn marry(&mut self, a: PersonId, b: PersonId) -> i64 {
        self.0
            .add_relative(a, Relative::Partner, &RelativeSource::Existing(b))
            .unwrap();
        let card = self.0.person_card(a).unwrap().unwrap();
        card.unions
            .iter()
            .find(|u| u.partner.as_ref().map(|p| p.id) == Some(b))
            .unwrap()
            .family_id
    }
    fn child(&mut self, parent: PersonId, family: Option<i64>, given: &str, sex: Sex) -> PersonId {
        self.0
            .add_relative(
                parent,
                Relative::Child { family },
                &RelativeSource::New(data(given, sex)),
            )
            .unwrap()
    }
    fn set_kind(&mut self, family: i64, kind: UnionKind) {
        self.0.update_family(family, kind, &[]).unwrap();
    }
    fn names(&self, of: PersonId, kind: Kin) -> Vec<String> {
        let mut v: Vec<String> = self
            .0
            .kin(of, kind)
            .unwrap()
            .into_iter()
            .map(|p| p.name.split(' ').next().unwrap().to_string())
            .collect();
        v.sort();
        v
    }
    fn rel(&self, from: PersonId, to: PersonId) -> String {
        self.0.relationship(from, to).unwrap().unwrap().name
    }
}

#[test]
fn relatives_and_relationship_names() {
    use Sex::{Female as F, Male as M};
    let mut t = T(Store::in_memory().unwrap());
    let g1 = t.person("Děd", M);
    let g2 = t.person("Babička", F);
    let gf = t.marry(g1, g2);
    let father = t.child(g1, Some(gf), "Otec", M);
    let uncle = t.child(g1, Some(gf), "Strýc", M);
    let aunt = t.child(g1, Some(gf), "Teta", F);
    let mother = t.person("Matka", F);
    let ff = t.marry(father, mother);
    let a = t.child(father, Some(ff), "Adam", M);
    let sister = t.child(father, Some(ff), "Sestra", F);
    let mother2 = t.person("Druhá", F);
    let ff2 = t.marry(father, mother2);
    let half = t.child(father, Some(ff2), "Nevlastní", M);
    let uw = t.person("Strýcová", F);
    let fu = t.marry(uncle, uw);
    let cousin = t.child(uncle, Some(fu), "Bratranec", M);
    let _cousin2 = t.child(aunt, None, "Sestřenice", F);
    let sh = t.person("Švagr", M);
    let fs = t.marry(sister, sh);
    let nephew = t.child(sister, Some(fs), "Synovec", M);
    let wife = t.person("Manželka", F);
    let fa = t.marry(a, wife);
    let wf = t.person("Tchán", M);
    let wm = t.person("Tchyně", F);
    let fw = t.marry(wf, wm);
    t.0.add_relative(
        wf,
        Relative::Child { family: Some(fw) },
        &RelativeSource::Existing(wife),
    )
    .unwrap();
    let wb = t.child(wf, Some(fw), "Bratr", M);
    let son = t.child(a, Some(fa), "Syn", M);
    let sw = t.person("Snacha", F);
    t.marry(son, sw);

    // seznamy příbuzných
    assert_eq!(t.names(a, Kin::Cousins), ["Bratranec", "Sestřenice"]);
    assert_eq!(t.names(a, Kin::Uncles), ["Strýc"]);
    assert_eq!(t.names(a, Kin::Aunts), ["Strýcová", "Teta"]);
    assert_eq!(t.names(a, Kin::Siblings), ["Nevlastní", "Sestra"]);
    assert_eq!(t.names(a, Kin::Nephews), ["Synovec"]);
    assert_eq!(t.names(a, Kin::BrothersInLaw), ["Bratr", "Švagr"]);
    assert_eq!(t.names(a, Kin::ParentsInLaw), ["Tchyně", "Tchán"]);
    assert_eq!(t.names(a, Kin::DaughtersInLaw), ["Snacha"]);
    assert_eq!(t.names(a, Kin::Grandparents), ["Babička", "Děd"]);
    assert_eq!(t.names(son, Kin::Grandfathers), ["Otec", "Tchán"]);
    assert_eq!(t.names(g1, Kin::Descendants).len(), 10);

    // pojmenování vztahů
    assert_eq!(t.rel(a, cousin), "bratranec z otcovy strany");
    assert_eq!(t.rel(cousin, a), "bratranec z otcovy strany");
    assert_eq!(t.rel(a, g1), "děd z otcovy strany");
    assert_eq!(t.rel(a, sister), "sestra");
    assert_eq!(t.rel(a, half), "nevlastní bratr");
    assert_eq!(t.rel(a, uncle), "strýc z otcovy strany");
    assert_eq!(t.rel(a, nephew), "synovec");
    assert_eq!(t.rel(a, wife), "manželka");
    assert_eq!(t.rel(a, wf), "tchán");
    assert_eq!(t.rel(a, wb), "švagr");
    assert_eq!(t.rel(a, sh), "švagr");
    assert_eq!(t.rel(a, sw), "snacha");
    assert_eq!(t.rel(a, uw), "manželka strýce z otcovy strany");
    assert_eq!(t.rel(g1, nephew), "pravnuk");
    assert_eq!(t.rel(nephew, uncle), "prastrýc z matčiny strany");

    // cesta a společní předci
    let r = t.0.relationship(a, cousin).unwrap().unwrap();
    assert!(r.blood);
    let links: Vec<&str> = r.path.iter().map(|s| s.link.as_str()).collect();
    assert_eq!(links, ["", "otec", "otec", "syn", "syn"]);
    assert_eq!(r.common_ancestors.len(), 2);
    let r = t.0.relationship(a, wb).unwrap().unwrap();
    assert!(!r.blood);
    assert_eq!(r.path.len(), 4);

    // nespojené osoby
    let alone = t.person("Cizí", M);
    assert!(t.0.relationship(a, alone).unwrap().is_none());
}

/// Přiženění příbuzní se počítají jako v Ancestry 1: jen přes sňatek.
#[test]
fn relatives_by_marriage() {
    use Sex::{Female as F, Male as M};
    let mut t = T(Store::in_memory().unwrap());
    let g1 = t.person("Děd", M);
    let father = t.child(g1, None, "Otec", M);
    let uncle = t.child(g1, None, "Strýc", M);
    let aunt = t.child(g1, None, "Teta", F);
    let mother = t.person("Matka", F);
    let ff = t.marry(father, mother);
    let ego = t.child(father, Some(ff), "Já", M);
    let brother = t.child(father, Some(ff), "Bratr", M);
    let sister = t.child(father, Some(ff), "Sestra", F);

    // strýc: manželka, bývalá manželka a družka; teta: manžel
    let aunt2 = t.person("Strýcová", F);
    let fu = t.marry(uncle, aunt2);
    t.child(uncle, Some(fu), "Bratranec", M);
    for (name, kind) in [
        ("Rozvedená", UnionKind::Divorced),
        ("Družka", UnionKind::Partners),
    ] {
        let p = t.person(name, F);
        let f = t.marry(uncle, p);
        t.set_kind(f, kind);
    }
    let uncle2 = t.person("Tetin", M);
    t.marry(aunt, uncle2);
    // dítě přiženěné tety z jiného svazku není bratranec
    t.child(aunt2, None, "Cizí", M);
    // matka si po otci vzala jeho bratra, tetou se tím nestala
    t.marry(uncle, mother);

    // manželka se sourozenci, jejich protějšky a dětmi
    let wf = t.person("Tchán", M);
    let wife = t.child(wf, None, "Manželka", F);
    let fw = t.marry(ego, wife);
    t.child(ego, Some(fw), "Syn", M);
    let wb = t.child(wf, None, "Ženin", M);
    let ws = t.child(wf, None, "Ženina", F);
    let wbw = t.person("Ženina2", F);
    t.marry(wb, wbw);
    let wsh = t.person("Ženin2", M);
    t.marry(ws, wsh);
    t.child(wb, None, "Synovec2", M);
    t.child(ws, None, "Neteř2", F);

    // protějšky vlastních sourozenců a jejich děti
    let bw = t.person("Bratrova", F);
    t.marry(brother, bw);
    let sp = t.person("Druh", M);
    let fs = t.marry(sister, sp);
    t.set_kind(fs, UnionKind::Partners);
    t.child(sister, Some(fs), "Neteř", F);

    assert_eq!(t.names(ego, Kin::Uncles), ["Strýc", "Tetin"]);
    assert_eq!(t.names(ego, Kin::Aunts), ["Strýcová", "Teta"]);
    assert_eq!(
        t.names(ego, Kin::UnclesAndAunts),
        ["Strýc", "Strýcová", "Teta", "Tetin"]
    );
    assert_eq!(t.names(ego, Kin::Cousins), ["Bratranec"]);
    assert_eq!(t.names(ego, Kin::Nephews), ["Synovec2"]);
    assert_eq!(t.names(ego, Kin::Nieces), ["Neteř", "Neteř2"]);
    assert_eq!(t.names(ego, Kin::BrothersInLaw), ["Ženin", "Ženin2"]);
    assert_eq!(
        t.names(ego, Kin::SistersInLaw),
        ["Bratrova", "Ženina", "Ženina2"]
    );

    // sourozenci družky ani jejich děti přiženění nejsou
    t.set_kind(fw, UnionKind::Partners);
    assert!(t.names(ego, Kin::BrothersInLaw).is_empty());
    assert_eq!(t.names(ego, Kin::Nephews), Vec::<String>::new());
}

#[test]
fn parents_who_are_cousins() {
    use Sex::{Female as F, Male as M};
    let mut t = T(Store::in_memory().unwrap());
    // prarodiče Děd a Babička, jejich děti Syn a Dcera
    let g1 = t.person("Děd", M);
    let g2 = t.person("Babička", F);
    let gf = t.marry(g1, g2);
    let son = t.child(g1, Some(gf), "Syn", M);
    let daughter = t.child(g1, Some(gf), "Dcera", F);
    let sw = t.person("Snacha", F);
    let fs = t.marry(son, sw);
    let x = t.child(son, Some(fs), "Bratranec", M);
    let dh = t.person("Zeť", M);
    let fd = t.marry(daughter, dh);
    let y = t.child(daughter, Some(fd), "Sestřenice", F);
    let fxy = t.marry(x, y);
    let z = t.child(x, Some(fxy), "Vnuk", M);

    let k = t.0.parents_kinship(x, y).unwrap().unwrap();
    assert_eq!(k.father_is, "bratranec");
    assert_eq!(k.mother_is, "sestřenice");
    let mut common: Vec<i64> = k.common_ancestors.iter().map(|p| p.id).collect();
    common.sort();
    assert_eq!(common, vec![g1, g2]);
    assert!(!k.more);

    // Snacha a Zeť jsou bratranec a sestřenice: další společný předek z jiné linie, vzdálenější
    let p1 = t.person("Praotec", M);
    for c in [sw, dh] {
        let q = t.child(p1, None, "Mezi", M);
        t.0.add_relative(
            c,
            atavia_core::Relative::Parent,
            &atavia_core::RelativeSource::Existing(q),
        )
        .unwrap();
    }
    let k = t.0.parents_kinship(x, y).unwrap().unwrap();
    assert!(k.more);

    // nepříbuzní rodiče
    assert!(t.0.parents_kinship(son, sw).unwrap().is_none());
    let _ = z;
}

/// Boris a Beata se rozvedli a znovu vzali, Karel je zapsaný v obou svazcích.
/// Lída jen ve druhém. Marek je Borisův syn s Danou.
const REMARRIED: &str = "0 HEAD
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Boris /Testovací/
1 SEX M
0 @I2@ INDI
1 NAME Beata /Testovací/
1 SEX F
0 @I3@ INDI
1 NAME Karel /Testovací/
1 SEX M
0 @I4@ INDI
1 NAME Dana /Testovací/
1 SEX F
0 @I5@ INDI
1 NAME Marek /Testovací/
1 SEX M
0 @I6@ INDI
1 NAME Lída /Testovací/
1 SEX F
0 @I7@ INDI
1 NAME Zdeněk /Testovací/
1 SEX M
0 @F1@ FAM
1 HUSB @I1@
1 WIFE @I2@
1 CHIL @I3@
1 CHIL @I7@
1 MARR
2 DATE 3 DEC 1938
1 DIV Y
0 @F2@ FAM
1 HUSB @I1@
1 WIFE @I2@
1 CHIL @I3@
1 CHIL @I6@
1 MARR
2 DATE 11 JUL 1942
0 @F3@ FAM
1 HUSB @I1@
1 WIFE @I4@
1 CHIL @I5@
0 TRLR
";

#[test]
fn couple_married_again_after_divorce() {
    let path = std::env::temp_dir().join(format!("atavia-remarried-{}.ged", std::process::id()));
    std::fs::write(&path, REMARRIED).unwrap();
    let (store, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    let _ = std::fs::remove_file(&path);
    let t = T(store);
    let id = |given: &str| {
        let ids = t.0.person_ids().unwrap();
        ids.into_iter()
            .find(|&p| t.0.person_ref(p).unwrap().unwrap().name.contains(given))
            .unwrap()
    };
    let (boris, beata) = (id("Boris"), id("Beata"));
    let card = t.0.person_card(boris).unwrap().unwrap();
    assert_eq!(card.unions.len(), 3);
    assert_eq!(t.names(boris, Kin::Partners), ["Beata", "Dana"]);
    // platí nová svatba, ne dřívější rozvod
    assert_eq!(t.rel(boris, beata), "manželka");
    assert_eq!(t.rel(beata, boris), "manžel");
    // dítě zapsané v obou svazcích je nevlastním sourozencem jen jednou
    let card = t.0.person_card(id("Marek")).unwrap().unwrap();
    let half: Vec<_> = card.parents[0]
        .paternal_half_siblings
        .iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(half, [id("Karel"), id("Zdeněk"), id("Lída")]);

    // děti týchž rodičů z různých svazků jsou vlastní sourozenci
    let (zdenek, lida, marek) = (id("Zdeněk"), id("Lída"), id("Marek"));
    let family = &t.0.person_card(zdenek).unwrap().unwrap().parents[0];
    let ids = |v: &[PersonRef]| v.iter().map(|p| p.id).collect::<Vec<_>>();
    assert_eq!(ids(&family.siblings), [id("Karel"), lida]);
    assert_eq!(family.sibling_families.len(), 1);
    assert_ne!(family.sibling_families[&lida], family.family_id);
    assert_eq!(ids(&family.paternal_half_siblings), [marek]);
    assert!(family.maternal_half_siblings.is_empty());
    assert_eq!(t.rel(zdenek, lida), "sestra");
    assert_eq!(t.rel(zdenek, marek), "nevlastní bratr");

    // strom se sourozenci je ukáže všechny pod jedněmi rodiči a každého jednou
    let options = TreeOptions {
        siblings: true,
        ..Default::default()
    };
    let graph = t.0.tree_graph(zdenek, 1, 1, &options).unwrap().unwrap();
    assert_eq!(graph.families.len(), 1);
    assert_eq!(graph.families[0].children, [id("Karel"), zdenek, lida]);
    // širší rodina také
    let wide = t.0.family_tree(zdenek, None, true, false).unwrap().unwrap();
    assert_eq!(wide.graph.families[0].children, [id("Karel"), zdenek, lida]);
}
