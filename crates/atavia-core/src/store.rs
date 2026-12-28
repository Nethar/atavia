//! Soubor rodokmenu `.atavia`: jedna databáze SQLite.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension, config::DbConfig, params};
use thiserror::Error;

use crate::date::{DateQualifier, GenDate};
use crate::model::{Name, NameKind, Person, PersonId, PersonSummary, Sex, TreeStats};
use crate::numbers::NEW_PERSON;
use crate::web::data::cmp_cs;

/// Verze schématu databáze. Zvyšuje se při změně tabulek, kterou by starší verze
/// programu nezvládla. Soubor s vyšší verzí starší program odmítne otevřít.
///
/// Doplňky, které starší verze bez potíží přehlédne (nový sloupec s výchozí hodnotou,
/// který starší kód nečte), verzi nezvyšují: založí je `ensure_additions` při každém
/// otevření, takže rodokmen dál otevře i starší verze programu.
pub const SCHEMA_VERSION: i64 = 7;

/// Identifikace souboru programu v hlavičce SQLite (`PRAGMA application_id`, „ANC2“).
pub const APPLICATION_ID: i32 = 0x414E_4332;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("{}", sqlite_message(.0))]
    Sqlite(#[from] rusqlite::Error),
    #[error("{}", tr!("error.too_new", version = .0, supported = SCHEMA_VERSION))]
    TooNew(i64),
    #[error("{}", tr!("error.not_atavia"))]
    NotAtavia,
    /// Rodokmen je otevřený jen pro čtení.
    #[error("{}", tr!("error.read_only"))]
    ReadOnly,
    /// Rodokmen je zamčený proti změnám (viz `lock.rs`).
    #[error("{}", tr!("error.locked"))]
    Locked,
    /// Úprava, kterou nelze provést (text je určen uživateli).
    #[error("{0}")]
    Invalid(String),
    #[error("{}", tr!("error.file", detail = .0))]
    Io(#[from] std::io::Error),
    /// Soubor je poškozený (kontrola integrity selhala).
    #[error("{}", tr!("error.damaged", detail = .0))]
    Damaged(String),
    /// Rodokmen je chráněný heslem a heslo nebylo zadáno.
    #[error("{}", tr!("error.password_required"))]
    PasswordRequired,
    /// Zadané heslo k rodokmenu nesouhlasí.
    #[error("{}", tr!("error.wrong_password"))]
    WrongPassword,
}

/// Hláška k chybě SQLite: běžné příčiny (soubor jen pro čtení, plný disk, zamčený soubor)
/// srozumitelně a s radou, ostatní s technickým popisem.
fn sqlite_message(e: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode;
    match e.sqlite_error_code() {
        Some(ErrorCode::ReadOnly) => tr!("error.read_only"),
        Some(ErrorCode::DiskFull) => tr!("error.disk_full"),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => tr!("error.busy"),
        Some(ErrorCode::CannotOpen) => tr!("error.cannot_open"),
        _ => tr!("error.database", detail = e),
    }
}

impl StoreError {
    /// Soubor zrovna drží jiné spojení (záloha, jiný program), za chvíli to může jít.
    pub fn is_busy(&self) -> bool {
        use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
        matches!(self, Self::Sqlite(e) if matches!(e.sqlite_error_code(), Some(DatabaseBusy | DatabaseLocked)))
    }
}

pub struct Store {
    pub(crate) conn: Connection,
    /// Historie úprav pro Zpět a Znovu (sady změn SQLite session).
    pub(crate) history: crate::edit::History,
    /// Heslo, kterým je rodokmen zašifrovaný (SQLCipher); `None` = bez hesla.
    /// U neuloženého rodokmenu se použije až při uložení.
    pub(crate) password: Option<String>,
    /// Sledování změn pro okno (viz `changes.rs`).
    pub(crate) tracking: Option<crate::changes::Tracking>,
    /// Počet úprav od otevření (viz `change_count`).
    pub(crate) change_count: u64,
    /// Do souboru nejde zapisovat, rodokmen jde jen prohlížet (viz `is_read_only`).
    pub(crate) read_only: bool,
    /// Rodokmen je zamčený proti změnám a teď neodemčený (viz `lock.rs`).
    pub(crate) locked: bool,
    /// Zápisy jiných programů do otevřeného souboru (viz `outside.rs`).
    pub(crate) watch: crate::outside::Watch,
}

const SCHEMA: &str = r#"
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE person (
    id                INTEGER PRIMARY KEY,
    sex               TEXT NOT NULL DEFAULT 'U',
    living            INTEGER NOT NULL DEFAULT 1,
    locked            INTEGER NOT NULL DEFAULT 0,
    father_unknown    INTEGER NOT NULL DEFAULT 0,
    legacy_number     INTEGER,
    legacy_id         TEXT,
    portrait_media_id INTEGER REFERENCES media(id) ON DELETE SET NULL,
    created_at        TEXT,
    changed_at        TEXT
);

CREATE TABLE person_name (
    id           INTEGER PRIMARY KEY,
    person_id    INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
    position     INTEGER NOT NULL,
    kind         TEXT NOT NULL,
    given        TEXT NOT NULL DEFAULT '',
    surname      TEXT NOT NULL DEFAULT '',
    prefix_title TEXT NOT NULL DEFAULT '',
    suffix_title TEXT NOT NULL DEFAULT ''
);
CREATE INDEX person_name_person ON person_name(person_id);

-- Jednoduché údaje osoby: vyznání, národnost, kontakty, uživatelská pole (custom1–custom5) …
CREATE TABLE person_attribute (
    id        INTEGER PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL,
    position  INTEGER NOT NULL DEFAULT 0,
    value     TEXT NOT NULL
);
CREATE INDEX person_attribute_person ON person_attribute(person_id);

-- Poznámky: kind = 'note' (doplňující texty) nebo 'registry' (informace o matrikách).
CREATE TABLE note (
    id        INTEGER PRIMARY KEY,
    person_id INTEGER REFERENCES person(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL DEFAULT 'note',
    text      TEXT NOT NULL
);
CREATE INDEX note_person ON note(person_id);

CREATE TABLE place (
    id     INTEGER PRIMARY KEY,
    name   TEXT NOT NULL UNIQUE,
    parent INTEGER REFERENCES place(id)
);

CREATE TABLE family (
    id        INTEGER PRIMARY KEY,
    kind      TEXT NOT NULL DEFAULT 'partners',
    partner1  INTEGER REFERENCES person(id) ON DELETE SET NULL,
    partner2  INTEGER REFERENCES person(id) ON DELETE SET NULL,
    -- pořadí svazku u každého z partnerů
    position1 INTEGER NOT NULL DEFAULT 0,
    position2 INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX family_partner1 ON family(partner1);
CREATE INDEX family_partner2 ON family(partner2);

CREATE TABLE family_child (
    family_id INTEGER NOT NULL REFERENCES family(id) ON DELETE CASCADE,
    person_id INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
    relation  TEXT NOT NULL DEFAULT 'birth',
    position  INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (family_id, person_id)
);
CREATE INDEX family_child_person ON family_child(person_id);

-- Událost patří osobě (narození, povolání …) nebo rodině (sňatek, rozvod).
CREATE TABLE event (
    id          INTEGER PRIMARY KEY,
    kind        TEXT NOT NULL,
    person_id   INTEGER REFERENCES person(id) ON DELETE CASCADE,
    family_id   INTEGER REFERENCES family(id) ON DELETE CASCADE,
    date_text   TEXT NOT NULL DEFAULT '',
    date_json   TEXT,
    sort_key    INTEGER,
    place_id    INTEGER REFERENCES place(id),
    description TEXT NOT NULL DEFAULT '',
    is_primary  INTEGER NOT NULL DEFAULT 0,
    -- ruční pořadí v seznamu (bydliště, vzdělání …); NULL = podle data
    position    INTEGER
);
CREATE INDEX event_person ON event(person_id);
CREATE INDEX event_family ON event(family_id);

-- Doplňující údaje k události: cause, officiant, witness, godparent …
-- U osob v roli (kmotr, svědek …) je value jméno, jak je zapsané, a person_id
-- odkaz na osobu v rodokmenu, pokud ji uživatel propojil.
CREATE TABLE event_detail (
    id        INTEGER PRIMARY KEY,
    event_id  INTEGER NOT NULL REFERENCES event(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL,
    value     TEXT NOT NULL,
    person_id INTEGER REFERENCES person(id) ON DELETE SET NULL
);
CREATE INDEX event_detail_event ON event_detail(event_id);
CREATE INDEX event_detail_person ON event_detail(person_id);

-- Fotky, dokumenty, soubory a portréty. Obsah je buď přímo v souboru (data), nebo odkazem.
CREATE TABLE media (
    id          INTEGER PRIMARY KEY,
    kind        TEXT NOT NULL,
    title       TEXT NOT NULL DEFAULT '',
    year        TEXT NOT NULL DEFAULT '',
    comment     TEXT NOT NULL DEFAULT '',
    file_type   TEXT NOT NULL DEFAULT '',
    linked_path TEXT,
    data        BLOB
);

CREATE TABLE media_link (
    media_id  INTEGER NOT NULL REFERENCES media(id) ON DELETE CASCADE,
    person_id INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
    position  INTEGER NOT NULL DEFAULT 0,
    -- obličej osoby na fotce (zlomky šířky a výšky obrázku 0–1), NULL = neoznačený
    face_x    REAL,
    face_y    REAL,
    face_w    REAL,
    face_h    REAL,
    PRIMARY KEY (media_id, person_id)
);
CREATE INDEX media_link_person ON media_link(person_id);

CREATE TABLE person_group (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);

CREATE TABLE group_member (
    group_id  INTEGER NOT NULL REFERENCES person_group(id) ON DELETE CASCADE,
    person_id INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
    PRIMARY KEY (group_id, person_id)
);
"#;

pub(crate) fn name_kind_code(k: NameKind) -> &'static str {
    match k {
        NameKind::Primary => "primary",
        NameKind::Birth => "birth",
        NameKind::Married => "married",
        NameKind::Nickname => "nickname",
    }
}

pub(crate) fn name_kind_from(code: &str) -> NameKind {
    match code {
        "birth" => NameKind::Birth,
        "married" => NameKind::Married,
        "nickname" => NameKind::Nickname,
        _ => NameKind::Primary,
    }
}

/// Převede starší soubor Atavia 2 na aktuální schéma: postupně po verzích,
/// vše v jedné transakci (při chybě zůstane soubor beze změny).
fn migrate(conn: &Connection, from: i64) -> Result<(), StoreError> {
    conn.execute_batch("BEGIN")?;
    let result = (|| -> Result<(), StoreError> {
        if from < 2 {
            // verze 2: uložená zobrazení stromů
            conn.execute_batch(crate::views::VIEWS_SCHEMA)?;
        }
        if from < 3 && !has_column(conn, "event", "position")? {
            // verze 3: ruční pořadí událostí (bydliště, vzdělání, povolání)
            conn.execute_batch("ALTER TABLE event ADD COLUMN position INTEGER")?;
        }
        if from < 4 {
            // verze 4: prameny a citace, osoby v roli u události (kmotr, svědek …)
            if !has_column(conn, "event_detail", "person_id")? {
                conn.execute_batch(
                    "ALTER TABLE event_detail ADD COLUMN person_id INTEGER REFERENCES person(id) ON DELETE SET NULL;
                     CREATE INDEX IF NOT EXISTS event_detail_person ON event_detail(person_id);",
                )?;
            }
            conn.execute_batch(crate::sources::SOURCES_SCHEMA)?;
        }
        if from < 5 {
            // verze 5: místa s druhem, souřadnicemi a dalšími názvy
            crate::places::ensure_schema(conn)?;
        }
        if from < 6 && !has_column(conn, "person", "father_unknown")? {
            // verze 6: „otec neznámý“ jako v Ancestry 1
            conn.execute_batch(
                "ALTER TABLE person ADD COLUMN father_unknown INTEGER NOT NULL DEFAULT 0",
            )?;
        }
        if from < 7 && !has_column(conn, "media_link", "face_x")? {
            // verze 7: obličeje osob na fotkách
            conn.execute_batch(
                "ALTER TABLE media_link ADD COLUMN face_x REAL;
                 ALTER TABLE media_link ADD COLUMN face_y REAL;
                 ALTER TABLE media_link ADD COLUMN face_w REAL;
                 ALTER TABLE media_link ADD COLUMN face_h REAL;",
            )?;
        }
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            conn.execute_batch("COMMIT")?;
            Ok(())
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK").ok();
            Err(e)
        }
    }
}

/// Doplňky schématu, které starší verze programu přehlédne (viz `SCHEMA_VERSION`).
/// Spouští se při každém otevření; co už v souboru je, se znovu nezakládá.
fn ensure_additions(conn: &Connection) -> Result<(), StoreError> {
    // obrázek (výřez z matriky …) z fotek rodokmenu u citace pramene
    if !has_column(conn, "citation", "media_id")? {
        conn.execute_batch(
            "ALTER TABLE citation ADD COLUMN media_id INTEGER REFERENCES media(id) ON DELETE SET NULL",
        )?;
    }
    // Víc obrázků u citace (zápis přes dvě stránky); první je i v citation.media_id,
    // který čtou starší verze
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS citation_image (
             id          INTEGER PRIMARY KEY,
             citation_id INTEGER NOT NULL REFERENCES citation(id) ON DELETE CASCADE,
             media_id    INTEGER NOT NULL REFERENCES media(id) ON DELETE CASCADE,
             position    INTEGER NOT NULL DEFAULT 0
         );
         CREATE INDEX IF NOT EXISTS citation_image_citation ON citation_image(citation_id);
         CREATE INDEX IF NOT EXISTS citation_image_media ON citation_image(media_id);",
    )?;
    // Co pramen zaznamenává (druhy zápisů, období, obce); starší verze sloupce nečtou
    // a při zápisu nechají výchozí hodnoty
    if !has_column(conn, "source", "scope_kinds")? {
        conn.execute_batch(
            "ALTER TABLE source ADD COLUMN scope_kinds TEXT NOT NULL DEFAULT '';
             ALTER TABLE source ADD COLUMN scope_from INTEGER;
             ALTER TABLE source ADD COLUMN scope_to INTEGER;
             ALTER TABLE source ADD COLUMN scope_places TEXT NOT NULL DEFAULT '';",
        )?;
    }
    // Sdílený zápis: citace se stejným share_id jsou tentýž zápis z matriky u víc údajů
    // (oprava se přenese do všech). Starší verze sloupec nečtou a při přepsání citace
    // ho nechají prázdný, takže se zápis jen přestane sdílet.
    if !has_column(conn, "citation", "share_id")? {
        conn.execute_batch(
            "ALTER TABLE citation ADD COLUMN share_id INTEGER;
             CREATE INDEX IF NOT EXISTS citation_share ON citation(share_id);",
        )?;
    }
    // Indexy pro hledání podle osoby nebo fotky (skupiny osoby na kartě; smazání fotky
    // nastavuje odkazy na NULL). Starší verze programu je nepotřebují, ale nevadí jim.
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS group_member_person ON group_member(person_id);
         CREATE INDEX IF NOT EXISTS person_portrait_media ON person(portrait_media_id);
         CREATE INDEX IF NOT EXISTS citation_media ON citation(media_id);",
    )?;
    // Vztah k jednomu z rodičů, je-li jiný než k druhému (viz relation.rs). Starší verze
    // sloupce nečtou a berou vztah podle `relation` pro oba rodiče.
    if !has_column(conn, "family_child", "other_parent")? {
        conn.execute_batch(
            "ALTER TABLE family_child ADD COLUMN other_parent INTEGER REFERENCES person(id) ON DELETE SET NULL;
             ALTER TABLE family_child ADD COLUMN other_relation TEXT;",
        )?;
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS family_child_other_parent ON family_child(other_parent)",
    )?;
    // Údaj k ověření (třeba datum z přípisu v cizím zápisu, které ještě není potvrzené
    // v matrice). Starší verze sloupec nečtou a při úpravě události ho nechají být.
    if !has_column(conn, "event", "unverified")? {
        conn.execute_batch("ALTER TABLE event ADD COLUMN unverified INTEGER NOT NULL DEFAULT 0")?;
    }
    // Co a proč u takové události ověřit.
    if !has_column(conn, "event", "verify_note")? {
        conn.execute_batch("ALTER TABLE event ADD COLUMN verify_note TEXT NOT NULL DEFAULT ''")?;
    }
    // Kam v portrétu míří výřez (viz media/focus.rs). Odvozený údaj bez cizího klíče:
    // platnost hlídá otisk obsahu, starší verze tabulku nečtou ani nemění.
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS media_focus (
             media_id INTEGER PRIMARY KEY,
             stamp    TEXT NOT NULL,
             ratio    REAL NOT NULL,
             x        REAL,
             y        REAL
         )",
    )?;
    // Snímky vložené přímo u pramene: když je přestane používat poslední zápis, smažou se
    // (viz sources/uploads.rs). Starší verze tabulku nečtou, jen po nich snímek zůstane.
    crate::sources::uploads::ensure_schema(conn)?;
    // Z jakého souboru vznikl zmenšený obrázek (viz media/shrink.rs), aby se poznal znovu
    // vložený. Starší verze tabulku nečtou.
    crate::media::shrink::ensure_schema(conn)?;
    // Rámeček kolem zápisu na snímku celé stránky (viz sources/frame.rs). Starší verze
    // sloupec nečtou; po úpravě zápisu v nich rámeček zmizí.
    if !has_column(conn, "citation_image", "frame")? {
        conn.execute_batch("ALTER TABLE citation_image ADD COLUMN frame TEXT NOT NULL DEFAULT ''")?;
    }
    // Neověřený otec nebo matka (viz relation/unverified.rs); starší verze tabulku nečtou.
    crate::relation::unverified::ensure_schema(conn)?;
    // Hlavní událost sdíleného zápisu (viz sources/main_event.rs); starší verze ji nečtou.
    crate::sources::main_event::ensure_schema(conn)?;
    // Místo pro zápisy zatím bez knihy; starší verze ho ukážou jako běžný pramen.
    if !has_column(conn, "source", "unsorted")? {
        conn.execute_batch("ALTER TABLE source ADD COLUMN unsorted INTEGER NOT NULL DEFAULT 0")?;
    }
    // Druh samostatného dokumentu (rodný list, parte …); u knih prázdný.
    if !has_column(conn, "source", "document")? {
        conn.execute_batch("ALTER TABLE source ADD COLUMN document TEXT NOT NULL DEFAULT ''")?;
    }
    // Svazek knihy („XIX“), pokud ho archiv čísluje; je i v složeném názvu.
    if !has_column(conn, "source", "volume")? {
        conn.execute_batch("ALTER TABLE source ADD COLUMN volume TEXT NOT NULL DEFAULT ''")?;
    }
    // „Kde už jsem hledal“ u osoby; starší verze tabulku nečtou ani nemění.
    conn.execute_batch(crate::sources::searches::SEARCHES_SCHEMA)?;
    // Deník změn: krátký záznam o každé úpravě, který zůstane i po zavření rodokmenu
    // (Historie změn ukáže dřívější změny). Starší verze tabulku nečtou ani nemění.
    crate::changelog::ensure_schema(conn)?;
    // Číslo rodokmenu pro stálá čísla událostí a knih v GEDCOM; starší verze ho nečtou.
    crate::gedcom::uid::ensure(conn)?;
    // Vlastní stálé číslo snímku načteného z GEDCOM; starší verze tabulku nečtou.
    crate::gedcom::uid::ensure_schema(conn)?;
    // Nejvyšší použité číslo osoby, události, knihy a snímku, aby ho po smazání nedostal jiný záznam.
    crate::numbers::ensure_schema(conn)?;
    Ok(())
}

pub(crate) fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, StoreError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(names.iter().any(|n| n == column))
}

impl Store {
    /// Nový prázdný rodokmen v paměti (pro testy a neuložený rodokmen).
    pub fn in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    /// Otevře existující soubor, nebo založí nový.
    ///
    /// Zápis je co nejbezpečnější: klasický žurnál (spolehlivý i v synchronizovaných
    /// složkách jako iCloud Drive) a plná synchronizace s diskem po každé úpravě.
    /// Nedokončená úprava po pádu se při dalším otevření sama vrátí.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_with_password(path, None)
    }

    /// Otevře rodokmen, případně chráněný heslem. U souboru bez hesla se heslo nepoužije.
    pub fn open_with_password(
        path: impl AsRef<Path>,
        password: Option<&str>,
    ) -> Result<Self, StoreError> {
        let path = path.as_ref();
        let encrypted = crate::safety::is_encrypted(path);
        let damaged = |e: rusqlite::Error| match e.sqlite_error_code() {
            // u šifrovaného souboru se špatné heslo projeví jako „není databáze“
            Some(rusqlite::ErrorCode::NotADatabase) if encrypted => StoreError::WrongPassword,
            Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase) => {
                StoreError::Damaged(e.to_string())
            }
            _ => StoreError::Sqlite(e),
        };
        // Soubor, do kterého nejde zapisovat (jen pro čtení, složka bez práva zápisu), se
        // otevře jen ke čtení: SQLite pak nic nezkouší zapsat ani vedle souboru zakládat.
        if path.exists() && !crate::safety::is_writable(path) {
            return Self::open_read_only(path, password.filter(|_| encrypted), encrypted, &damaged);
        }
        let (conn, password) = if encrypted {
            let password = password.ok_or(StoreError::PasswordRequired)?;
            let (conn, key) = crate::safety::unlock(&|| Connection::open(path), password)?;
            (conn, Some(key))
        } else {
            (Connection::open(path)?, None)
        };
        // dřív, než se do souboru cokoli zapíše (i změna žurnálu přepíše hlavičku)
        let outside = crate::outside::detect(&conn);
        conn.pragma_update(None, "journal_mode", "DELETE")
            .map_err(damaged)?;
        conn.pragma_update(None, "synchronous", "FULL")
            .map_err(damaged)?;
        let existing: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))
            .map_err(damaged)?;
        if existing > 0 {
            crate::safety::check_integrity(&conn)?;
        }
        let mut store = Self::init(conn)?;
        if encrypted {
            store.password = password;
        }
        // Složka s fotkami přesunutá spolu s rodokmenem; ani když se nové cesty nezapíšou, nevadí to.
        crate::media::place::follow_tree(&store.conn, path, outside.is_none()).ok();
        store.apply_lock()?;
        // Vzkaz pro AI do staršího souboru. Zamčený ani zaheslovaný rodokmen se kvůli němu
        // nemění (a do souboru jen pro čtení se sem nedojde); když se nezapíše, nevadí to.
        if !encrypted && !store.locked {
            crate::notice::ensure(&store.conn).ok();
        }
        if store.locked {
            store.watch.pending = outside;
        } else {
            crate::outside::settle(&store.conn, outside.as_ref()).ok();
        }
        store.watch = crate::outside::Watch::new(&store.conn, store.watch.pending.take());
        Ok(store)
    }

    /// Otevře rodokmen jen k prohlížení, soubor ani jeho složka se nezmění.
    fn open_read_only(
        path: &Path,
        password: Option<&str>,
        encrypted: bool,
        damaged: &dyn Fn(rusqlite::Error) -> StoreError,
    ) -> Result<Self, StoreError> {
        let open = || {
            Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
        };
        // heslo v té podobě, která soubor otevřela
        let (conn, key) = if encrypted {
            let (conn, key) =
                crate::safety::unlock(&open, password.ok_or(StoreError::PasswordRequired)?)?;
            (conn, Some(key))
        } else {
            (open()?, None)
        };
        let password = key.as_deref();
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        })
        .map_err(damaged)?;
        crate::safety::check_integrity(&conn)?;
        let outside = crate::outside::detect(&conn);
        let in_memory = || -> Result<Self, StoreError> {
            let source = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            if let Some(password) = password {
                crate::safety::apply_key(&source, password)?;
            }
            Self::init(crate::safety::copy_to_memory(&source, password)?)
        };
        let mut store = match Self::init(conn) {
            // Rodokmen ze starší verze programu potřebuje doplnit tabulky a do souboru to
            // nejde: doplní se v kopii v paměti a prohlíží se ta.
            Err(StoreError::Sqlite(e))
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ReadOnly) =>
            {
                in_memory()?
            }
            other => other?,
        };
        // nové cesty k přesunutým fotkám také jen v paměti
        if crate::media::place::moved_with_tree(&store.conn, path).is_ok_and(|m| !m.is_empty()) {
            if store.conn.path().is_some_and(|p| !p.is_empty()) {
                store = in_memory()?;
            }
            crate::media::place::follow_tree(&store.conn, path, false).ok();
        }
        // ani do kopie v paměti se nezapisuje, úpravy by se zavřením ztratily
        store.conn.pragma_update(None, "query_only", true)?;
        store.read_only = true;
        store.watch.pending = outside;
        store.password = password.map(str::to_string);
        Ok(store)
    }

    /// Otevře zálohu jen ke čtení, soubor se nezmění. Na rozdíl od `open` se nehledají
    /// přesunuté fotky ani cizí úpravy: záloha slouží jen k porovnání údajů.
    pub(crate) fn open_snapshot(path: &Path, password: Option<&str>) -> Result<Self, StoreError> {
        let open = || Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY);
        let (conn, key) = if crate::safety::is_encrypted(path) {
            let (conn, key) =
                crate::safety::unlock(&open, password.ok_or(StoreError::PasswordRequired)?)?;
            (conn, Some(key))
        } else {
            (open()?, None)
        };
        let mut store = match Self::init(conn) {
            // zálohu ze starší verze programu je potřeba doplnit: v kopii v paměti
            Err(StoreError::Sqlite(e))
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ReadOnly) =>
            {
                let source = open()?;
                if let Some(key) = &key {
                    crate::safety::apply_key(&source, key)?;
                }
                Self::init(crate::safety::copy_to_memory(&source, key.as_deref())?)?
            }
            other => other?,
        };
        store.conn.pragma_update(None, "query_only", true)?;
        store.read_only = true;
        Ok(store)
    }

    /// Je rodokmen otevřený jen k prohlížení (do souboru nešlo při otevření zapisovat, nebo
    /// je zamčený, viz `lock.rs`)? Úpravy pak končí chybou `ReadOnly` nebo `Locked`; uložit
    /// ho jinam (`save_as`) jde.
    pub fn is_read_only(&self) -> bool {
        self.read_only || self.locked
    }

    /// Je rodokmen chráněný heslem (u neuloženého: bude po uložení)?
    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }

    /// Heslo rodokmenu (pro znovuotevření po „Uložit jako“).
    pub fn password(&self) -> Option<&str> {
        self.password.as_deref()
    }

    /// Souhlasí heslo s heslem rodokmenu? Bez hesla souhlasí jen žádné.
    pub fn password_matches(&self, password: Option<&str>) -> bool {
        // stejné heslo může přijít v jiné podobě znaků (viz `normalized_password`)
        let normalized = |p: Option<&str>| p.map(crate::safety::normalized_password);
        normalized(self.password.as_deref()) == normalized(password.filter(|p| !p.is_empty()))
    }

    fn init(conn: Connection) -> Result<Self, StoreError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        // Plán dotazu nezávisí na hodnotách parametrů. Jinak by SQLite připravené dotazy
        // (`prepare_cached`) po každé změně parametru překládala znovu, což trvá déle
        // než dotaz sám.
        conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let app_id: i32 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(StoreError::TooNew(version));
        }
        if version == 0 {
            let tables: i64 =
                conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
            if tables > 0 {
                return Err(StoreError::NotAtavia);
            }
            // vzkaz pro AI jako první tabulka v souboru
            crate::notice::ensure(&conn)?;
            conn.execute_batch(SCHEMA)?;
            conn.execute_batch(crate::views::VIEWS_SCHEMA)?;
            conn.execute_batch(crate::sources::SOURCES_SCHEMA)?;
            crate::places::ensure_schema(&conn)?;
            conn.pragma_update(None, "application_id", APPLICATION_ID)?;
            conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        } else if app_id != APPLICATION_ID {
            return Err(StoreError::NotAtavia);
        } else if version < SCHEMA_VERSION {
            migrate(&conn, version)?;
        }
        ensure_additions(&conn)?;
        Ok(Self {
            conn,
            history: Default::default(),
            password: None,
            tracking: None,
            change_count: 0,
            read_only: false,
            locked: false,
            watch: Default::default(),
        })
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.write_aside(|conn| {
            conn.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [key, value],
            )?;
            Ok(())
        })
    }

    /// Jak dlouho zápis čeká na soubor, který zrovna drží záloha nebo jiný program.
    pub fn set_write_wait(&self, wait: std::time::Duration) -> Result<(), StoreError> {
        Ok(self.conn.busy_timeout(wait)?)
    }

    /// Zapíše naposledy zobrazenou osobu, aby se na ní rodokmen příště otevřel. Na zamčený
    /// soubor (zrovna běží záloha) nečeká a vrátí `false`; je-li osoba už zapsaná, soubor nemění.
    pub fn remember_last_person(&self, id: PersonId) -> Result<bool, StoreError> {
        let value = id.to_string();
        if self.is_read_only() || self.meta("active_person")?.as_deref() == Some(value.as_str()) {
            return Ok(true);
        }
        let wait: i64 = self
            .conn
            .pragma_query_value(None, "busy_timeout", |r| r.get(0))?;
        self.conn.busy_timeout(std::time::Duration::ZERO)?;
        let result = self.set_meta("active_person", &value);
        self.conn
            .busy_timeout(std::time::Duration::from_millis(wait.max(0) as u64))?;
        match result {
            Err(e) if e.is_busy() => Ok(false),
            other => other.map(|()| true),
        }
    }

    pub fn add_person(
        &mut self,
        sex: Sex,
        names: &[Name],
        living: bool,
    ) -> Result<PersonId, StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            &format!("INSERT INTO person (id, sex, living) VALUES ({NEW_PERSON}, ?1, ?2)"),
            params![sex.code(), living],
        )?;
        let id = tx.last_insert_rowid();
        insert_names(&tx, id, names)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn person(&self, id: PersonId) -> Result<Option<Person>, StoreError> {
        let row = self
            .conn
            .query_row("SELECT sex, living FROM person WHERE id = ?1", [id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))
            })
            .optional()?;
        let Some((sex, living)) = row else {
            return Ok(None);
        };
        let mut stmt = self.conn.prepare(
            "SELECT kind, given, surname, prefix_title, suffix_title
             FROM person_name WHERE person_id = ?1 ORDER BY position",
        )?;
        let names = stmt
            .query_map([id], |r| {
                Ok(Name {
                    kind: name_kind_from(&r.get::<_, String>(0)?),
                    given: r.get(1)?,
                    surname: r.get(2)?,
                    prefix_title: r.get(3)?,
                    suffix_title: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let note: String = self
            .conn
            .query_row(
                "SELECT coalesce(group_concat(text, char(10)), '') FROM note WHERE person_id = ?1 AND kind = 'note'",
                [id],
                |r| r.get(0),
            )?;
        Ok(Some(Person {
            id,
            sex: Sex::from_code(&sex),
            names,
            living,
            note,
        }))
    }

    pub fn person_ids(&self) -> Result<Vec<PersonId>, StoreError> {
        let mut stmt = self.conn.prepare("SELECT id FROM person ORDER BY id")?;
        let ids = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    /// Seznam všech osob seřazený podle příjmení a jména.
    pub fn person_summaries(&self) -> Result<Vec<PersonSummary>, StoreError> {
        self.summaries_filtered(None)
    }

    /// Řádky seznamu osob jen pro vybrané osoby (po úpravě, viz `changes.rs`).
    pub(crate) fn person_summaries_where(
        &self,
        ids: &std::collections::BTreeSet<PersonId>,
    ) -> Result<Vec<PersonSummary>, StoreError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let list = serde_json::to_string(ids).map_err(|e| StoreError::Damaged(e.to_string()))?;
        self.summaries_filtered(Some(&list))
    }

    /// `only` = seznam id jako JSON pole; `None` = všechny osoby.
    fn summaries_filtered(&self, only: Option<&str>) -> Result<Vec<PersonSummary>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "WITH ids AS (SELECT value AS id FROM json_each(coalesce(?1, '[]'))),
             birth AS (
                 SELECT person_id, date_text, date_json, sort_key, place_id,
                        row_number() OVER (PARTITION BY person_id ORDER BY is_primary DESC, id) AS rn
                 FROM event WHERE kind = 'birth' AND person_id IS NOT NULL
                   AND (?1 IS NULL OR person_id IN (SELECT id FROM ids))
             ), parents AS (
                 SELECT fc.person_id, count(f.partner1) + count(f.partner2) AS n
                 FROM family_child fc JOIN family f ON f.id = fc.family_id
                 WHERE ?1 IS NULL OR fc.person_id IN (SELECT id FROM ids)
                 GROUP BY fc.person_id
             )
             SELECT p.id, p.sex, p.living,
                    coalesce(n.given, ''), coalesce(n.surname, ''), coalesce(b.surname, ''),
                    bi.date_text,
                    (SELECT date_text FROM event WHERE person_id = p.id AND kind = 'death' ORDER BY is_primary DESC, id LIMIT 1),
                    bi.sort_key, bi.date_json, bi.place_id IS NOT NULL,
                    coalesce(pa.n, 0),
                    EXISTS (SELECT 1 FROM event WHERE person_id = p.id AND kind = 'residence'),
                    EXISTS (SELECT 1 FROM event WHERE person_id = p.id AND kind = 'education'),
                    EXISTS (SELECT 1 FROM event WHERE person_id = p.id AND kind = 'occupation'),
                    coalesce(nullif(trim(p.legacy_id), ''), CAST(p.id AS TEXT))
             FROM person p
             LEFT JOIN person_name n ON n.person_id = p.id AND n.kind = 'primary'
             LEFT JOIN person_name b ON b.person_id = p.id AND b.kind = 'birth'
             LEFT JOIN birth bi ON bi.person_id = p.id AND bi.rn = 1
             LEFT JOIN parents pa ON pa.person_id = p.id
             WHERE ?1 IS NULL OR p.id IN (SELECT id FROM ids)
             GROUP BY p.id",
        )?;
        let rows = stmt
            .query_map([only], |r| {
                let given: String = r.get(3)?;
                let surname: String = r.get(4)?;
                let birth_surname: String = r.get(5)?;
                let birth: Option<String> = r.get(6)?;
                let death: Option<String> = r.get(7)?;
                let date: Option<GenDate> = r
                    .get::<_, Option<String>>(9)?
                    .and_then(|j| serde_json::from_str(&j).ok());
                let parents: i64 = r.get(11)?;
                // Stejná pravidla jako v Ancestry 1: 11 důležitých údajů.
                let (day, month, year) = match date {
                    Some(GenDate::Single {
                        date,
                        qualifier: DateQualifier::Exact,
                    }) => (date.day.is_some(), date.month.is_some(), true),
                    _ => (false, false, false),
                };
                let flags = [
                    !given.is_empty(),
                    !surname.is_empty() || !birth_surname.is_empty(),
                    day,
                    month,
                    year,
                    r.get(10)?,
                    parents >= 1,
                    parents >= 2,
                    r.get(12)?,
                    r.get(13)?,
                    r.get(14)?,
                ];
                let filled = flags.iter().filter(|&&f| f).count() * 100 / flags.len();
                Ok(PersonSummary {
                    id: r.get(0)?,
                    sex: Sex::from_code(&r.get::<_, String>(1)?),
                    living: r.get(2)?,
                    given,
                    surname,
                    birth_surname,
                    birth: birth.filter(|s| !s.is_empty()),
                    death: death.filter(|s| !s.is_empty()),
                    ident: r.get(15)?,
                    birth_sort: r.get(8)?,
                    filled: filled as u8,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        // Podle české abecedy (č za c, ch za h …), což SQLite samo neumí.
        let mut rows = rows;
        rows.sort_by(|a, b| {
            let surname = crate::web::data::surname_of;
            cmp_cs(surname(a), surname(b))
                .then_with(|| cmp_cs(&a.given, &b.given))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(rows)
    }

    /// Počet osob v rodokmenu.
    pub fn person_count(&self) -> Result<i64, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM person", [], |r| r.get(0))?)
    }

    pub fn stats(&self) -> Result<TreeStats, StoreError> {
        let count = |table: &str| -> Result<i64, StoreError> {
            Ok(self
                .conn
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?)
        };
        Ok(TreeStats {
            people: count("person")?,
            families: count("family")?,
            events: count("event")?,
            media: count("media")?,
            groups: count("person_group")?,
        })
    }
}

pub(crate) fn insert_names(
    conn: &Connection,
    person: PersonId,
    names: &[Name],
) -> Result<(), StoreError> {
    for (pos, n) in names.iter().enumerate() {
        conn.execute(
            "INSERT INTO person_name (person_id, position, kind, given, surname, prefix_title, suffix_title)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![person, pos as i64, name_kind_code(n.kind), n.given, n.surname, n.prefix_title, n.suffix_title],
        )?;
    }
    Ok(())
}
