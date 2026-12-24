//! Které obrázky zápisu ukázat, když nemají být všechny. K zápisu lidé vkládají výřez i fotku celé
//! dvoustrany a v knize nebo na webu by obojí ukazovalo totéž.

use super::ImageFrame;
use crate::store::StoreError;

/// Výřez zápisu je nízký a dlouhý: šířka aspoň 1,8násobek výšky. Dvoustrana matriky má poměr
/// asi 1,5 a fotka z telefonu na šířku nejvýš 1,78.
pub(super) fn is_strip((width, height): (u32, u32)) -> bool {
    u64::from(width) * 10 >= u64::from(height) * 18
}

/// Obrázky, které zápis ukazují nejlépe: všechny s označenou částí (zápis může pokračovat na
/// další stránce), jinak jeden, a to nejdelší nízký výřez, jinak první v pořadí. `size` vrací rozměry, nebo `None` u obrázku, který nejde ukázat;
/// takový se přeskočí.
pub(crate) fn main_images(
    images: &[i64],
    frames: &[ImageFrame],
    mut size: impl FnMut(i64) -> Result<Option<(u32, u32)>, StoreError>,
) -> Result<Vec<i64>, StoreError> {
    let framed = |id: i64| frames.iter().any(|f| f.media == id);
    let mut marked = Vec::new();
    for &id in images.iter().filter(|id| framed(**id)) {
        if size(id)?.is_some() {
            marked.push(id);
        }
    }
    if !marked.is_empty() {
        return Ok(marked);
    }
    let mut first = None;
    let mut strip: Option<(i64, (u32, u32))> = None;
    for &id in images.iter().filter(|id| !framed(**id)) {
        let Some(s) = size(id)? else { continue };
        first.get_or_insert(id);
        let longer =
            |b: (u32, u32)| u64::from(s.0) * u64::from(b.1) > u64::from(b.0) * u64::from(s.1);
        if is_strip(s) && strip.is_none_or(|(_, b)| longer(b)) {
            strip = Some((id, s));
        }
    }
    Ok(strip.map(|(id, _)| id).or(first).into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(images: &[(i64, u32, u32)], framed: &[i64]) -> Vec<i64> {
        let ids: Vec<i64> = images.iter().map(|i| i.0).collect();
        let frames: Vec<ImageFrame> = framed
            .iter()
            .map(|&media| ImageFrame {
                media,
                ..Default::default()
            })
            .collect();
        main_images(&ids, &frames, |id| {
            let (_, w, h) = images.iter().find(|i| i.0 == id).unwrap();
            Ok((*w > 0).then_some((*w, *h)))
        })
        .unwrap()
    }

    #[test]
    fn marked_then_strip_then_first() {
        let (spread, strip, page) = ((1, 3000, 2000), (2, 1600, 300), (3, 2000, 3000));
        assert_eq!(pick(&[spread, strip, page], &[3]), [3]);
        // zápis přes dvě stránky má označené obě
        assert_eq!(pick(&[spread, strip, page], &[1, 3]), [1, 3]);
        assert_eq!(pick(&[spread, strip, page], &[]), [2]);
        assert_eq!(pick(&[spread, page], &[]), [1]);
        // fotka z telefonu na šířku není výřez, z víc výřezů vyhraje nejdelší
        assert_eq!(pick(&[page, (4, 1920, 1080)], &[]), [3]);
        assert_eq!(pick(&[(5, 900, 400), strip], &[]), [2]);
        // nečitelný obrázek se přeskočí, i označený
        assert_eq!(pick(&[(6, 0, 0), spread], &[6]), [1]);
        assert!(pick(&[(6, 0, 0)], &[]).is_empty());
        assert!(pick(&[], &[]).is_empty());
    }
}
