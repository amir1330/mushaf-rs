//! Headless-дымовой тест: окно, токены, страницы, аят, сайдбар, палитра.
//! Запускается без реального дисплея — через #[gpui::test].

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::Root;
use gpui_kit::prelude::*;
use gpui_kit::{size, px};

use crate::app_view::Mushaf;
use crate::layers::Layer;

fn setup(cx: &mut TestAppContext) -> (Entity<Mushaf>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::load_fonts(cx);
        crate::bind_keys(cx);
        let ui = quran_core::load_ui();
        crate::theme::init(cx, ui.dark);
    });

    let mut host = None;
    let (_win, vcx) = cx.add_window_view(|window, cx| {
        let ui = quran_core::load_ui();
        let view = cx.new(|cx| Mushaf::new(ui, window, cx));
        host = Some(view.clone());
        Root::new(view, window, cx)
    });
    vcx.simulate_resize(size(px(1600.), px(1000.)));
    (host.unwrap(), vcx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn boot_renders_and_decodes(cx: &mut TestAppContext) {
    let (view, mut cx) = setup(cx);

    // первый кадр без паники, затем фоновый декод
    frame(&mut cx);
    cx.run_until_parked();
    frame(&mut cx);

    // текущая страница декодирована и лежит в кэше
    let page = cx.update(|_, cx| view.read(cx).page);
    let cached = cx.update(|_, cx| view.read(cx).pages.read(cx).get(page).is_some());
    assert!(cached, "страница {page} не декодировалась");

    // сосед по развороту тоже (ТЗ §13: растеризация заранее)
    let neighbor = page ^ 1;
    if (1..=604).contains(&neighbor) {
        let n = cx.update(|_, cx| view.read(cx).pages.read(cx).get(neighbor).is_some());
        assert!(n, "соседняя страница разворота не декодировалась");
    }

    // аят: клик по строке → поповер привязан, Esc закрывает
    let first = cx.update(|_, cx| {
        view.read(cx)
            .ayahs
            .get(&page)
            .cloned()
            .unwrap_or_default()
            .first()
            .copied()
    });
    if let Some(first) = first {
        cx.update(|window, cx| {
            view.update(cx, |m, cx| m.select_ayah(first, window, cx));
        });
        frame(&mut cx);
        let open = cx.update(|_, cx| view.read(cx).layers.contains(Layer::AyahPopover));
        assert!(open, "поповер аята не открылся");

        // multiply-подсветка запеклась (ТЗ §9)
        cx.run_until_parked();
        let baked = cx.update(|_, cx| {
            let m = view.read(cx);
            m.pages
                .read(cx)
                .get_baked(page, first)
                .is_some()
        });
        assert!(baked, "подсветка выбранного аята не запеклась");

        // Esc закрывает один слой (ТЗ §5)
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        frame(&mut cx);
        let closed = cx.update(|_, cx| !view.read(cx).layers.contains(Layer::AyahPopover));
        assert!(closed, "Esc не закрыл поповер аята");
    }

    // сайдбар: «[» открывает, Esc закрывает (ТЗ §5, §10)
    cx.simulate_keystrokes("[");
    cx.run_until_parked();
    frame(&mut cx);
    let side = cx.update(|_, cx| view.read(cx).layers.contains(Layer::Sidebar));
    assert!(side, "сайдбар не открылся по [");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    frame(&mut cx);
    let side2 = cx.update(|_, cx| !view.read(cx).layers.contains(Layer::Sidebar));
    assert!(side2, "Esc не закрыл сайдбар");

    // палитра: Ctrl+K, ввод «2:255», Enter выполняет, слой закрывается (ТЗ §7)
    cx.simulate_keystrokes("ctrl-k");
    cx.run_until_parked();
    frame(&mut cx);
    let pal = cx.update(|_, cx| view.read(cx).layers.contains(Layer::Palette));
    assert!(pal, "палитра не открылась по ctrl-k");

    cx.update(|window, cx| {
        // вне view.update: подписка на ввод сама вызовет rebuild
        let input = view.read(cx).palette.input.clone();
        input.update(cx, |s, cx| s.set_value("2:255", window, cx));
    });
    frame(&mut cx);
    let dbg_val = cx.update(|_, cx| {
        view.read(cx).palette.input.read(cx).value().to_string()
    });
    let dbg_items = cx.update(|_, cx| view.read(cx).palette.items.len());
eprintln!("[dbg] value={dbg_val:?} items={dbg_items} kind={:?}", cx.update(|_, cx| view.read(cx).palette.items.first().map(|i| match i { crate::palette::Item::Page(_) => "page".to_string(), crate::palette::Item::Surah(_) => "surah".to_string(), crate::palette::Item::Juz(_) => "juz".to_string(), crate::palette::Item::Hizb(_) => "hizb".to_string(), crate::palette::Item::Ayah(a,b) => format!("ayah {a}:{b}"), crate::palette::Item::Search(..) => "search".to_string() })));
    let has_ayah = cx.update(|_, cx| {
        view.read(cx)
            .palette
            .items
            .iter()
            .any(|it| matches!(it, crate::palette::Item::Ayah(2, 255)))
    });
    assert!(has_ayah, "парсер «2:255» не нашёл аят");

    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    frame(&mut cx);
    let pal2 = cx.update(|_, cx| !view.read(cx).layers.contains(Layer::Palette));
    assert!(pal2, "Enter не закрыл палитру после перехода");

    // после перехода на аят он подсвечен, окно аята НЕ открыто (ТЗ §7)
    let sel = cx.update(|_, cx| view.read(cx).sel == Some((2, 255)));
    let no_pop = cx.update(|_, cx| !view.read(cx).layers.contains(Layer::AyahPopover));
    assert!(sel, "переход из палитры не подсветил аят 2:255");
    assert!(no_pop, "окно аята не должно открываться само из палитры");
}
