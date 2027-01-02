//! The fork's look options: background, translucent panels, glowing sender
//! names and the animation of a message being sent.

use egui::{Color32, Mesh, Rect, Shape, pos2, vec2};
use serde::{Deserialize, Serialize};

/// What moves over the chat background.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ambient {
    #[default]
    None,
    /// The gradient slowly turns.
    Drift,
    Bubbles,
    Snow,
    Stars,
}

/// How your own new message arrives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SendMotion {
    None,
    #[default]
    Slide,
    Pop,
    Swoosh,
}

/// What the side panels are made of when the background runs behind them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelEffect {
    Tinted,
    /// A blurred copy of the background.
    #[default]
    Frosted,
    /// Blurred, floating, rounded and edged with light.
    Liquid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmojiStyle {
    #[default]
    System,
    /// Twemoji, the set Discord shows.
    Discord,
    /// Microsoft's Fluent 3D.
    ThreeD,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Clock {
    #[default]
    Twelve,
    TwentyFour,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    /// Which defaults these options were saved against.
    #[serde(default)]
    pub version: u8,
    pub clock: Clock,
    /// Accent colours taken from the wallpaper picture.
    pub picture_colors: bool,
    pub ring: crate::call_tones::Ring,
    pub mute_sounds: bool,
    pub mute_key: crate::hotkey::Bind,
    /// Closing the window during a call leaves a small call window.
    pub mini_call: bool,
    pub gradient: bool,
    pub gradient_from: [u8; 3],
    pub gradient_to: [u8; 3],
    /// Degrees; 0 runs left to right, 90 top to bottom.
    pub gradient_angle: f32,
    pub image_opacity: f32,
    /// How much black lies over the background, for readable text.
    pub dim: f32,
    pub ambient: Ambient,
    pub ambient_speed: f32,
    /// One background across the chat list, rail and conversation.
    pub behind_sidebar: bool,
    pub panel_opacity: f32,
    pub bubble_opacity: f32,
    pub name_glow: bool,
    pub glow_strength: f32,
    /// The sender's own colour unless `glow_custom`.
    pub glow_custom: bool,
    pub glow_color: [u8; 3],
    pub glow_pulse: bool,
    pub send_motion: SendMotion,
    pub send_seconds: f32,
    pub panel_effect: PanelEffect,
    pub corner_radius: u8,
    /// The frame around a picture or video, in points.
    pub media_border: u8,
    pub large_link_banners: bool,
    /// A tail on every message you send, not only the first of a run.
    pub tail_every: bool,
    pub sticker_outline: bool,
    /// Fetches sharper link pictures from the linked website.
    pub sharp_links: bool,
    /// Read once at startup.
    pub emoji: EmojiStyle,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            gradient: false,
            gradient_from: [32, 24, 72],
            gradient_to: [16, 92, 110],
            gradient_angle: 60.0,
            image_opacity: 1.0,
            dim: 0.0,
            ambient: Ambient::None,
            ambient_speed: 1.0,
            behind_sidebar: true,
            panel_opacity: 0.8,
            bubble_opacity: 1.0,
            name_glow: false,
            glow_strength: 0.6,
            glow_custom: false,
            glow_color: [190, 120, 255],
            glow_pulse: false,
            send_motion: SendMotion::Slide,
            send_seconds: 0.22,
            panel_effect: PanelEffect::Frosted,
            corner_radius: 10,
            media_border: 0,
            large_link_banners: true,
            version: VERSION,
            clock: Clock::Twelve,
            picture_colors: true,
            ring: Default::default(),
            mute_sounds: true,
            mute_key: Default::default(),
            mini_call: true,
            tail_every: false,
            sticker_outline: false,
            sharp_links: true,
            emoji: EmojiStyle::System,
        }
    }
}

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Raised when the default look changes enough to replace saved choices.
const VERSION: u8 = 2;

impl Style {
    /// Returns an earlier build's saved look to the usual WhatsApp one,
    /// keeping the choices that are not decoration.
    pub fn upgrade(&mut self) {
        if self.version < VERSION {
            *self = Self {
                clock: self.clock,
                emoji: self.emoji,
                dim: self.dim,
                image_opacity: self.image_opacity,
                ..Self::default()
            };
        }
    }

    /// A side panel's fill, see-through when the background runs behind it.
    pub fn panel_fill(&self, color: Color32) -> Color32 {
        if self.behind_sidebar {
            color.gamma_multiply(unit(self.panel_opacity))
        } else {
            color
        }
    }

    /// The frame of a floating panel, for the liquid effect.
    pub fn panel_frame(&self, color: Color32) -> egui::Frame {
        let frame = egui::Frame::new().fill(self.panel_fill(color));
        if self.behind_sidebar && self.panel_effect == PanelEffect::Liquid {
            frame
                .outer_margin(6)
                .corner_radius(20)
                .stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(55)))
        } else {
            frame
        }
    }

    pub fn bubble_fill(&self, color: Color32) -> Color32 {
        color.gamma_multiply(unit(self.bubble_opacity).max(0.2))
    }

    /// A time for moving effects, asking for the next frame while the
    /// window has focus. Held still otherwise, to leave the processor idle.
    fn clock(&self, ctx: &egui::Context) -> f32 {
        if ctx.input(|input| input.focused) {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        (ctx.input(|input| input.time) % 3600.0) as f32 * self.ambient_speed.clamp(0.1, 4.0)
    }

    pub fn paint_gradient(&self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect) {
        let mut degrees = self.gradient_angle;
        if self.ambient == Ambient::Drift {
            degrees += self.clock(ctx) * 12.0;
        }
        let (sin, cos) = degrees.to_radians().sin_cos();
        let direction = vec2(cos, sin);
        let reach = (rect.width() * cos.abs() + rect.height() * sin.abs()).max(1.0);
        let (from, to) = (rgb(self.gradient_from), rgb(self.gradient_to));
        let mut mesh = Mesh::default();
        for corner in [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ] {
            let t = (corner - rect.center()).dot(direction) / reach + 0.5;
            mesh.colored_vertex(corner, from.lerp_to_gamma(to, t.clamp(0.0, 1.0)));
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(Shape::mesh(mesh));
    }

    /// Dimming and particles, over the colour, gradient or image.
    pub fn paint_over(&self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect) {
        if self.dim > 0.0 {
            painter.rect_filled(
                rect,
                0.0,
                Color32::from_black_alpha((unit(self.dim) * 220.0) as u8),
            );
        }
        if matches!(self.ambient, Ambient::None | Ambient::Drift) {
            return;
        }
        let time = self.clock(ctx);
        // A fixed scatter: the same particle keeps its place between frames.
        let scatter = |index: u32, salt: u32| {
            let mixed = index
                .wrapping_mul(2_654_435_761)
                .wrapping_add(salt.wrapping_mul(40_503));
            ((mixed >> 8) % 1000) as f32 / 1000.0
        };
        for index in 0..40u32 {
            let (a, b, c) = (scatter(index, 1), scatter(index, 7), scatter(index, 13));
            let travel = time * (0.02 + c * 0.04);
            let x = rect.left() + a * rect.width();
            match self.ambient {
                Ambient::Bubbles => {
                    let y = rect.bottom() - (b + travel).fract() * rect.height();
                    painter.circle_filled(
                        pos2(x + (time + a * 9.0).sin() * 8.0, y),
                        3.0 + c * 14.0,
                        Color32::from_white_alpha(14 + (c * 18.0) as u8),
                    );
                }
                Ambient::Snow => {
                    let y = rect.top() + (b + travel).fract() * rect.height();
                    painter.circle_filled(
                        pos2(x + (time * 0.7 + b * 9.0).sin() * 14.0, y),
                        1.0 + c * 2.5,
                        Color32::from_white_alpha(150),
                    );
                }
                Ambient::Stars => {
                    let glint = (time * (0.6 + c) + a * 20.0).sin() * 0.5 + 0.5;
                    painter.circle_filled(
                        pos2(x, rect.top() + b * rect.height()),
                        0.8 + c * 1.6,
                        Color32::from_white_alpha((glint * 190.0) as u8),
                    );
                }
                Ambient::None | Ambient::Drift => {}
            }
        }
    }

    /// A soft halo in the shape of a name, to be drawn under the name itself.
    pub fn glow(
        &self,
        ui: &egui::Ui,
        name: &str,
        font: egui::FontId,
        sender: Color32,
        at: egui::Pos2,
    ) -> Shape {
        let mut strength = unit(self.glow_strength);
        if self.glow_pulse {
            strength *= 0.65 + 0.35 * (self.clock(ui.ctx()) * 2.5).sin();
        }
        let color = if self.glow_custom {
            rgb(self.glow_color)
        } else {
            sender
        };
        let galley = ui
            .painter()
            .layout_no_wrap(name.to_owned(), font, Color32::WHITE);
        let mut halo = Vec::with_capacity(24);
        for (radius, alpha) in [(1.0_f32, 0.22), (2.2, 0.11), (3.8, 0.055)] {
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                let offset = vec2(angle.cos(), angle.sin()) * radius;
                let mut shape = egui::epaint::TextShape::new(at + offset, galley.clone(), color);
                shape.override_text_color = Some(color.gamma_multiply(alpha * strength));
                halo.push(Shape::Text(shape));
            }
        }
        Shape::Vec(halo)
    }

    /// Where a message of yours is, `age` seconds after it first showed.
    pub fn send_transform(&self, age: f32, bubble: Rect) -> Option<egui::emath::TSTransform> {
        let duration = self.send_seconds.clamp(0.08, 1.0);
        if self.send_motion == SendMotion::None || age >= duration {
            return None;
        }
        let t = (age / duration).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let transform = match self.send_motion {
            SendMotion::Slide => {
                egui::emath::TSTransform::from_translation(vec2(0.0, (1.0 - ease) * 28.0))
            }
            SendMotion::Swoosh => egui::emath::TSTransform::from_translation(vec2(
                (1.0 - ease) * 80.0,
                (1.0 - ease) * 10.0,
            )),
            SendMotion::Pop => {
                // Overshoots a little, growing from the bottom right corner.
                let back = 1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2);
                let scale = 0.7 + 0.3 * back;
                let anchor = bubble.right_bottom().to_vec2();
                egui::emath::TSTransform::new(anchor * (1.0 - scale), scale)
            }
            SendMotion::None => return None,
        };
        Some(transform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_send_leaves_the_message_in_place() {
        let style = Style::default();
        let bubble = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 40.0));
        assert!(style.send_transform(0.0, bubble).is_some());
        assert!(style.send_transform(5.0, bubble).is_none());
    }

    #[test]
    fn older_settings_take_the_defaults() {
        let mut style: Style = serde_json::from_str("{}").unwrap();
        style.upgrade();
        assert_eq!(style, Style::default());
    }
}

/// What this frame's glass surfaces are cut from. Unset while the background
/// does not run behind the window, so every surface stays solid.
#[derive(Clone, Copy)]
pub struct Scene {
    /// The blurred wallpaper with its size, once it has loaded.
    pub picture: Option<(egui::TextureId, egui::Vec2)>,
    pub window: Rect,
    pub opacity: f32,
    pub tint: f32,
    pub liquid: bool,
}

fn scene_id() -> egui::Id {
    egui::Id::unique("glass-scene")
}

pub fn set_scene(ctx: &egui::Context, scene: Option<Scene>) {
    ctx.data_mut(|data| match scene {
        Some(scene) => {
            data.insert_temp(scene_id(), scene);
        }
        None => {
            data.remove::<Scene>(scene_id());
        }
    });
}

pub fn glass_on(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<Scene>(scene_id()))
        .is_some()
}

/// A rounded pane of glass over `rect`: the blurred wallpaper behind it, a
/// tint of `color`, and a lit edge.
pub fn glass(ctx: &egui::Context, rect: Rect, radius: f32, color: Color32) -> Option<Shape> {
    let scene = ctx.data(|data| data.get_temp::<Scene>(scene_id()))?;
    // Liquid floats the full-width bars as rounded panes, like the chat list.
    let (rect, radius) = if scene.liquid && radius == 0.0 {
        (rect.shrink2(egui::vec2(6.0, 4.0)), 20.0)
    } else {
        (rect, radius)
    };
    let mut layers = Vec::new();
    if let Some((texture, size)) = scene.picture {
        // The same cover crop as the whole window, so panes line up.
        let window = scene.window;
        let scale = (window.width() / size.x.max(1.0))
            .max(window.height() / size.y.max(1.0))
            .max(f32::EPSILON);
        let shown = size * scale;
        let origin = window.center() - shown / 2.0;
        let at = |point: egui::Pos2| {
            pos2(
                (point.x - origin.x) / shown.x,
                (point.y - origin.y) / shown.y,
            )
        };
        let uv = Rect::from_min_max(at(rect.min), at(rect.max));
        let alpha = (unit(scene.opacity) * 255.0) as u8;
        layers.push(Shape::Rect(
            egui::epaint::RectShape::filled(rect, radius, Color32::from_white_alpha(alpha))
                .with_texture(texture, uv),
        ));
    }
    layers.push(Shape::rect_filled(
        rect,
        radius,
        color.gamma_multiply(unit(scene.tint)),
    ));
    let edge = if scene.liquid { 60 } else { 26 };
    layers.push(Shape::rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, Color32::from_white_alpha(edge)),
        egui::StrokeKind::Inside,
    ));
    Some(Shape::Vec(layers))
}
