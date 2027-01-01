//! #32121: the spot channel dialogs preview live. New Spot Channel makes its channel as soon as it shows, its fields
//! (and the colour under an open Color Picker) change the channel before OK, OK adds one state and Cancel leaves the
//! document as it was. A spot channel's options preview the same way.

use craft::theme::Srgba;
use craft::ui::dialog::DialogId;
use photocraft_color::Color;
use photocraft_engine::channel_cmds::ChannelTarget;
use serde_json::{Value, json};

use super::{open, open_new_spot};
use crate::PhotocraftApp;
use crate::dialogs::testing::{cancel, confirm, show};

/// 16 × 16 with a selection of 8 × 8 at (4, 4), saved.
fn app() -> Box<PhotocraftApp> {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({"width": 16, "height": 16})).unwrap();
    app.run("select.rect", json!({"x": 4, "y": 4, "width": 8, "height": 8})).unwrap();
    let st = app.session.active_mut().unwrap();
    st.saved_revision = st.revision;
    app
}

fn set(app: &mut PhotocraftApp, id: DialogId, field: &str, value: Value) {
    let ctx = app.ctx().clone();
    app.framework.dialogs.set_json_field(&ctx, id, field, value).unwrap();
    show(app);
}

fn history(app: &PhotocraftApp) -> Vec<String> {
    app.session.active().unwrap().history.entries()
}

/// The spot channels: name, ink and solidity.
fn spots(app: &PhotocraftApp) -> Vec<(String, Color, f32)> {
    let doc = &app.session.active().unwrap().doc;
    doc.channels.iter().filter_map(|c| c.spot.map(|(ink, solidity)| (c.name.clone(), ink, solidity))).collect()
}

fn ink_at(app: &PhotocraftApp, channel: usize, x: i32, y: i32) -> f32 {
    app.session.active().unwrap().doc.channels[channel].surface.sample_channel(x, y, 0)
}

#[test]
fn new_spot_channel_shows_its_channel_while_open_and_follows_the_fields() {
    let mut app = app();
    let before = history(&app);
    let id = open_new_spot(&mut app).unwrap();
    show(&mut app);
    assert_eq!(spots(&app), [("Spot Color 1".to_string(), Color::rgb(1.0, 0.0, 0.0), 0.0)], "the channel is there while the dialog is open");
    let st = app.session.active().unwrap();
    assert_eq!(st.channel_view.target, ChannelTarget::Alpha(0), "the new channel is the active one");
    assert!(st.channel_view.alpha_visible.first().copied().unwrap_or(false), "and visible");
    assert!(st.channel_view.color_hidden.iter().all(|hidden| !hidden), "the colour channels stay visible");
    assert_eq!((ink_at(&app, 0, 6, 6), ink_at(&app, 0, 1, 1)), (1.0, 0.0), "the selection shows as full ink");

    set(&mut app, id, "name", json!("Gold"));
    set(&mut app, id, "color", json!([0.0, 0.0, 1.0]));
    set(&mut app, id, "solidity", json!(34.0));
    let (name, ink, solidity) = spots(&app).remove(0);
    assert_eq!((name.as_str(), ink.to_rgb()), ("Gold", [0.0, 0.0, 1.0]), "name and ink change before OK");
    assert!((solidity - 0.34).abs() < 1e-6, "solidity changes before OK: {solidity}");
    assert_eq!(history(&app)[before.len()..], ["New Spot Channel"], "the preview is one state, under the command's name");

    confirm(&mut app, id).unwrap();
    assert_eq!(history(&app)[before.len()..], ["New Spot Channel"], "OK adds one state");
    let (name, ink, solidity) = spots(&app).remove(0);
    assert_eq!((name.as_str(), ink.to_rgb(), spots(&app).len()), ("Gold", [0.0, 0.0, 1.0], 1));
    assert!((solidity - 0.34).abs() < 1e-6);
    let journal: Vec<&str> = app.session.journal.iter().map(|(id, _)| id.as_str()).filter(|id| id.starts_with("channel.")).collect();
    assert_eq!(journal, ["channel.newSpot"], "an Action records the one command OK ran");
    app.session.undo();
    assert!(spots(&app).is_empty(), "one Undo takes the channel away");
}

#[test]
fn cancel_leaves_the_document_as_it_was() {
    let mut app = app();
    // A lone colour channel shown: the preview targets its own channel and shows the colour channels.
    app.run("channel.target", json!({"channel": "red"})).unwrap();
    let st = app.session.active().unwrap();
    let (view, selection, states, journal, revision) =
        (st.channel_view.clone(), st.doc.selection.clone(), history(&app), app.session.journal.len(), st.revision);
    assert!(!st.is_dirty());

    let id = open_new_spot(&mut app).unwrap();
    show(&mut app);
    set(&mut app, id, "name", json!("Gold"));
    assert_eq!(spots(&app).len(), 1);
    cancel(&mut app, id).unwrap();

    let st = app.session.active().unwrap();
    assert!(spots(&app).is_empty(), "the channel is gone");
    assert_eq!(st.channel_view, view, "the active channel and the eyes are as they were");
    assert!(st.doc.selection == selection, "the selection is kept");
    assert_eq!(history(&app), states, "no history state");
    assert!(!st.history.can_redo(), "nothing is left to redo");
    assert_eq!(app.session.journal.len(), journal, "nothing for an Action");
    assert!(!st.is_dirty(), "the document is not marked as changed (revision {revision} → {})", st.revision);
}

#[test]
fn the_colour_under_an_open_picker_shows_and_goes_back() {
    let mut app = app();
    let id = open_new_spot(&mut app).unwrap();
    show(&mut app);
    // What an open Color Picker does to its row (`color_picker_ui::live_preview`).
    let ctx = app.ctx().clone();
    app.framework.dialogs.preview_color(id, "color", Some(Srgba::new(0.0, 1.0, 0.0, 1.0)));
    show(&mut app);
    assert_eq!(spots(&app)[0].1.to_rgb(), [0.0, 1.0, 0.0], "the canvas follows the picker");
    app.framework.dialogs.preview_color(id, "color", None);
    show(&mut app);
    assert_eq!(spots(&app)[0].1.to_rgb(), [1.0, 0.0, 0.0], "the picker's Cancel puts the ink back");
    assert!(app.framework.dialogs.cancel_by_id(&ctx, id));
    crate::dialogs::take_results(&mut app, &ctx);
    assert!(spots(&app).is_empty(), "Escape takes the channel away too");
}

#[test]
fn a_spot_channels_options_preview_and_cancel_puts_them_back() {
    let mut app = app();
    app.run("channel.newSpot", json!({"name": "Ink", "color": "#ff0000", "solidity": 55})).unwrap();
    let before = history(&app);
    let id = open(&mut app, &json!(0)).unwrap();
    show(&mut app);
    assert_eq!(history(&app), before, "showing the options changes nothing");
    set(&mut app, id, "opacity", json!(20.0));
    set(&mut app, id, "name", json!("Pink"));
    let (name, _, solidity) = spots(&app).remove(0);
    assert_eq!(name, "Pink");
    assert!((solidity - 0.2).abs() < 1e-6, "the solidity shows before OK: {solidity}");
    cancel(&mut app, id).unwrap();
    let (name, _, solidity) = spots(&app).remove(0);
    assert_eq!(name, "Ink");
    assert!((solidity - 0.55).abs() < 1e-6, "Cancel puts the solidity back: {solidity}");
    assert_eq!(history(&app), before, "no history state");

    let id = open(&mut app, &json!(0)).unwrap();
    show(&mut app);
    set(&mut app, id, "opacity", json!(20.0));
    confirm(&mut app, id).unwrap();
    assert_eq!(history(&app)[before.len()..], ["Spot Channel Options"], "OK adds one state");
    assert!((spots(&app)[0].2 - 0.2).abs() < 1e-6);
}

#[test]
fn an_alpha_channels_options_preview_nothing() {
    let mut app = app();
    app.run("channel.new", json!({})).unwrap();
    let opacity = app.session.active().unwrap().doc.channels[0].opacity;
    let id = open(&mut app, &json!(0)).unwrap();
    show(&mut app);
    set(&mut app, id, "opacity", json!(10.0));
    assert_eq!(app.session.active().unwrap().doc.channels[0].opacity, opacity, "Channel Options on an alpha channel changes nothing before OK");
    cancel(&mut app, id).unwrap();
}

#[test]
fn unchanged_options_keep_the_channels_own_values() {
    let mut app = app();
    app.run("channel.newSpot", json!({"name": "Ink", "color": "#ff0000", "solidity": 55.4})).unwrap();
    let (before, own) = (history(&app), spots(&app)[0].2);
    assert!((own - 0.554).abs() < 1e-6);
    let id = open(&mut app, &json!(0)).unwrap();
    show(&mut app);
    set(&mut app, id, "name", json!("Pink"));
    assert_eq!(spots(&app)[0].2, own, "a name change leaves the solidity at its full precision, not the 55 % shown");
    set(&mut app, id, "name", json!("Ink"));
    assert_eq!(history(&app), before, "changed back, nothing is left to preview");
    cancel(&mut app, id).unwrap();
    assert_eq!(spots(&app)[0], ("Ink".to_string(), Color::rgb(1.0, 0.0, 0.0), own));
}

#[test]
fn cancel_takes_back_only_the_preview_and_in_its_own_document() {
    // An edit that came in while the dialog was open (automation) stays, in the document and for an Action.
    let mut app = app();
    let id = open_new_spot(&mut app).unwrap();
    show(&mut app);
    app.run("channel.new", json!({"name": "Between"})).unwrap();
    set(&mut app, id, "name", json!("Gold"));
    cancel(&mut app, id).unwrap();
    let doc = &app.session.active().unwrap().doc;
    assert!(doc.channels.iter().any(|c| c.name == "Between"), "the edit in between stays");
    assert!(app.session.journal.iter().any(|(id, _)| id == "channel.new"), "and so does its journal entry");

    // Another document made active while the dialog is open: Cancel takes the channel back from the first one.
    let mut app = self::app();
    let first = app.session.active().unwrap().doc.id;
    let id = open_new_spot(&mut app).unwrap();
    show(&mut app);
    assert_eq!(spots(&app).len(), 1);
    app.run("file.new", json!({"width": 8, "height": 8})).unwrap();
    let second = app.session.active().unwrap().doc.id;
    cancel(&mut app, id).unwrap();
    assert_eq!(app.session.active().unwrap().doc.id, second, "the active document stays active");
    let first = app.session.documents().iter().find(|st| st.doc.id == first).unwrap();
    assert!(first.doc.channels.is_empty(), "the preview is gone from the document it was made in");
}
