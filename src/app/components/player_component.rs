use super::AppComponent;
use crate::app::App;
use crate::UiCommand::{
  PlayerPlay,
  PlayerStop,
  PlayerPause,
  PlayerNext,
  PlayerPrev,  
};
use crate::egui::style::HandleShape;
use crate::egui::SliderClamping;

pub struct PlayerComponent;

impl AppComponent for PlayerComponent {
    type Context = App;

    fn add(ctx: &mut Self::Context, ui: &mut eframe::egui::Ui) {
        ui.horizontal(|ui| {
            let stop_btn = ui.button("■");
            let play_btn = ui.button("▶");
            let pause_btn = ui.button("⏸");
            let prev_btn = ui.button("|◀");
            let next_btn = ui.button("▶|");

            // I don't love the fact that the player needs to keep track of volume, too.
            // I'm still thinking about this, because the backend should be similar to a music server
            // and the frontend should be separate. This means it might need to be stored in both places.
            let mut volume = ctx.volume;
            let previous_vol = volume;

            let volume_slider = ui.add(
                eframe::egui::Slider::new(&mut volume, (0.0 as f32)..=(1.0 as f32))
                    .logarithmic(false)
                    .show_value(true)
                    .clamping(SliderClamping::Always)
                    .step_by(0.01)
                    .custom_formatter(|num, _| {
                        // TODO - Create a to_db(f32) helper
                        let db = 20.0 * num.log10();
                        format!("{db:.02}dB")
                    }),
            );

            if volume_slider.changed() {
                // This should probably send a SetVolume message and be handled in the main loop
                if volume != previous_vol {
                    ctx.volume = volume;
                    ctx.player
                        .as_mut()
                        .unwrap()
                        .set_volume(volume);
                }
            }

            let mut seek_to_timestamp = ctx.player.as_ref().unwrap().seek_to_timestamp;
            let duration = ctx.player.as_ref().unwrap().duration;
            let sample_rate = ctx.player.as_ref().unwrap().sample_rate;

            // Time Slider
            // TODO - use custom_formatter to maybe turn the duration/timestamp into a
            // hr:min:seconds:ms display?
            let time_slider = ui.add(
                eframe::egui::Slider::new(&mut seek_to_timestamp, 0..=duration)
                    .logarithmic(false)
                    .show_value(false)
                    .clamping(SliderClamping::Always)
                    .trailing_fill(true)
                    .handle_shape(HandleShape::Rect { aspect_ratio: 0.2 }),
            );

            // TODO - Turn into UiCommand
            ctx.player
                .as_mut()
                .unwrap()
                .set_seek_to_timestamp(seek_to_timestamp);

            if time_slider.drag_stopped() {
                ctx.player.as_mut().unwrap().seek_to(seek_to_timestamp);
            }

            // TODO - Should probably move this selected track check into the main cmd processing
            // so the UI itself doesn't need to know it is required
            if let Some(_selected_track) = &ctx.player.as_mut().unwrap().selected_track {
                let ui_tx = ctx.ui_tx.as_ref().unwrap();

                if stop_btn.clicked() {
                    ui_tx.send(PlayerStop).expect("failed to send stop cmd");
                }

                if play_btn.clicked() {
                    ui_tx.send(PlayerPlay).expect("failed to send play cmd");
                }

                if pause_btn.clicked() {
                    ui_tx.send(PlayerPause).expect("failed to send pause cmd");
                }

                if prev_btn.clicked() {
                    ui_tx.send(PlayerPrev).expect("failed to send prev cmd");
                }

                if next_btn.clicked() {
                    ui_tx.send(PlayerNext).expect("failed to send next cmd");
                }
            }

            let TimeParts {
                hours: _duration_hours,
                minutes: duration_minutes,
                seconds: duration_seconds,
            } = time_parts_from_duration(duration, sample_rate);
            let TimeParts {
                hours: _current_hours,
                minutes: current_minutes,
                seconds: current_seconds,
            } = time_parts_from_duration(seek_to_timestamp, sample_rate);
            ui.label(format!(
                "{:01}:{:02} / {:01}:{:02}",
                current_minutes, current_seconds, duration_minutes, duration_seconds
            ));
        });
    }
}

struct TimeParts {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
}

fn time_parts_from_duration(duration: u64, sample_rate: f32) -> TimeParts {
    let duration_total_secs = duration as f32 / sample_rate;
    let duration_total_min = (duration_total_secs / 60.0).floor();
    let duration_total_hours = (duration_total_min / 60.0).floor();
    let duration_leftover_secs = duration_total_secs as u32 % 60;

    TimeParts {
        hours: duration_total_hours as u32,
        minutes: duration_total_min as u32,
        seconds: duration_leftover_secs,
    }
}
