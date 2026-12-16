//! Document tabs, a strip under the title bar on Android instead of the title bar's centred document name — Android
//! has no native windows to put each open document in a window of its own (see `single-window-android.patch`), so
//! the documents it keeps in one window are switched with a tab, closed with its ×, and "+" opens the start screen
//! (Blank document, templates, Recent) to add another.

use std::cell::Cell;

use craft::ui::contract::BodyCx;
use craft::ui::tabs::{DocumentTab, DocumentTabs, DocumentTabsEvent};
use egui::Ui;
use serde_json::json;

use crate::WordApp;

/// Whether the slot that holds the strip should show at all this pass: Android only, and only once there is more
/// than one document to choose between (a single document is still named by the title bar itself).
pub(crate) fn visible(app: &WordApp) -> bool {
    cfg!(target_os = "android") && app.session.documents().len() > 1
}

pub(crate) fn show(ui: &mut Ui, _cx: &mut BodyCx<'_>, app: &mut WordApp) {
    if !visible(app) {
        return;
    }
    let docs = app.session.documents();
    let tabs: Vec<DocumentTab<u64>> = docs
        .iter()
        .map(|d| {
            let title = crate::documents::display_title(d);
            DocumentTab::new(d.id, title.clone()).modified(d.dirty).tooltip(title)
        })
        .collect();
    let selected = docs.iter().find(|d| d.active).map(|d| d.id);
    let mut strip = DocumentTabs::new(tl!("Open documents").to_string(), &tabs).reorderable(false).tear_off(false);
    if let Some(id) = selected {
        strip = strip.selected(id);
    }
    // `trailing`'s closure only paints; it can't touch `app` or return a value, so it leaves its click here for
    // the code below (which runs after `show`, once `strip` is done borrowing `ui`) to act on.
    let add_clicked = Cell::new(false);
    let out = strip
        .trailing(|ui| {
            if ui.add(egui::Button::new("+").frame(false)).on_hover_text(tl!("New document").to_string()).clicked() {
                add_clicked.set(true);
            }
        })
        .show(ui);

    let mut switch_to = None;
    let mut close_id = None;
    let mut open_home = add_clicked.get();
    for event in &out.events {
        match event {
            DocumentTabsEvent::Selected(id) | DocumentTabsEvent::Activated(id) => switch_to = Some(*id),
            DocumentTabsEvent::CloseRequested(id) => close_id = Some(*id),
            DocumentTabsEvent::EmptyDoubleClick => open_home = true,
            _ => {}
        }
    }
    if let Some(id) = switch_to {
        let _ = app.run("view.switchWindows", json!({ "id": id }));
    }
    if let Some(id) = close_id {
        let _ = app.run("file.close", json!({ "id": id }));
    }
    if open_home {
        let _ = app.run("ui.backstage", json!({ "value": true, "page": "home" }));
    }
}
