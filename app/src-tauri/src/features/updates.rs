//! Kontrola nové verze: po spuštění a pak jednou za půl hodiny během práce.
//!
//! Program se ptá vždy na dvě místa: nejdřív GitHub (počet stažení jeho `latest.json` slouží
//! ve statistikách jako počet spuštění; půlhodinová kontrola se ptá na stejný obsah pod jiným
//! jménem `latest-half-hourly.json`, aby spuštění nezkreslovala, a jen když se v uplynulé půlhodině
//! v programu pracovalo, viz `endpoints`), potom kopii na vlastní doméně
//! (`DOMAIN_…`, zapisuje ji job finish v `nightly.yml`). Plugin updater by při více
//! adresách přešel na další jen při chybě spojení nebo stavu HTTP, ne když první adresa
//! vrátí nesmysl, prázdnou odpověď nebo starou verzi. Proto se ptá na každou zvlášť a
//! rozhraní dostane všechny nalezené nabídky od nejnovější: když se jedna nestáhne nebo
//! neprojde kontrolou podpisu, zkusí se další (`update-check/offers.ts`).
//! Výsledek má stejný tvar jako `check()` pluginu updater.
//!
//! Plugin hledá v `latest.json` nejdřív soubor pro způsob instalace (`linux-x86_64-deb`) a bez
//! něj vezme obecný (`linux-x86_64`, tedy AppImage). Ten by po stažení instalaci z .deb nebo
//! .rpm nenahradil (chyba „invalid updater binary format“), proto se taková nabídka nepoužije
//! a uživatel dostane radu stáhnout novou verzi z webu (`package_mismatch`).

use serde::Serialize;
use tauri::{Manager, Runtime, Url, Webview};
use tauri_plugin_updater::UpdaterExt;

/// `latest.json` na GitHubu (stejná adresa je první v `tauri.conf.json`).
pub const GITHUB_ENDPOINT: &str =
    "https://github.com/nethar/atavia/releases/download/nightly/latest.json";
/// Totéž pro půlhodinovou kontrolu (sestavuje `.github/scripts/latest-json.mjs`).
pub const HALF_HOURLY_ENDPOINT: &str =
    "https://github.com/nethar/atavia/releases/download/nightly/latest-half-hourly.json";
/// Kopie `latest.json` na vlastní doméně. Stejný obsah má pod třemi názvy: první dva se počítají
/// stejně jako na GitHubu, `latest.json` ne (nečinný program a starší verze).
pub const DOMAIN_START_ENDPOINT: &str = "https://atavia.cz/update/latest-start.json";
pub const DOMAIN_HALF_HOURLY_ENDPOINT: &str = "https://atavia.cz/update/latest-half-hourly.json";
pub const DOMAIN_ENDPOINT: &str = "https://atavia.cz/update/latest.json";

/// Stejné údaje, jaké vrací `check()` pluginu updater (`UpdateMetadata` v JS).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMetadata {
    rid: tauri::ResourceId,
    current_version: String,
    version: String,
    date: Option<String>,
    body: Option<String>,
    raw_json: serde_json::Value,
}

/// Přípona souboru, kterým jde nahradit balíček .deb, .rpm nebo AppImage (jinde se nekontroluje).
fn package_extension(bundle: Option<tauri::utils::config::BundleType>) -> Option<&'static str> {
    use tauri::utils::config::BundleType;
    match bundle? {
        BundleType::Deb => Some(".deb"),
        BundleType::Rpm => Some(".rpm"),
        BundleType::AppImage => Some(".AppImage"),
        _ => None,
    }
}

/// Chybová hláška, když nabízený soubor neodpovídá způsobu instalace; jinak `None`.
fn package_mismatch(extension: Option<&str>, download_path: &str) -> Option<String> {
    let ext = extension?;
    if download_path.ends_with(ext) {
        return None;
    }
    let format = ext.trim_start_matches('.');
    Some(atavia_core::tr!("app.update_no_package", format = format))
}

/// Výsledek dotazu na jednu adresu: chyba, žádná novější verze, nebo nabídka s verzí.
type Answer<T> = Result<Option<(String, T)>, String>;

/// Nabídky od nejnovější verze (stejná verze v pořadí adres). Chyba jen tehdy, když
/// selhaly všechny adresy; když aspoň jedna odpověděla, že novější verze není, je to `Ok`.
fn offers<T>(answers: Vec<Answer<T>>) -> Result<Vec<T>, String> {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    let mut answered = false;
    for answer in answers {
        match answer {
            Ok(Some((version, offer))) => match semver::Version::parse(&version) {
                Ok(v) => found.push((v, offer)),
                Err(e) => errors.push(e.to_string()),
            },
            Ok(None) => answered = true,
            Err(e) => errors.push(e),
        }
    }
    if found.is_empty() && !answered && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    // stabilní řazení: při stejné verzi zůstane dřív GitHub
    found.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(found.into_iter().map(|(_, o)| o).collect())
}

/// Zeptá se na každou adresu zvlášť a vrátí nalezené nabídky od nejnovější.
async fn check_all<R: Runtime>(
    webview: &Webview<R>,
    endpoints: &[String],
) -> Result<Vec<UpdateMetadata>, String> {
    let mut answers = Vec::new();
    for endpoint in endpoints {
        let answer: Answer<UpdateMetadata> = async {
            let url = Url::parse(endpoint).map_err(|e| e.to_string())?;
            let updater = webview
                .updater_builder()
                .endpoints(vec![url])
                .and_then(|b| b.build())
                .map_err(|e| e.to_string())?;
            let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
                return Ok(None);
            };
            let extension = package_extension(tauri::utils::platform::bundle_type());
            if let Some(error) = package_mismatch(extension, update.download_url.path()) {
                return Err(error);
            }
            // datum vydání ve stejném tvaru, jak je v souboru (RFC 3339)
            let date = update.raw_json["pub_date"].as_str().map(str::to_owned);
            let version = update.version.clone();
            let meta = UpdateMetadata {
                current_version: update.current_version.clone(),
                version: update.version.clone(),
                date,
                body: update.body.clone(),
                raw_json: update.raw_json.clone(),
                // plugin si aktualizaci najde podle čísla v tabulce zdrojů okna (downloadAndInstall)
                rid: webview.resources_table().add(update),
            };
            Ok(Some((version, meta)))
        }
        .await;
        answers.push(answer);
    }
    offers(answers)
}

/// Adresy pro kontrolu. Stažení `latest-half-hourly.json` slouží ve statistikách jako půlhodina práce,
/// proto se nečinný program (`worked` = false) ptá jen vlastní domény: o nové verzi se dozví,
/// ale nezapočítá se. Vývojové sestavení (`counted` = false, testy ovládání) se nepočítá nikdy.
/// Vlastní doména dostane i `build` (verze, systém a druh instalace), aby šly počty sčítat i podle nich;
/// nic, podle čeho by šlo poznat počítač nebo uživatele, se neposílá.
fn endpoints(periodic: bool, worked: bool, counted: bool, build: &str) -> Vec<String> {
    let (github, domain) = match (counted, periodic, worked) {
        (true, false, _) => (GITHUB_ENDPOINT, DOMAIN_START_ENDPOINT),
        (true, true, true) => (HALF_HOURLY_ENDPOINT, DOMAIN_HALF_HOURLY_ENDPOINT),
        _ => return vec![DOMAIN_ENDPOINT.into()],
    };
    vec![github.into(), format!("{domain}?{build}")]
}

/// Druh instalace pro statistiky; hodnoty zná i `.github/cloudflare/lib/counted.js`.
fn install_kind(portable: bool, bundle: Option<tauri::utils::config::BundleType>) -> &'static str {
    use tauri::utils::config::BundleType;
    match bundle {
        _ if portable => "portable",
        Some(BundleType::Nsis) => "setup",
        Some(BundleType::Msi) => "msi",
        Some(BundleType::Deb) => "deb",
        Some(BundleType::Rpm) => "rpm",
        Some(BundleType::AppImage) => "appimage",
        Some(BundleType::App | BundleType::Dmg) => "app",
        _ => "other",
    }
}

/// Parametry adresy: verze, systém s architekturou a druh instalace.
fn build_query() -> String {
    format!(
        "v={}&os={}-{}&kind={}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        install_kind(
            super::portable::is_portable(),
            tauri::utils::platform::bundle_type()
        )
    )
}

/// Kontrola po spuštění (`periodic` = false) nebo půlhodinová během práce. Bez připojení vrátí
/// chybu, kterou rozhraní tiše přejde.
#[tauri::command]
pub async fn update_check<R: Runtime>(
    webview: Webview<R>,
    periodic: bool,
) -> Result<Vec<UpdateMetadata>, String> {
    let worked = periodic && super::support::take_worked();
    let counted = !cfg!(debug_assertions);
    let endpoints = endpoints(periodic, worked, counted, &build_query());
    check_all(&webview, &endpoints).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_offer_first_and_errors_ignored() {
        // GitHub vrátí místo souboru stránku HTML (chyba), doména novou verzi
        let got = offers(vec![
            Err("error decoding response body".into()),
            Ok(Some(("2.0.120".into(), "doména"))),
        ]);
        assert_eq!(got, Ok(vec!["doména"]));
        // GitHub nabízí starou verzi, doména novější: novější první, stará jako záloha
        let got = offers(vec![
            Ok(Some(("2.0.118".into(), "github"))),
            Ok(Some(("2.0.120".into(), "doména"))),
        ]);
        assert_eq!(got, Ok(vec!["doména", "github"]));
        // stejná verze: GitHub první (statistiky, nic se nemění)
        let got = offers(vec![
            Ok(Some(("2.1.0".into(), "github"))),
            Ok(Some(("2.1.0".into(), "doména"))),
        ]);
        assert_eq!(got, Ok(vec!["github", "doména"]));
        // 2.0.10 je novější než 2.0.9 (ne podle textu)
        let got = offers(vec![
            Ok(Some(("2.0.9".into(), "a"))),
            Ok(Some(("2.0.10".into(), "b"))),
        ]);
        assert_eq!(got, Ok(vec!["b", "a"]));
    }

    #[test]
    fn idle_program_is_not_counted_but_still_checks() {
        assert_eq!(
            endpoints(false, false, true, "v=2.1.33"),
            [
                GITHUB_ENDPOINT.to_string(),
                format!("{DOMAIN_START_ENDPOINT}?v=2.1.33")
            ]
        );
        assert_eq!(
            endpoints(true, true, true, "v=2.1.33"),
            [
                HALF_HOURLY_ENDPOINT.to_string(),
                format!("{DOMAIN_HALF_HOURLY_ENDPOINT}?v=2.1.33")
            ]
        );
        assert_eq!(endpoints(true, false, true, ""), [DOMAIN_ENDPOINT]);
        // testy ovládání se nepočítají
        assert_eq!(endpoints(false, false, false, ""), [DOMAIN_ENDPOINT]);
        assert_eq!(endpoints(true, true, false, ""), [DOMAIN_ENDPOINT]);
    }

    #[test]
    fn query_names_version_system_and_kind() {
        use tauri::utils::config::BundleType;
        assert_eq!(install_kind(true, Some(BundleType::Nsis)), "portable");
        assert_eq!(install_kind(false, Some(BundleType::Nsis)), "setup");
        assert_eq!(install_kind(false, None), "other");
        let query = build_query();
        assert!(query.starts_with(concat!("v=", env!("CARGO_PKG_VERSION"), "&os=")));
        assert!(Url::parse(&format!("{DOMAIN_START_ENDPOINT}?{query}")).is_ok());
    }

    #[test]
    fn no_update_or_all_failed() {
        // jedna adresa odpoví „nic nového“, druhá selže: žádná aktualizace, ne chyba
        let got: Result<Vec<&str>, String> = offers(vec![Ok(None), Err("timeout".into())]);
        assert_eq!(got, Ok(vec![]));
        // obě selžou: chyba (rozhraní ji tiše přejde)
        let got: Result<Vec<&str>, String> = offers(vec![Err("a".into()), Err("b".into())]);
        assert_eq!(got, Err("a; b".into()));
        // nečitelné číslo verze se nepoužije
        let got = offers(vec![
            Ok(Some(("nesmysl".into(), "x"))),
            Ok(Some(("2.0.1".into(), "y"))),
        ]);
        assert_eq!(got, Ok(vec!["y"]));
    }

    #[test]
    fn wrong_package_is_refused() {
        use tauri::utils::config::BundleType;
        let deb = package_extension(Some(BundleType::Deb));
        let rpm = package_extension(Some(BundleType::Rpm));
        // instalace z .deb nedostane AppImage ani .rpm
        assert!(package_mismatch(deb, "/x/Atavia.2_2.0.172_amd64.deb").is_none());
        assert!(package_mismatch(deb, "/x/Atavia.2_2.0.172_amd64.AppImage").is_some());
        assert!(package_mismatch(rpm, "/x/Atavia.2-2.0.172-1.x86_64.rpm").is_none());
        assert!(package_mismatch(rpm, "/x/Atavia.2_2.0.172_amd64.deb").is_some());
        let appimage = package_extension(Some(BundleType::AppImage));
        assert!(package_mismatch(appimage, "/x/Atavia.2_2.0.172_amd64.AppImage").is_none());
        // Windows a Mac se nekontrolují
        assert_eq!(package_extension(Some(BundleType::Nsis)), None);
        assert_eq!(package_extension(None), None);
        assert!(package_mismatch(None, "/x/Atavia.2_2.0.172_x64-setup.exe").is_none());
    }
}
