//! The Customize window: every look option beside a live preview of it.

use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use crate::app::App;
use crate::model::{Action, Page};
use crate::style::{Ambient, EmojiStyle, PanelEffect, SendMotion, Style};
use crate::theme;

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Background,
    Panels,
    Chat,
    Motion,
    Emoji,
    Calls,
}

fn open_id() -> egui::Id {
    egui::Id::unique("customize-studio-open")
}

pub fn open(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(open_id(), true));
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !ctx.data(|data| data.get_temp::<bool>(open_id()).unwrap_or(false)) {
        return;
    }
    let mut open = true;
    let screen = ctx.content_rect();
    let width = (screen.width() - 40.0).min(560.0);
    egui::Window::new("Customize")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(width)
        .default_height((screen.height() - 90.0).min(640.0))
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(ui.available_width().min(width));
            preview(app, ui, 230.0);
            ui.add_space(8.0);
            let tab_id = egui::Id::unique("customize-studio-tab");
            let mut tab = ui.data(|data| data.get_temp::<Tab>(tab_id).unwrap_or_default());
            chips(
                ui,
                &mut tab,
                &[
                    (Tab::Background, "Background"),
                    (Tab::Panels, "Side panels"),
                    (Tab::Chat, "Messages"),
                    (Tab::Motion, "Motion"),
                    (Tab::Emoji, "Emoji"),
                    (Tab::Calls, "Calls"),
                ],
            );
            ui.data_mut(|data| data.insert_temp(tab_id, tab));
            ui.separator();
            let before = app.settings.style;
            egui::ScrollArea::vertical()
                .max_height((screen.height() - 450.0).clamp(120.0, 300.0))
                .min_scrolled_height((screen.height() - 450.0).clamp(120.0, 300.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.spacing_mut().slider_width = (width - 230.0).max(120.0);
                    controls(app, ui, tab);
                });
            if before != app.settings.style {
                app.actions.push(Action::SettingsChanged);
            }
        });
    if !open || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        ctx.data_mut(|data| data.insert_temp(open_id(), false));
    }
}

/// Rounded pills, one of them chosen.
fn chips<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, choices: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding = vec2(14.0, 7.0);
        for (choice, label) in choices {
            if ui.selectable_label(*value == *choice, *label).clicked() {
                *value = *choice;
            }
        }
    });
}

fn slider(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.add(egui::Slider::new(value, range).text(label));
}

fn color(ui: &mut egui::Ui, label: &str, value: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        ui.color_edit_button_srgb(value);
        ui.label(label);
    });
}

/// A small picture of the call screen with the current glass.
fn call_preview(app: &mut App, ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let glassy = app.settings.style.panel_effect != PanelEffect::Tinted;
    if glassy {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        crate::wallpaper::paint_rect(&child, rect, &app.wallpaper());
    }
    let card = rect.shrink2(vec2(rect.width() * 0.2, 8.0));
    let fill = Color32::from_rgb(17, 18, 20);
    painter.rect_filled(
        card,
        20.0,
        fill.gamma_multiply(if glassy { 0.75 } else { 1.0 }),
    );
    painter.rect_stroke(
        card,
        20.0,
        Stroke::new(1.0, Color32::from_white_alpha(60)),
        StrokeKind::Inside,
    );
    let face = pos2(card.center().x, card.top() + 44.0);
    painter.circle_filled(face, 24.0, app.palette.sender(0.55));
    painter.circle_stroke(face, 27.0, Stroke::new(2.5, Color32::from_rgb(35, 165, 90)));
    painter.text(
        face + vec2(0.0, 40.0),
        Align2::CENTER_CENTER,
        "Mira · 0:42",
        theme::semibold(13.0),
        Color32::WHITE,
    );
    for (index, red) in [(-1.0, false), (0.0, false), (1.0, true)] {
        let at = pos2(card.center().x + index * 44.0, card.bottom() - 24.0);
        let color = if red {
            Color32::from_rgb(218, 55, 60)
        } else {
            Color32::from_gray(49)
        };
        painter.circle_filled(at, 15.0, color);
    }
}

fn call_controls(app: &mut App, ui: &mut egui::Ui) {
    use crate::call_tones::Ring;
    call_preview(app, ui);
    ui.label("Ringtone (your own files are under Settings → Notifications)");
    chips(
        ui,
        &mut app.settings.style.ring,
        &[
            (Ring::Classic, "Classic"),
            (Ring::Bubbly, "Bubbly"),
            (Ring::Marimba, "Marimba"),
            (Ring::Pulse, "Pulse"),
        ],
    );
    ui.horizontal(|ui| {
        if ui.button("▶ Try it").clicked() {
            crate::call_tones::stop_sounds();
            crate::call_tones::choose(app.settings.style.ring, &app.settings.call_sounds);
            crate::call_tones::sound("incoming");
        }
        if ui.button("Stop").clicked() {
            crate::call_tones::stop_sounds();
        }
    });
    ui.checkbox(
        &mut app.settings.style.mute_sounds,
        "Mute and unmute sounds",
    );
    let id = egui::Id::unique("recording-mute-key");
    let mut recording = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false));
    ui.horizontal(|ui| {
        ui.label("Mute keybind");
        let label = if recording {
            "Press the keys…".to_owned()
        } else {
            app.settings.style.mute_key.label()
        };
        if ui.button(label).clicked() {
            recording = true;
        }
        if ui.button("Clear").clicked() {
            app.settings.style.mute_key.key = 0;
            recording = false;
        }
    });
    if recording && let Some(bind) = crate::hotkey::Bind::pressed(ui.ctx()) {
        app.settings.style.mute_key = bind;
        recording = false;
    }
    ui.data_mut(|data| data.insert_temp(id, recording));
    ui.checkbox(
        &mut app.settings.style.mini_call,
        "Closing during a call leaves a small call window",
    );
}

fn controls(app: &mut App, ui: &mut egui::Ui, tab: Tab) {
    if tab == Tab::Calls {
        call_controls(app, ui);
        return;
    }
    let wallpaper = &mut app.actions;
    let style = &mut app.settings.style;
    match tab {
        Tab::Background => {
            if ui.button("Choose wallpaper picture…").clicked() {
                wallpaper.push(Action::Open(Page::Wallpaper));
                open_later(ui.ctx());
            }
            slider(ui, "Picture opacity", &mut style.image_opacity, 0.0..=1.0);
            slider(ui, "Dimming", &mut style.dim, 0.0..=1.0);
            slider(
                ui,
                "Glass overlay opacity",
                &mut style.panel_opacity,
                0.0..=1.0,
            );
            ui.checkbox(
                &mut style.picture_colors,
                "Take button colours from the picture",
            );
            ui.checkbox(&mut style.gradient, "Gradient");
            if style.gradient {
                color(ui, "Start colour", &mut style.gradient_from);
                color(ui, "End colour", &mut style.gradient_to);
                slider(ui, "Angle", &mut style.gradient_angle, 0.0..=360.0);
            }
        }
        Tab::Panels => {
            ui.checkbox(&mut style.behind_sidebar, "Background behind side panels");
            chips(
                ui,
                &mut style.panel_effect,
                &[
                    (PanelEffect::Tinted, "Tinted"),
                    (PanelEffect::Frosted, "Frosted glass"),
                    (PanelEffect::Liquid, "Liquid glass"),
                ],
            );
            slider(
                ui,
                "Glass overlay opacity",
                &mut style.panel_opacity,
                0.0..=1.0,
            );
        }
        Tab::Chat => {
            let mut radius = f32::from(style.corner_radius);
            slider(ui, "Bubble roundness", &mut radius, 4.0..=24.0);
            style.corner_radius = radius.round() as u8;
            let mut border = f32::from(style.media_border);
            slider(ui, "Photo frame (0 = usual)", &mut border, 0.0..=10.0);
            style.media_border = border.round() as u8;
            slider(ui, "Bubble opacity", &mut style.bubble_opacity, 0.2..=1.0);
            ui.label("Clock");
            chips(
                ui,
                &mut style.clock,
                &[
                    (crate::style::Clock::Twelve, "12 hour"),
                    (crate::style::Clock::TwentyFour, "24 hour"),
                    (crate::style::Clock::System, "Windows"),
                ],
            );
            ui.checkbox(&mut style.large_link_banners, "Large link pictures");
            ui.checkbox(
                &mut style.sharp_links,
                "Sharper link pictures (asks the linked website)",
            );
            ui.checkbox(&mut style.tail_every, "Tail on every message I send");
            ui.checkbox(&mut style.sticker_outline, "Outline around stickers");
            ui.checkbox(&mut style.name_glow, "Glowing names in groups");
            if style.name_glow {
                slider(ui, "Glow strength", &mut style.glow_strength, 0.0..=1.0);
                ui.checkbox(&mut style.glow_pulse, "Pulse");
                ui.checkbox(&mut style.glow_custom, "Own glow colour");
                if style.glow_custom {
                    color(ui, "Glow colour", &mut style.glow_color);
                }
            }
        }
        Tab::Motion => {
            ui.label("Background animation");
            chips(
                ui,
                &mut style.ambient,
                &[
                    (Ambient::None, "Still"),
                    (Ambient::Drift, "Drift"),
                    (Ambient::Bubbles, "Bubbles"),
                    (Ambient::Snow, "Snow"),
                    (Ambient::Stars, "Stars"),
                ],
            );
            slider(ui, "Speed", &mut style.ambient_speed, 0.1..=4.0);
            ui.label("Sending a message");
            chips(
                ui,
                &mut style.send_motion,
                &[
                    (SendMotion::None, "None"),
                    (SendMotion::Slide, "Slide"),
                    (SendMotion::Pop, "Pop"),
                    (SendMotion::Swoosh, "Swoosh"),
                ],
            );
            slider(ui, "Seconds", &mut style.send_seconds, 0.08..=1.0);
        }
        Tab::Calls => {}
        Tab::Emoji => {
            chips(
                ui,
                &mut style.emoji,
                &[
                    (EmojiStyle::System, "Windows"),
                    (EmojiStyle::Discord, "Discord"),
                    (EmojiStyle::ThreeD, "3D"),
                ],
            );
            ui.label("Close Rustsup fully and open it again to change emoji.");
        }
    }
    ui.add_space(6.0);
    if ui.button("Reset everything").clicked() {
        *style = Style::default();
    }
}

/// The wallpaper page is behind this window, so close it.
fn open_later(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(open_id(), false));
}

/// A small chat window drawn with the current options.
pub fn preview(app: &mut App, ui: &mut egui::Ui, height: f32) {
    let style = app.settings.style;
    let palette = app.palette;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect);
    let look = app.wallpaper();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    crate::wallpaper::paint_rect(&child, rect, &look);

    let side = Rect::from_min_size(rect.min, vec2(rect.width() * 0.3, rect.height()));
    let (side, side_radius) = if style.panel_effect == PanelEffect::Liquid {
        (side.shrink(6.0), 16)
    } else {
        (side, 0)
    };
    if style.behind_sidebar && style.panel_effect != PanelEffect::Tinted {
        if let Some(path) = &app.account().settings.wallpaper_image {
            crate::wallpaper::paint_blurred(
                ui.ctx(),
                &painter.with_clip_rect(side),
                rect,
                path,
                style.image_opacity,
            );
        }
    }
    painter.rect_filled(side, side_radius, style.panel_fill(palette.sidebar()));
    if style.panel_effect == PanelEffect::Liquid {
        painter.rect_stroke(
            side,
            side_radius,
            Stroke::new(1.0, Color32::from_white_alpha(70)),
            StrokeKind::Inside,
        );
    }
    for (index, name) in ["Mira", "Family", "Jonas"].iter().enumerate() {
        let y = side.top() + 28.0 + index as f32 * 42.0;
        painter.circle_filled(
            pos2(side.left() + 24.0, y),
            13.0,
            palette.sender(index as f32 * 0.31),
        );
        painter.text(
            pos2(side.left() + 46.0, y),
            Align2::LEFT_CENTER,
            *name,
            theme::semibold(12.5),
            palette.text,
        );
    }

    let left = rect.left() + rect.width() * 0.3 + 14.0;
    let radius = CornerRadius::same(style.corner_radius.min(24));
    let incoming = Rect::from_min_size(pos2(left, rect.top() + 14.0), vec2(190.0, 56.0));
    painter.rect_filled(incoming, radius, style.bubble_fill(palette.bubble_in));
    let name_at = incoming.min + vec2(12.0, 8.0);
    let name_color = palette.sender(0.62);
    if style.name_glow {
        painter.add(style.glow(ui, "Mira", theme::semibold(13.0), name_color, name_at));
    }
    painter.text(
        name_at,
        Align2::LEFT_TOP,
        "Mira",
        theme::semibold(13.0),
        name_color,
    );
    painter.text(
        incoming.min + vec2(12.0, 30.0),
        Align2::LEFT_TOP,
        "Looks good!",
        theme::regular(13.5),
        palette.text,
    );

    let border = f32::from(style.media_border);
    let media = Rect::from_min_size(
        pos2(left, incoming.bottom() + 10.0),
        vec2(110.0 + border * 2.0, 70.0 + border * 2.0),
    );
    painter.rect_filled(media, radius, style.bubble_fill(palette.bubble_in));
    let video = media.shrink(border);
    let inner_radius = CornerRadius::same(style.corner_radius.saturating_sub(style.media_border));
    painter.rect_filled(video, inner_radius, Color32::from_rgb(70, 110, 160));
    painter.circle_filled(video.center(), 14.0, Color32::from_black_alpha(130));
    painter.add(egui::Shape::convex_polygon(
        vec![
            video.center() + vec2(-4.0, -7.0),
            video.center() + vec2(8.0, 0.0),
            video.center() + vec2(-4.0, 7.0),
        ],
        Color32::WHITE,
        Stroke::NONE,
    ));

    // Sends itself again every few seconds, so the motion can be judged.
    let home = Rect::from_min_size(
        pos2(rect.right() - 184.0, rect.bottom() - 52.0),
        vec2(170.0, 38.0),
    );
    let age = (ui.input(|input| input.time) % 2.5) as f32;
    let shown = style
        .send_transform(age, home)
        .map_or(home, |transform| transform * home);
    painter.rect_filled(shown, radius, style.bubble_fill(palette.bubble_out));
    // The tail at the top right corner.
    painter.add(egui::Shape::convex_polygon(
        vec![
            shown.right_top() + vec2(-14.0, 0.0),
            shown.right_top() + vec2(9.0, 0.0),
            shown.right_top() + vec2(0.0, 13.0),
        ],
        style.bubble_fill(palette.bubble_out),
        Stroke::NONE,
    ));
    painter.text(
        shown.center(),
        Align2::CENTER_CENTER,
        "On my way ✓✓",
        theme::regular(13.0 * shown.width() / home.width()),
        palette.text,
    );
    if style.send_motion != SendMotion::None && ui.input(|input| input.focused) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
}
