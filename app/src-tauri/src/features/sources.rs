//! Prameny a citace: správa pramenů rodokmenu.

use atavia_core::media::same::SameMedia;
use atavia_core::sources::{
    ArchiveRecord, Citation, CitationEntry, EventQuery, ImageName, RecordGroup, RegistryGroup,
    SearchUse, SourceData, SourceId, SourceInfo, SourceScope, SourceUse, Suggestions,
};
use tauri::State;
use tauri::ipc::{InvokeBody, Request};

use crate::{AppState, Edited, UiError, mutate, read_tree, ui_error};

/// Všechny prameny rodokmenu.
#[tauri::command]
pub(crate) fn sources_list(state: State<AppState>) -> Result<Vec<SourceInfo>, UiError> {
    read_tree(&state, |s| s.sources())
}

/// Nový pramen; vrátí jeho číslo.
#[tauri::command]
pub(crate) fn source_create(
    data: SourceData,
    state: State<AppState>,
) -> Result<Edited<SourceId>, UiError> {
    mutate(&state, |s| s.create_source(&data))
}

#[tauri::command]
pub(crate) fn source_update(
    id: SourceId,
    data: SourceData,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.update_source(id, &data))
}

#[tauri::command]
pub(crate) fn source_delete(id: SourceId, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.delete_source(id))
}

/// Přejmenuje archiv u všech pramenů, které ho mají.
#[tauri::command]
pub(crate) fn source_rename_repository(
    from: String,
    to: String,
    state: State<AppState>,
) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.rename_repository(&from, &to))
}

/// Sloučí pramen `other` do pramene `into`.
#[tauri::command]
pub(crate) fn source_merge(
    into: SourceId,
    other: SourceId,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.merge_sources(into, other))
}

/// Kde je pramen citovaný.
#[tauri::command]
pub(crate) fn source_uses(id: SourceId, state: State<AppState>) -> Result<Vec<SourceUse>, UiError> {
    read_tree(&state, |s| s.source_uses(id))
}

/// U koho se v knize hledalo a u koho ji zbývá projít.
#[tauri::command]
pub(crate) fn source_searches(
    id: SourceId,
    state: State<AppState>,
) -> Result<Vec<SearchUse>, UiError> {
    read_tree(&state, |s| s.source_searches(id))
}

/// Kolik osob má poznámku Matriky z Ancestry 1 (nabídka převodu na prameny).
#[tauri::command]
pub(crate) fn registry_note_count(state: State<AppState>) -> Result<usize, UiError> {
    read_tree(&state, |s| s.registry_note_count())
}

/// Návrh převodu poznámek Matriky na prameny.
#[tauri::command]
pub(crate) fn registry_plan(state: State<AppState>) -> Result<Vec<RegistryGroup>, UiError> {
    read_tree(&state, |s| s.registry_plan())
}

/// Převede poznámky Matriky podle upraveného náhledu.
#[tauri::command]
pub(crate) fn registry_apply(
    groups: Vec<RegistryGroup>,
    remove: bool,
    state: State<AppState>,
) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.apply_registry(&groups, remove))
}

/// Co všechno může zápis z pramene dokládat (okno „Zápis z pramene“): údaje osob nebo
/// partnerů svazku, jejich rodičů a osob, u kterých už zápis je.
#[tauri::command]
pub(crate) fn record_targets(
    people: Vec<i64>,
    family: Option<i64>,
    others: Vec<i64>,
    citation: Option<i64>,
    share: Option<i64>,
    state: State<AppState>,
) -> Result<Vec<RecordGroup>, UiError> {
    read_tree(&state, |s| {
        s.record_targets(&people, family, &others, citation, share)
    })
}

/// Uloží zápis zadaný mimo úpravy osoby (Prameny, Fotky a soubory, čtecí karta).
#[tauri::command]
pub(crate) fn record_save(record: Citation, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.save_record(&record))
}

/// Prameny k událostem: které sedí (druh, rok, obec) a které byly naposledy použité.
#[tauri::command]
pub(crate) fn sources_suggest(
    events: Vec<EventQuery>,
    state: State<AppState>,
) -> Result<Vec<Suggestions>, UiError> {
    read_tree(&state, |s| s.suggest_sources(&events))
}

/// Předvyplnění nové knihy: obec z místa události a archiv naposledy použité knihy.
#[tauri::command]
pub(crate) fn source_defaults(
    place: String,
    state: State<AppState>,
) -> Result<atavia_core::sources::SourceDefaults, UiError> {
    read_tree(&state, |s| s.source_defaults(&place))
}

/// Zápisy, které už v rodokmenu jsou (pro „Použít zápis, který už máte“): nejdřív
/// u příbuzných osoby, pak naposledy použité.
#[tauri::command]
pub(crate) fn citation_entries(
    person: Option<i64>,
    state: State<AppState>,
) -> Result<Vec<CitationEntry>, UiError> {
    read_tree(&state, |s| s.citation_entries(person))
}

/// Osoby zápisu (u svazku partneři), jejich příbuzní a fotky přiřazené lidem, pro seřazení
/// výběru z rodokmenu po lidech.
#[tauri::command]
pub(crate) fn pick_context(
    people: Vec<i64>,
    family: Option<i64>,
    state: State<AppState>,
) -> Result<atavia_core::sources::PickContext, UiError> {
    read_tree(&state, |s| s.pick_context(&people, family))
}

/// Které z fotek jsou jen výřez zápisu. Čte obsah fotek, proto mimo hlavní vlákno.
#[tauri::command(async)]
pub(crate) fn clipping_images(
    media: Vec<i64>,
    state: State<AppState>,
) -> Result<Vec<i64>, UiError> {
    read_tree(&state, |s| s.clipping_images(&media))
}

/// Odhad rozsahu pramene z názvu („Matrika N 1784–1830, Mirotice“).
#[tauri::command]
pub(crate) fn source_guess_scope(title: String) -> SourceScope {
    atavia_core::sources::guess_scope(&title)
}

/// Rozbor řádku s popisem zápisu a kniha, která mu odpovídá („Matrika N Zhoř 1843–1890, sign. 3095, pag. 75“).
#[tauri::command]
pub(crate) fn citation_header(
    text: String,
    state: State<AppState>,
) -> Result<Option<atavia_core::sources::CitationHeader>, UiError> {
    read_tree(&state, |s| s.source_from_line(&text))
}

/// Kniha z rodokmenu, která odpovídá rozepsané nové.
#[tauri::command]
pub(crate) fn source_known(
    data: SourceData,
    state: State<AppState>,
) -> Result<Option<atavia_core::sources::KnownBook>, UiError> {
    read_tree(&state, |s| s.known_book(&data))
}

/// Prameny, které jsou nejspíš tatáž kniha (nabídka při sloučení).
#[tauri::command]
pub(crate) fn source_twins(id: SourceId, state: State<AppState>) -> Result<Vec<SourceId>, UiError> {
    read_tree(&state, |s| s.source_twins(id))
}

/// Obrázek vložený u pramene.
#[derive(serde::Serialize)]
pub(crate) struct AddedImage {
    id: i64,
    /// Stejný obrázek už v rodokmenu byl, použil se ten.
    same: Option<SameMedia>,
}

/// Odkud obrázek je a jestli se má uložit úsporněji jako JPG.
enum ImageFrom {
    Clipboard,
    File { shrink: bool },
}

fn add_image(
    state: &State<AppState>,
    title: &str,
    file_type: &str,
    data: &[u8],
    from: ImageFrom,
) -> Result<Edited<AddedImage>, UiError> {
    mutate(state, |s| {
        let same = s.check_citation_image(data)?;
        let id = match from {
            ImageFrom::Clipboard => s.add_pasted_image(title, file_type, data),
            ImageFrom::File { shrink: true } => s.add_shrunk_image(title, file_type, data),
            ImageFrom::File { shrink: false } => s.add_citation_image(title, file_type, data),
        }?;
        Ok(AddedImage { id, same })
    })
}

/// Vloží obrázek ze schránky (výřez z matriky) jako dokument rodokmenu. Tělo požadavku jsou bajty obrázku, hlavičky `file-type` a `title`
/// (název zakódovaný jako v adrese). Vrátí číslo obrázku.
#[tauri::command]
pub(crate) fn source_add_image(
    request: Request<'_>,
    state: State<AppState>,
) -> Result<Edited<AddedImage>, UiError> {
    let header = |name: &str| -> String {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(percent_decode)
            .unwrap_or_default()
    };
    let (file_type, title) = (header("file-type"), header("title"));
    let data = match request.body() {
        InvokeBody::Raw(data) => data,
        InvokeBody::Json(_) => return Err(ui_error(atavia_core::tr!("sources.no_media"))),
    };
    add_image(&state, &title, &file_type, data, ImageFrom::Clipboard)
}

/// Text zakódovaný `encodeURIComponent` (hlavička smí mít jen ASCII).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Some(Ok(b)) = s.get(i + 1..i + 3).map(|h| u8::from_str_radix(h, 16))
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Vloží obrázek ze souboru (přetažený nebo vybraný) jako výřez k citaci.
#[tauri::command]
pub(crate) fn source_add_image_file(
    path: String,
    title: String,
    shrink: bool,
    state: State<AppState>,
) -> Result<Edited<AddedImage>, UiError> {
    let ext = atavia_core::media::extension(&path);
    if !atavia_core::media::is_image(&ext) {
        return Err(ui_error(atavia_core::tr!(
            "app.not_image",
            name = atavia_core::media::paths::file_name(&path)
        )));
    }
    let data = std::fs::read(&path)
        .map_err(|e| ui_error(atavia_core::tr!("app.file_read_failed", detail = e)))?;
    add_image(&state, &title, &ext, &data, ImageFrom::File { shrink })
}

/// Přidá k události pramen („Hledej v…“ na kartě osoby).
#[tauri::command]
pub(crate) fn source_cite_event(
    event: i64,
    source: SourceId,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.cite_event(event, source))
}

/// Rozbor textu zkopírovaného na webu archivu (průvodce „Vyplnit z webu archivu“).
#[tauri::command]
pub(crate) fn source_from_archive(
    text: String,
    state: State<AppState>,
) -> Result<Option<ArchiveRecord>, UiError> {
    read_tree(&state, |s| s.archive_record(&text))
}

/// Pramen a snímek z názvu souboru staženého z webu archivu nebo z adresy snímku; `None` = název nic neříká.
#[tauri::command]
pub(crate) fn source_from_image_name(
    path: String,
    state: State<AppState>,
) -> Result<Option<ImageName>, UiError> {
    let name = atavia_core::media::paths::file_name(&path);
    read_tree(&state, |s| s.source_from_image_name(name))
}
