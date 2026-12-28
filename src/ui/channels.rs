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

pub fn list(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if !ui.data(|data| data.get_temp::<bool>(asked_id()).unwrap_or(false)) {
        ui.data_mut(|data| data.insert_temp(asked_id(), true));
        app.backend.send(Command::LoadChannels);
    }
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
            app.backend
                .send(Command::LoadChannelPosts(channel.id.clone()));
            ui.data_mut(|data| data.insert_temp(open_id(), channel.clone()));
        }
    }
}

pub fn show_posts(app: &App, ctx: &egui::Context) {
    let app_palette = app.palette;
    let Some(channel) = ctx.data(|data| data.get_temp::<extras::Channel>(open_id())) else {
        return;
    };
    let mut open = true;
    egui::Window::new(&channel.name)
        .id(egui::Id::unique("channel-posts"))
        .open(&mut open)
        .collapsible(false)
        .default_size(egui::vec2(440.0, 500.0))
        .show(ctx, |ui| {
            let posts = extras::posts(&channel.id);
            if posts.is_none() {
                ui.label("Loading posts…");
                ctx.request_repaint_after(std::time::Duration::from_millis(400));
            }
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for post in posts.iter().flatten() {
                        egui::Frame::new()
                            .fill(app_palette.bubble_in)
                            .corner_radius(10)
                            .inner_margin(10)
                            .show(ui, |ui| {
                                ui.set_max_width(360.0);
                                ui.label(post);
                            });
                    }
                });
        });
    if !open {
        ctx.data_mut(|data| data.remove::<extras::Channel>(open_id()));
    }
}
