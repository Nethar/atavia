//! Výročí, kalendář, statistika, tabulky četností a kalkulačka dat.
//!
//! - [`anniversaries`]: výročí narození, úmrtí a svatby (s názvy výročí svatby),
//!   nejbližší výročí pro připomenutí po otevření rodokmenu,
//! - [`ics`]: kalendář výročí pro kalendářové aplikace,
//! - [`stats`]: statistika rodokmenu a zajímavosti,
//! - [`highlights`]: kalendář roku, žebříčky a krajní místa (i pro web),
//! - [`family_records`]: svatby, rodiče a prarodiče (i pro web),
//! - [`births`]: graf narození po desetiletích a stoletích (i pro web),
//! - [`child_mortality`]: zemřelí do 1 roku a do 10 let (i pro web),
//! - [`pedigree`]: zaplněnost vývodu po generacích (i pro web),
//! - [`names`]: četnosti jmen a příjmení,
//! - [`person_list`]: seznam osob po generacích,
//! - [`gregorian`]: počítání s daty (kalkulačka dat),
//! - [`date_hint`]: nápověda pod polem data (jak program datum pochopil),
//! - [`doc`]: vícestránkové PDF (seznamy, tabulky, grafy).

pub(crate) mod age;
pub mod anniversaries;
pub mod births;
pub mod child_mortality;
mod data;
pub mod date_hint;
pub mod doc;
pub mod family_records;
pub mod gregorian;
pub mod highlights;
pub mod ics;
mod metrics;
pub mod names;
pub mod pedigree;
pub mod person_list;
pub mod stats;

pub use anniversaries::{
    Anniversary, AnniversaryFilter, AnniversaryKind, AnniversaryScope, wedding_name,
};
pub(crate) use data::collate_key;
pub use doc::{PdfDocument, document_pdf};
pub use family_records::RecordGroup;
pub use gregorian::{DateDifference, DateInfo, Ymd, add_span, difference};
pub use highlights::{Highlights, YearCalendar};
pub use ics::IcsOptions;
pub use names::{FrequencyOptions, NameFrequencies};
pub use pedigree::PedigreeFill;
pub use person_list::{ListOrder, PersonList};
pub use stats::{StatPerson, TreeStatistics};
