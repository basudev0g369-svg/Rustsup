//! Asks for a restart when a changed option only applies at startup.

use crate::app::App;
use crate::model::Action;

pub fn show(app: &mut App, ctx: &egui::Context) {
    if app.settings.style.emoji == crate::emoji::chosen() {
        return;
    }
    egui::Area::new(egui::Id::unique("restart-needed"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 46.0))
        .order(egui::Order::Tooltip)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .corner_radius(18)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Restart needed").strong());
                    ui.label("Restart to use the new emoji.");
                    if ui.button("Restart now").clicked() && relaunch() {
                        app.actions.push(Action::Quit);
                    }
                });
        });
}

/// Starts a helper that opens the app again once this copy has closed.
fn relaunch() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    #[cfg(windows)]
    let started = {
        use std::os::windows::process::CommandExt as _;
        let quoted = exe.to_string_lossy().replace('\'', "''");
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command"])
            .arg(format!("Start-Sleep 2; Start-Process '{quoted}'"))
            // No console window.
            .creation_flags(0x0800_0000)
            .spawn()
    };
    #[cfg(not(windows))]
    let started = std::process::Command::new("sh")
        .args(["-c", "sleep 2; exec \"$0\""])
        .arg(exe)
        .spawn();
    started.is_ok()
}
