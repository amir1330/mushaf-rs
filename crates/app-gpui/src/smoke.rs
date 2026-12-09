//! Headless-дымовой тест: окно, тема, страницы, аят, сайдбар, палитра.
//! Запускается без реального дисплея — через #[gpui::test].

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::{Root, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{size, px};

use crate::app_view::Mushaf;

fn setup(cx: &mut TestAppContext) -> (Entity<Mushaf>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::load_fonts(cx);
        crate::bind_keys(cx);
        let ui = quran_core::load_ui();
        let dms = quran_core::system_palettes();
        crate::apply_theme(cx, dms.as_ref(), ui.dark);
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

    // первый кадр: страница могла ещё не декодироваться — рисуем без паники
    frame(&mut cx);
    // фон догружает страницы
    cx.run_until_parked();
    frame(&mut cx);

    // текущая страница декодирована и лежит в кэше
    let page = cx.update(|_, cx| view.read(cx).page);
    let cached = cx.update(|_, cx| view.read(cx).pages_handle().read(cx).get(page).is_some());
    assert!(cached, "страница {page} не декодировалась");

    // разворот на 1600px: следующая тоже должна быть в кэше
    if page < 604 {
        let next = cx.update(|_, cx| {
            view.read(cx).pages_handle().read(cx).get(page + 1).is_some()
        });
        assert!(next, "соседняя страница разворота не декодировалась");
    }

    // клик по аяту — модалка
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
        let has = cx.update(|window, cx| window.has_active_dialog(cx));
        assert!(has, "модалка аята не открылась");

        // Esc закрывает
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        frame(&mut cx);
        let sel = cx.update(|_, cx| view.read(cx).sel);
        assert_eq!(sel, None, "Esc не закрыл модалку аята");
    }

    // сайдбар: открыть, кадр, закрыть
    cx.simulate_keystrokes("ctrl-b");
    cx.run_until_parked();
    frame(&mut cx);
    let sheet = cx.update(|window, cx| window.has_active_sheet(cx));
    assert!(sheet, "сайдбар не открылся по ctrl-b");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    frame(&mut cx);

    // палитра: открыть, кадр, закрыть
    cx.simulate_keystrokes("ctrl-k");
    cx.run_until_parked();
    frame(&mut cx);
    let pal = cx.update(|window, cx| window.has_active_dialog(cx));
    assert!(pal, "палитра не открылась по ctrl-k");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    frame(&mut cx);
}
