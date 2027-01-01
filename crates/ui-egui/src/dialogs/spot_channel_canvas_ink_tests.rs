//! #32132: while New Spot Channel or a spot channel's options are on top, the Eyedropper shows as current and a click on
//! the image sets the ink from the active channel, as a grey (no ink is white), without opening the Color Picker.

use craft::color_ui::ui::ColorPickerDialog;
use craft::ui::dialog::DialogId;
use craft::ui::patterns::form_dialogs::HostedParamDialog;
use egui::Modifiers;
use serde_json::json;

use super::{open, open_new_spot};
use crate::PhotocraftApp;
use crate::canvas::testing;
use crate::dialogs::canvas_input::{DialogPick, armed, shown_tool};
use crate::dialogs::testing::{cancel, show};
use crate::state::Tool;

/// 40 × 20, filled blue, a selection on its right half; the Brush selected.
fn app() -> Box<PhotocraftApp> {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({"width": 40, "height": 20})).unwrap();
    app.run("edit.fill", json!({"contents": "color", "color": "#0000ff"})).unwrap();
    app.run("select.rect", json!({"x": 20, "y": 0, "width": 20, "height": 20})).unwrap();
    crate::tool_memory::select(&mut app, Tool::Brush);
    app
}

fn swatch(app: &PhotocraftApp, id: DialogId) -> [f32; 3] {
    app.framework.dialogs.get_by_id::<HostedParamDialog>(id).unwrap().fields().color("color").unwrap()
}

fn click(app: &mut PhotocraftApp, at: [f64; 2]) {
    testing::clear_of_dialogs(app, at);
    testing::click(app, at, Modifiers::NONE);
}

#[test]
fn a_click_in_new_spot_channel_reads_the_new_channel() {
    let mut app = app();
    let id = open_new_spot(&mut app).unwrap();
    show(&mut app);
    assert_eq!(armed(&app), Some(DialogPick::SpotInk));
    assert_eq!(shown_tool(&app), Tool::Eyedropper, "the Eyedropper shows as current");
    assert_eq!(swatch(&app, id), [1.0, 0.0, 0.0]);

    // A pure blue area without ink in the new channel gives white, and no picker opens.
    click(&mut app, [5.5, 10.5]);
    assert_eq!(swatch(&app, id), [1.0, 1.0, 1.0], "no ink reads as white");
    assert!(!app.framework.dialogs.is_open::<ColorPickerDialog>(), "the Color Picker does not open");
    assert_eq!(app.framework.dialogs.stack().top(), Some(id), "the dialog stays open");
    // The selection became full ink: a channel that holds ink gives its grey, black here (not measured).
    click(&mut app, [30.5, 10.5]);
    assert_eq!(swatch(&app, id), [0.0, 0.0, 0.0]);

    cancel(&mut app, id).unwrap();
    assert_eq!(shown_tool(&app), Tool::Brush, "the Brush shows again");
    assert!(app.session.active().unwrap().doc.channels.is_empty(), "Cancel discards the channel and the sampled ink");
}

#[test]
fn a_spot_channels_options_take_the_ink_and_an_alpha_channels_do_not() {
    let mut app = app();
    app.run("select.deselect", json!({})).unwrap();
    app.run("channel.newSpot", json!({"name": "Ink"})).unwrap();
    let id = open(&mut app, &json!(0)).unwrap();
    show(&mut app);
    assert_eq!(armed(&app), Some(DialogPick::SpotInk), "Spot Channel Options takes the ink too");
    click(&mut app, [5.5, 10.5]);
    assert_eq!(swatch(&app, id), [1.0, 1.0, 1.0]);
    cancel(&mut app, id).unwrap();
    assert_eq!(app.session.active().unwrap().doc.channels[0].spot.map(|(ink, _)| ink.to_rgb()), Some([1.0, 0.0, 0.0]), "Cancel discards it");

    app.run("channel.new", json!({})).unwrap();
    let alpha = app.session.active().unwrap().doc.channels.iter().position(|c| c.spot.is_none()).unwrap();
    let id = open(&mut app, &json!(alpha)).unwrap();
    show(&mut app);
    assert_ne!(armed(&app), Some(DialogPick::SpotInk), "Channel Options on an alpha channel is unchanged");
    assert_eq!(shown_tool(&app), Tool::Brush);
    cancel(&mut app, id).unwrap();
}
