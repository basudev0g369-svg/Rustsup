//! Followed channels, listed under the status updates, and their latest posts.

use crate::app::App;
use crate::backend::Command;
use crate::extras;
use crate::theme;
use crate::ui::widgets;

fn open_id() -> egui::Id {
    egui::Id::unique("open-channel")
}

fn asked_id() -> egui::Id {
    egui::Id::unique("channels-asked")
}

/// Loads the followed channels the first time either list is drawn.
fn load_once(app: &App, ui: &mut egui::Ui) {
    if !ui.data(|data| data.get_temp::<bool>(asked_id()).unwrap_or(false)) {
        ui.data_mut(|data| data.insert_temp(asked_id(), true));
        app.backend.send(Command::LoadChannels);
    }
}

/// The folded column: each channel's picture.
pub fn compact(app: &App, ui: &mut egui::Ui) {
    load_once(app, ui);
    let palette = app.palette;
    for channel in extras::channels().iter().flatten() {
        let row = widgets::avatar(ui, &palette, &channel.name, &channel.id, 40.0, None)
            .interact(egui::Sense::click())
            .on_hover_text(&channel.name);
        if row.clicked() {
            open(app, ui, channel);
        }
    }
}

fn open(app: &App, ui: &mut egui::Ui, channel: &extras::Channel) {
    app.backend
        .send(Command::LoadChannelPosts(channel.id.clone()));
    ui.data_mut(|data| data.insert_temp(open_id(), channel.clone()));
    set_open(ui.ctx(), true);
}

pub fn list(app: &mut App, ui: &mut egui::Ui) {
    load_once(app, ui);
    let palette = app.palette;
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        theme::text(ui, "Channels", theme::bold(15.0), palette.text);
        if ui.small_button("Refresh").clicked() {
            app.backend.send(Command::LoadChannels);
        }
    });
    let channels = extras::channels();
    if channels.is_none() {
        ui.label("    Loading followed channels…");
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(400));
    }
    for channel in channels.iter().flatten() {
        // The same height, picture and text places as a row in Chats.
        let (rect, row) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 72.0), egui::Sense::click());
        if row.hovered() {
            ui.painter()
                .rect_filled(rect, 10.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let picture = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 38.0, rect.center().y),
            egui::vec2(49.0, 49.0),
        );
        let mut place = ui.new_child(egui::UiBuilder::new().max_rect(picture));
        widgets::avatar(&mut place, &palette, &channel.name, &channel.id, 49.0, None);
        let words = egui::Rect::from_min_max(
            egui::pos2(picture.right() + 14.0, rect.top() + 14.0),
            egui::pos2(rect.right() - 12.0, rect.bottom() - 10.0),
        );
        let mut place = ui.new_child(egui::UiBuilder::new().max_rect(words));
        for (text, font, color) in [
            (channel.name.as_str(), theme::semibold(15.0), palette.text),
            ("Channel", theme::regular(13.0), palette.secondary),
        ] {
            place.add(
                egui::Label::new(egui::RichText::new(text).font(font).color(color))
                    .truncate()
                    .selectable(false),
            );
        }
        if row.clicked() {
            open(app, ui, channel);
        }
    }
}

fn shown_id() -> egui::Id {
    egui::Id::unique("channels-page")
}

pub fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(shown_id()).unwrap_or(false))
}

pub fn set_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|data| data.insert_temp(shown_id(), open));
}

/// The Channels tab: the followed channels, and the chosen one's posts.
pub fn page(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    egui::Panel::left("channel-list")
        .resizable(false)
        .exact_size(app.settings.sidebar_width)
        .show_separator_line(false)
        .frame(super::panel_style(app).panel_frame(palette.sidebar()))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| list(app, ui));
        });
    let selected = ui.data(|data| data.get_temp::<extras::Channel>(open_id()));
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(palette.window))
        .show(ui, |ui| {
            let mut look = app.wallpaper();
            look.style = app.settings.style;
            crate::wallpaper::paint_rect(ui, ui.max_rect(), &look);
            let Some(channel) = selected else {
                ui.centered_and_justified(|ui| ui.label("Choose a channel"));
                return;
            };
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                widgets::avatar(ui, &palette, &channel.name, &channel.id, 40.0, None);
                theme::text(ui, &channel.name, theme::semibold(16.0), palette.text);
            });
            ui.add_space(8.0);
            let posts = extras::posts(&channel.id);
            if posts.is_none() {
                ui.label("    Loading posts…");
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(400));
            }
            egui::ScrollArea::vertical()
                .id_salt(&channel.id)
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for post in posts.iter().flatten() {
                        bubble(ui, &palette, &channel.id, post);
                        ui.add_space(6.0);
                    }
                });
        });
}

/// A post as an incoming message is drawn.
fn bubble(ui: &mut egui::Ui, palette: &theme::Palette, channel: &str, post: &extras::Post) {
    ui.horizontal(|ui| {
        ui.add_space(20.0);
        egui::Frame::new()
            .fill(palette.bubble_in)
            .corner_radius(12)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    let width = (ui.available_width() - 40.0).clamp(160.0, 360.0);
                    ui.set_width(width);
                    if let Some(bytes) = &post.picture {
                        let uri = format!("bytes://channel-{channel}-{}", post.id);
                        ui.ctx().include_bytes(uri.clone(), bytes.to_vec());
                        ui.add(egui::Image::new(uri).fit_to_exact_size(egui::vec2(width, width)));
                    }
                    ui.add(egui::Label::new(&post.text).wrap());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        theme::text(
                            ui,
                            &crate::util::clock(post.at),
                            theme::regular(11.0),
                            palette.secondary,
                        );
                    });
                });
            });
    });
}
