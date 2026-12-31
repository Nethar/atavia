//! Odhad velikosti webu v jednom souboru, aby byl vidět ještě před uložením.
//!
//! Stránky se sestaví doopravdy, jen bez obrázků; ty se odhadnou podle velikosti v rodokmenu,
//! protože zmenšit je všechny by trvalo moc dlouho.

use std::collections::HashMap;

use serde::Serialize;

use crate::store::{Store, StoreError};

use super::single::single_html;
use super::{Progress, Site, SiteOptions, completed, lock, model, pages, scans};

/// Obvyklá velikost náhledu fotky (`thumbs.rs`).
const THUMBNAIL: usize = 35_000;
/// Kolik zabere prázdný obrázek na místě opakovaného portrétu.
const BLANK: usize = 100;
/// Nad tolik osob by sestavení stránek trvalo dlouho, i jejich velikost se jen odhadne.
const RENDERED_PEOPLE: usize = 10_000;
/// Obvyklá velikost stránek na jednu osobu a kolik z ní zbude po zabalení.
const PER_PERSON: usize = 10_000;
const PER_PERSON_PACKED: usize = 800;

/// Odhad velikosti jednoho souboru v bajtech.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SingleSize {
    pub open: usize,
    /// Se zaheslováním; texty jsou v něm zabalené.
    pub protected: usize,
}

pub fn single_size(store: &Store, options: &SiteOptions) -> Result<SingleSize, StoreError> {
    let options = completed(options);
    let m = model::Model::build(store, &options)?;
    let mut images = if options.source_scans {
        scans::estimate(store, &m)?
    } else {
        0
    };
    for &id in m.media.keys() {
        images += store.media_size(id)?;
    }
    for &id in m
        .media
        .keys()
        .chain(m.portraits.iter().filter(|p| !m.media.contains_key(p)))
    {
        if pages::is_image(&m, id) {
            let size = store.media_size(id)?;
            // z malé fotky se náhled nedělá
            if size > THUMBNAIL {
                images += THUMBNAIL;
            } else if !m.media.contains_key(&id) {
                images += size;
            }
        }
    }
    let (text, packed) = if m.people.len() > RENDERED_PEOPLE {
        let n = m.people.len();
        (n * PER_PERSON, n * PER_PERSON_PACKED)
    } else {
        text_size(&m, &options)?
    };
    Ok(SingleSize {
        open: text + base64_len(images),
        protected: base64_len(packed + images),
    })
}

/// Velikost stránek bez obrázků, holých a zabalených.
fn text_size(m: &model::Model, options: &SiteOptions) -> Result<(usize, usize), StoreError> {
    let none = Progress::none();
    let scans = scans::Scans::default();
    let site = Site {
        files: pages::render(m, options, &scans, &HashMap::new(), &none)?,
        ..Default::default()
    };
    let html =
        single_html(&site, options, pages::STYLE, pages::SCRIPT, false, &none).unwrap_or_default();
    let shown = html.windows(4).filter(|w| w == b"<img").count();
    let packed = lock::deflate(&html).map_or(html.len(), |d| d.len());
    Ok((html.len() + shown * BLANK, packed))
}

fn base64_len(n: usize) -> usize {
    n.div_ceil(3) * 4
}
