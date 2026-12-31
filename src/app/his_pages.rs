use std::collections::BTreeMap;
use std::sync::Arc;

use rune::{El, Image, ImageCache, ScrollSpec, Shape, Tx, col, el, row, text};

use super::page::Page;
use super::parts;
use super::sort_out::item_key;
use super::state::State;
use super::words;
use crate::look::{self, ACCENT, INK, INK_2, INK_3, PAPER, WHITE};
use crate::sorting::{Item, Picture, Place, Shot, Sorting};
use crate::store::Store;

const PAGE_WIDTH: f32 = 860.0;
const PAGE_KEY: &str = "whole-page-scroll";
const ABOVE: f32 = 220.0;

#[derive(Default)]
pub(super) struct Album {
    images: BTreeMap<String, Image>,
    whole: Option<(String, Image)>,
    open: Option<(Place, usize)>,
}

impl State {
    pub(super) fn load_clips(&mut self) {
        let Page::Sort(page) = &self.page else {
            return;
        };
        let topic = page.topic;
        let files = self
            .store()
            .and_then(Store::sorting)
            .and_then(|sorting| sorting.topics.get(topic))
            .into_iter()
            .flat_map(|topic| &topic.items)
            .flat_map(|item| &item.pictures)
            .map(|picture| &picture.clip.file)
            .filter(|file| !page.album.images.contains_key(*file));
        let loaded = self.pictures(files);
        if let Page::Sort(page) = &mut self.page {
            page.album.images.extend(loaded);
        }
    }

    fn pictures<'a>(&self, files: impl Iterator<Item = &'a String>) -> Vec<(String, Image)> {
        let Some(store) = self.store() else {
            return Vec::new();
        };
        let cache = ImageCache::new(Arc::new(|| {}));
        let mut loading: Vec<(String, Image)> = files
            .filter_map(|file| {
                let image = cache.load(store.picture(file).ok()?);
                Some((file.clone(), image))
            })
            .collect();
        loading.retain(|(_, image)| image.wait().is_ok());
        loading
    }

    fn open_whole(&mut self, place: Place, at: usize, tx: &mut Tx) {
        let Some(shot) = self
            .question(place)
            .and_then(|item| item.pictures.get(at))
            .map(|picture| picture.whole.clone())
        else {
            return;
        };
        let down = shot.marks.first().map_or(0.0, |[_, top, _, _]| {
            *top as f32 * PAGE_WIDTH / shot.size[0].max(1) as f32
        });
        let held = match &self.page {
            Page::Sort(page) => page.album.whole.clone(),
            _ => None,
        };
        let held = held.filter(|(file, _)| *file == shot.file);
        let Some(whole) = held.or_else(|| self.pictures([&shot.file].into_iter()).pop()) else {
            self.refuse(words::NO_PAGE_PICTURE.to_owned());
            return;
        };
        if let Page::Sort(page) = &mut self.page {
            page.album.whole = Some(whole);
            page.album.open = Some((place, at));
            tx.scroll_to_instant(PAGE_KEY, 0.0, (down - ABOVE).max(0.0));
        }
    }

    fn close_whole(&mut self) {
        if let Page::Sort(page) = &mut self.page {
            page.album.open = None;
        }
    }
}

pub(super) fn clips(place: Place, item: &Item, album: &Album) -> Option<El> {
    let shown: Option<Vec<(usize, &Picture, &Image)>> = item
        .pictures
        .iter()
        .enumerate()
        .map(|(at, picture)| Some((at, picture, album.images.get(&picture.clip.file)?)))
        .collect();
    let shown = shown.filter(|shown| !shown.is_empty())?;
    let mut last = None;
    let mut parts = Vec::new();
    for (at, picture, image) in shown {
        let here = (&picture.house, picture.page, &picture.under);
        if last != Some(here) {
            let named = last.is_none_or(|(house, ..)| house != &picture.house);
            parts.push(source(&picture.house, picture.page, &picture.under, named).pt(4.0));
        }
        last = Some(here);
        parts.push(clip(place, at, picture, image));
    }
    Some(
        col().gap(12.0).children(parts).children(sum(item)).child(
            text("The red outline is ours. Click a picture to see the whole page.")
                .font(look::DETAIL)
                .color(INK_3.color())
                .wrap(),
        ),
    )
}

pub(super) fn sum(item: &Item) -> Option<El> {
    (item.lines.len() > 1).then(|| {
        text(super::sort_out::in_all(item))
            .font(look::SMALL_STRONG)
            .color(INK.color())
    })
}

pub(super) fn source(house: &str, page: u32, under: &str, named: bool) -> El {
    let page = match under.is_empty() {
        true => format!("Page {page}"),
        false => format!("Page {page}, under {under}"),
    };
    let house = named.then(|| {
        text(format!("Your {house} document"))
            .font(look::DETAIL)
            .color(INK_2.color())
            .wrap()
    });
    col().gap(2.0).children(house).child(
        text(page)
            .font(look::SMALL_STRONG)
            .color(ACCENT.color())
            .wrap(),
    )
}

fn clip(place: Place, at: usize, picture: &Picture, image: &Image) -> El {
    el().key(item_key(&format!("clip-{at}"), place))
        .label(format!("See the whole of page {}", picture.page))
        .focusable(true)
        .w_full()
        .px(1.0)
        .py(8.0)
        .radius(6.0)
        .fill(WHITE.color())
        .border(1.0, INK.alpha(0.2))
        .hover_border(ACCENT.color())
        .on_press_tx(move |s: &mut State, tx| s.open_whole(place, at, tx))
        .child(shot(&picture.clip, image).w_full())
}

fn shot(shot: &Shot, image: &Image) -> El {
    let [wide, tall] = shot.size.map(|side| side.max(1) as f32);
    let marks = shot.marks.clone();
    el().aspect_ratio(wide / tall)
        .fill(WHITE.color())
        .pixels(image.pixels())
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .shape_with(move |[width, _], _| outlines(&marks, width / wide)),
        )
}

fn outlines(marks: &[[u32; 4]], scale: f32) -> Shape {
    marks.iter().fold(Shape::new(), |shape, mark| {
        let [left, top, right, bottom] = mark.map(|side| side as f32 * scale);
        shape.stroke(
            [
                [left, top],
                [right, top],
                [right, bottom],
                [left, bottom],
                [left, top],
                [right, top],
            ],
            2.0,
            ACCENT.color(),
        )
    })
}

pub(super) fn whole_page(sorting: &Sorting, album: &Album) -> Option<El> {
    let (place, at) = album.open?;
    let picture = sorting.item(place)?.pictures.get(at)?;
    let (_, image) = album.whole.as_ref()?;
    let bar = row()
        .w_full()
        .pl(28.0)
        .pr(16.0)
        .py(14.0)
        .gap(16.0)
        .center_y()
        .child(
            text(format!(
                "Your {} document, page {}",
                picture.house, picture.page
            ))
            .key("whole-page-title")
            .font(look::ROW)
            .color(INK.color())
            .grow(1.0)
            .min_w(0.0)
            .wrap(),
        )
        .child(parts::close_button(
            "whole-page-close",
            "Close the page",
            INK,
            |s, _| s.close_whole(),
        ));
    let sheet = col()
        .key("whole-page")
        .role("dialog")
        .label("The whole page")
        .modal(true, State::close_whole)
        .h_full()
        .min_h(0.0)
        .radius(24.0)
        .clip_rounded(24.0)
        .fill(PAPER.color())
        .shadow(40.0, 12.0, INK.alpha(0.3))
        .child(bar)
        .child(
            col()
                .key(PAGE_KEY)
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(shot(&picture.whole, image).w(PAGE_WIDTH)),
        );
    Some(
        col()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .py(28.0)
            .items_center()
            .fill(INK.alpha(0.55))
            .child(sheet),
    )
}
