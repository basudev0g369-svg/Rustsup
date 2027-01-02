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
        let row = widgets::avatar(
            ui,
            &palette,
            &channel.name,
            &channel.id,
            40.0,
            channel.picture.as_deref(),
        )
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
        let first = ui.painter().add(egui::Shape::Noop);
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
        widgets::avatar(
            &mut place,
            &palette,
            &channel.name,
            &channel.id,
            49.0,
            channel.picture.as_deref(),
        );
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
        widgets::swelling_since(ui, egui::Id::unique(("swell", &channel.id)), first, rect);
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
            let fresh = selected.map(|chosen| {
                extras::channels()
                    .into_iter()
                    .flatten()
                    .find(|channel| channel.id == chosen.id)
                    .unwrap_or(chosen)
            });
            let Some(channel) = fresh else {
                ui.centered_and_justified(|ui| ui.label("Choose a channel"));
                return;
            };
            // The same glass bar a chat has at its top.
            let pane = ui.painter().add(egui::Shape::Noop);
            let header = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        widgets::avatar(
                            ui,
                            &palette,
                            &channel.name,
                            &channel.id,
                            40.0,
                            channel.picture.as_deref(),
                        );
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            theme::text(ui, &channel.name, theme::semibold(15.0), palette.text);
                            theme::text(ui, "Channel", theme::regular(12.0), palette.secondary);
                        });
                    });
                })
                .response
                .rect;
            let glass = crate::style::glass(ui.ctx(), header, 0.0, palette.panel);
            ui.painter().set(
                pane,
                glass.unwrap_or_else(|| egui::Shape::rect_filled(header, 0.0, palette.panel)),
            );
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
                        bubble(app, ui, &palette, &channel.id, post);
                        ui.add_space(6.0);
                    }
                });
        });
}

const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// 1600 as "1.6K".
fn short(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_999 => format!("{:.1}K", count as f64 / 1e3).replace(".0K", "K"),
        _ => format!("{:.1}M", count as f64 / 1e6).replace(".0M", "M"),
    }
}

/// The four most used reactions and the total, as one pill. It opens all of
/// them as larger pills to add your own.
fn reaction_summary(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    channel: &str,
    post: &extras::Post,
    react: &dyn Fn(&str),
) {
    let mut all = post.reactions.clone();
    all.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let total: u64 = all.iter().map(|(_, count)| count).sum();
    let mut label: String = all.iter().take(4).map(|(code, _)| code.as_str()).collect();
    if total > 0 {
        label = format!("{label}  {}", short(total));
    } else {
        label = "☺+".to_owned();
    }
    let id = egui::Id::unique(("reactions", channel, post.id));
    let button = ui.add(
        egui::Button::new(label)
            .corner_radius(14)
            .fill(palette.bubble_in),
    );
    egui::Popup::menu(&button).id(id).show(|ui| {
        ui.set_width(300.0);
        if total > 0 {
            theme::text(
                ui,
                &format!("{total} reactions"),
                theme::semibold(15.0),
                palette.text,
            );
            ui.add_space(6.0);
        }
        egui::ScrollArea::vertical()
            .max_height(220.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    let unused = REACTIONS
                        .iter()
                        .filter(|code| !all.iter().any(|(used, _)| used == *code))
                        .map(|code| ((*code).to_owned(), 0));
                    for (code, count) in all.iter().cloned().chain(unused) {
                        let text = if count == 0 {
                            code.clone()
                        } else {
                            format!("{code} {}", short(count))
                        };
                        let pill = egui::Button::new(text)
                            .corner_radius(18)
                            .min_size(egui::vec2(90.0, 36.0));
                        if ui.add(pill).clicked() {
                            react(&code);
                            ui.close();
                        }
                    }
                });
            });
    });
}

/// A post as an incoming message is drawn, with its reactions under it.
fn bubble(
    app: &App,
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    channel: &str,
    post: &extras::Post,
) {
    let react = |reaction: &str| {
        app.backend.send(Command::ReactChannel {
            channel: channel.to_owned(),
            post: post.id,
            reaction: reaction.to_owned(),
        });
    };
    ui.horizontal(|ui| {
        ui.add_space(20.0);
        ui.vertical(|ui| {
            egui::Frame::new()
                .fill(palette.bubble_in)
                .corner_radius(12)
                .inner_margin(6)
                .show(ui, |ui| {
                    let width = (ui.available_width() - 80.0).clamp(160.0, 380.0);
                    ui.set_width(width);
                    if let Some(bytes) = &post.picture {
                        // A new address when the full picture replaces the preview.
                        let uri = format!("bytes://channel-{channel}-{}-{}", post.id, post.full);
                        ui.ctx().include_bytes(uri.clone(), bytes.to_vec());
                        let picture = ui.add(
                            egui::Image::new(uri)
                                .max_size(egui::vec2(width, 480.0))
                                .fit_to_original_size(f32::INFINITY)
                                .corner_radius(10)
                                .sense(egui::Sense::click()),
                        );
                        if let Some(video) = &post.video {
                            ui.painter().circle_filled(
                                picture.rect.center(),
                                22.0,
                                egui::Color32::from_black_alpha(150),
                            );
                            theme::paint_icon(
                                ui,
                                theme::Icon::Play,
                                egui::Rect::from_center_size(
                                    picture.rect.center(),
                                    egui::Vec2::splat(22.0),
                                ),
                                22.0,
                                egui::Color32::WHITE,
                            );
                            if picture.clicked() {
                                app.backend.send(Command::OpenChannelVideo(video.to_vec()));
                            }
                        }
                    }
                    if !post.text.is_empty() {
                        ui.add(egui::Label::new(&post.text).wrap());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        theme::text(
                            ui,
                            &crate::util::clock(post.at),
                            theme::regular(11.0),
                            palette.secondary,
                        );
                    });
                });
            reaction_summary(ui, palette, channel, post, &react);
        });
    });
}
