//! Missing Fonts (Home › Font › Replace Missing Font…): the fonts the open document asks for that this device
//! doesn't have, each drawn with an automatic substitute until the person picks an installed family instead, or
//! adds the font file(s) themselves — picking several at once installs the whole batch in one go, so a font
//! collection only has to be added once; every font added this way is kept (see `android-user-fonts.patch`) and
//! offered here again for the next document that asks for it. (Android.)

use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::Text;
use craft::ui::form::Field;
use craft::ui::layout_components::Stack;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::sections::{DialogRole, FooterButton};
use egui::{Context, Ui};
use serde_json::{Value, json};

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

/// The dialog's key, which is also the name `dialogs::open` knows it by.
const KEY: &str = "missingFonts";

fn label(text: impl std::fmt::Display) -> Label {
    Label::from(text.to_string())
}

/// What the dialog asks the app to do; the settle hook runs them, since the dialog holds no app.
enum Request {
    /// Draw `family` with `with` (`None`: back to the automatic substitute).
    Replace { family: String, with: Option<String> },
    /// Opens the (multi-file-capable) font picker and installs everything picked, kept for next time.
    AddFont,
}

/// Missing Fonts on the dialog stack.
pub(crate) struct MissingFontsDialog {
    id: DialogId,
    /// The document's missing families, refreshed by `prepare`.
    missing: Vec<String>,
    /// The replacement chosen so far for each missing family that has one (family, with), refreshed by `prepare`.
    chosen: Vec<(String, String)>,
    /// Every installed family, refreshed by `prepare`.
    families: Vec<String>,
    requests: Vec<Request>,
}

/// Opens Missing Fonts; `None` for another name.
pub(crate) fn open(app: &mut WordApp, name: &str, _params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    if name != KEY {
        return None;
    }
    let dialog = MissingFontsDialog { id: dialog_id(KEY), missing: Vec::new(), chosen: Vec::new(), families: Vec::new(), requests: Vec::new() };
    Some(open_with(app, parent, dialog, DialogHooks { prepare: Some(prepare), settle }))
}

fn prepare(app: &mut WordApp, id: DialogId) {
    let missing = wordcraft_fonts::word::missing_families(false);
    let chosen = wordcraft_fonts::word::replacements();
    let families = wordcraft_fonts::FontDb::global().families();
    if let Some(d) = app.dialog_host.get_mut_by_id::<MissingFontsDialog>(id) {
        d.missing = missing;
        d.chosen = chosen;
        d.families = families;
    }
    let _ = app;
}

impl MissingFontsDialog {
    fn body(&mut self, ui: &mut Ui) {
        if self.missing.is_empty() {
            Text::new(label(tl!("Every font this document uses is available."))).show(ui);
            return;
        }
        Text::new(label(tl!("These fonts aren't installed, so similar ones are used instead. Pick a replacement for each, or add \
             the font files yourself — select your whole collection at once below and every one of them stays \
             available from now on, in every document.")))
        .show(ui);
        ui.add_space(6.0);
        let entries: Vec<Entry<String>> = std::iter::once(Entry::new(String::new(), label(tl!("Automatic"))))
            .chain(self.families.iter().map(|f| Entry::new(f.clone(), label(f))))
            .collect();
        let chosen = self.chosen.clone();
        Stack::new().show(ui, |ui, _| {
            for family in self.missing.clone() {
                let mut current = chosen.iter().find(|(a, _)| a.eq_ignore_ascii_case(&family)).map(|(_, b)| b.clone()).unwrap_or_default();
                let before = current.clone();
                Field::new(label(&family)).show(ui, |ui, _| Select::new(label(&family), Bind::bound(&mut current), &entries).show(ui));
                if current != before {
                    let with = if current.is_empty() { None } else { Some(current.clone()) };
                    self.requests.push(Request::Replace { family, with });
                }
            }
        });
        ui.add_space(6.0);
        if Button::new(tl!("Add font files…").to_string()).show(ui).clicked() {
            self.requests.push(Request::AddFont);
        }
    }
}

impl StackDialog for MissingFontsDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        self.id
    }

    fn key(&self) -> Option<&str> {
        Some(KEY)
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<()>> {
        let close = [FooterButton::new(label(tl!("Close")), DialogRole::Cancel)];
        let shown = Dialog::new(label(tl!("Missing Fonts"))).buttons(close).show(ui, |ui, _| self.body(ui));
        shown.output.closed.map(|_| DialogResult::Ok(()))
    }

    fn json_fields(&self) -> Option<Value> {
        Some(json!({}))
    }
}

/// Runs what the dialog asked for. Kept until the dialog is gone: a pick's result (status text, a font added or
/// refused) should still land even on the pass the person also clicked Close.
fn settle(app: &mut WordApp, _ctx: &Context, id: DialogId) -> Settle {
    let requests = app.dialog_host.get_mut_by_id::<MissingFontsDialog>(id).map(|d| std::mem::take(&mut d.requests)).unwrap_or_default();
    for request in requests {
        match request {
            Request::Replace { family, with } => {
                let params = match with {
                    Some(w) => json!({"family": family, "with": w}),
                    None => json!({"family": family}),
                };
                if let Err(e) = app.run("font.replace", params) {
                    app.status(e);
                }
            }
            Request::AddFont => {
                let _ = app.run("font.add", json!({}));
            }
        }
    }
    if app.dialog_host.take_by_id::<MissingFontsDialog>(id).is_some() { Settle::Done } else { Settle::Keep }
}
