//! Export rodokmenu jako webové stránky a tabulky (CSV, XLSX).

pub mod data;
pub mod site;
pub mod table;
mod xlsx;

pub use data::{Selection, group_names};
pub use site::{Site, SiteOptions, SiteSummary, generate, generate_with, home_preview, summary};
pub use table::{
    Column, ColumnInfo, Delimiter, Table, TableOptions, build_table, columns, table_preview,
};
