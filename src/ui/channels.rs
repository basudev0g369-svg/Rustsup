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
        let row = ui
            .horizontal(|ui| {
                ui.add_space(14.0);
                widgets::avatar(ui, &palette, &channel.name, &channel.id, 40.0, None);
                ui.add(egui::Label::new(&channel.name).truncate().selectable(false));
                ui.add_space(ui.available_width());
            })
            .response
            .interact(egui::Sense::click());
        if row.clicked() {
            app.backend
                .send(Command::LoadChannelPosts(channel.id.clone()));
            ui.data_mut(|data| data.insert_temp(open_id(), channel.clone()));
        }
    }
}

pub fn show_posts(ctx: &egui::Context) {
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
                            .fill(ui.visuals().faint_bg_color)
                            .corner_radius(14)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(post);
                            });
                    }
                });
        });
    if !open {
        ctx.data_mut(|data| data.remove::<extras::Channel>(open_id()));
    }
}
