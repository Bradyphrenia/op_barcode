//! Gemeinsames Rechtsklick-Menü für einzeilige Textfelder.
use eframe::egui::{self, TextEdit, ViewportCommand, text::CCursorRange};

pub fn field(
    ui: &mut egui::Ui,
    rect: Option<egui::Rect>,
    name: &str,
    text: &mut dyn egui::TextBuffer,
) -> egui::Response {
    let id = ui.make_persistent_id(name);
    let ctx = ui.ctx().clone();
    let editable = text.is_mutable();
    // TextEdit verschiebt den Cursor schon beim Drücken der rechten Maustaste.
    let previous =
        if ctx.input(|i| i.pointer.secondary_pressed()) && ctx.memory(|m| m.has_focus(id)) {
            TextEdit::load_state(&ctx, id)
                .and_then(|state| state.cursor.char_range())
                .filter(|range| !range.is_empty())
        } else {
            None
        };
    let edit = TextEdit::singleline(text)
        .id(id)
        .align(egui::Align2::LEFT_CENTER);
    let response = match rect {
        Some(rect) => ui.put(rect, edit),
        None => ui.add_sized([410.0, 24.0], edit.hint_text("Kein Pfad ausgewählt")),
    };
    let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
    if response.hovered()
        && let Some(range) = previous
    {
        state.cursor.set_char_range(Some(range));
        state.clone().store(&ctx, id);
    }
    let key = id.with("menu_selection");
    if response.secondary_clicked() {
        let selection = state.cursor.char_range().unwrap_or_default();
        ctx.data_mut(|d| d.insert_temp(key, selection));
    }
    response.context_menu(|ui| {
        let selection = ctx
            .data(|d| d.get_temp::<CCursorRange>(key))
            .unwrap_or_default();
        let value = text.as_str();
        let all = CCursorRange::select_all_str(value);
        let selected = if selection.is_empty() { all } else { selection };
        let mut restore = selection;
        ui.set_min_width(142.0);
        if editable
            && ui
                .add_enabled(!selection.is_empty(), egui::Button::new("Ausschneiden"))
                .clicked()
        {
            ctx.send_viewport_cmd(ViewportCommand::RequestCut);
        } else if ui
            .add_enabled(!value.is_empty(), egui::Button::new("Kopieren"))
            .clicked()
        {
            ctx.copy_text(selected.slice_str(value).to_owned());
        } else if editable && ui.button("Einfügen").clicked() {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
        } else {
            ui.separator();
            if !ui
                .add_enabled(!value.is_empty(), egui::Button::new("Alles auswählen"))
                .clicked()
            {
                return;
            }
            restore = all;
        }
        // Die nativen Befehle kommen im nächsten Frame als normale Editor-Ereignisse an.
        state.cursor.set_char_range(Some(restore));
        state.store(&ctx, id);
        ui.close();
        response.request_focus();
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, pos2, text::CCursor, vec2};

    #[test]
    fn menu_preserves_selection_and_routes_clipboard_events() {
        for action in ["Kopieren", "Einfügen", "Ausschneiden", "Alles auswählen"] {
            let ctx = egui::Context::default();
            let mut value = String::from("aÖ12b");
            let frame = |events, value: &mut String| {
                ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let rect = egui::Rect::from_min_size(pos2(20., 20.), vec2(280., 25.));
                        field(ui, Some(rect), "barcode", value);
                    },
                )
            };
            frame(vec![], &mut value);
            let click = |pos, button, pressed| {
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]
            };
            let at = pos2(43., 32.);
            for pressed in [true, false] {
                frame(click(at, PointerButton::Primary, pressed), &mut value);
            }
            let focused = ctx.memory(|m| m.focused()).unwrap();
            let mut state = TextEdit::load_state(&ctx, focused).unwrap();
            state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(1), CCursor::new(4))));
            state.store(&ctx, focused);
            for pressed in [true, false] {
                frame(click(at, PointerButton::Secondary, pressed), &mut value);
            }
            let menu = frame(vec![], &mut value);
            let pos = menu
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == action => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Menüeintrag fehlt: {action}"));
            frame(click(pos, PointerButton::Primary, true), &mut value);
            let output = frame(click(pos, PointerButton::Primary, false), &mut value);
            let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
            match action {
                "Kopieren" => assert!(
                    output
                        .platform_output
                        .commands
                        .iter()
                        .any(|c| matches!(c,egui::OutputCommand::CopyText(t) if t=="Ö12"))
                ),
                "Einfügen" => {
                    assert!(commands.contains(&ViewportCommand::RequestPaste));
                    frame(vec![Event::Paste("XY".into())], &mut value);
                    assert_eq!(value, "aXYb");
                }
                "Ausschneiden" => {
                    assert!(commands.contains(&ViewportCommand::RequestCut));
                    frame(vec![Event::Cut], &mut value);
                    assert_eq!(value, "ab");
                }
                _ => {
                    frame(vec![Event::Text("neu".into())], &mut value);
                    assert_eq!(value, "neu");
                }
            }
        }
    }
}
