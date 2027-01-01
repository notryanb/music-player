use eframe::egui;
use rb::RbConsumer;
use std::sync::atomic::Ordering;
use id3::{Tag, TagLike};

use super::{App, LibraryItem, Id, Playlist, UiCommand};
use crate::app::components::{
    footer::Footer, library_component::LibraryComponent, menu_bar::MenuBar,
    player_component::PlayerComponent, playlist_table::PlaylistTable, playlist_tabs::PlaylistTabs,
    scope_component::ScopeComponent, AppComponent,
};
use crate::player::TrackState;

use crate::meter::{DbMapper, Meter, DB_SECTIONS, DB_TICKS};

impl eframe::App for App {
    fn on_exit(&mut self, _ctx: Option<&eframe::glow::Context>) {
        tracing::info!("exiting and saving");
        self.save_state();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        ctx.request_repaint();

        // Main event processing loop
        // Drain all of the available commands so more than one can be processed per frame
        let cmds = self.ui_rx.iter().flat_map(|rx| rx.try_iter()).collect::<Vec<UiCommand>>();
        
        for cmd in cmds {
            match cmd {
                UiCommand::LibraryAddItem(lib_item) => self.library.add_item(lib_item),
                UiCommand::LibraryAddItems(lib_items) => self.library.add_items(lib_items),
                UiCommand::LibraryAddView(lib_view) => self.library.add_view(lib_view),
                UiCommand::LibraryAddPathId(path_id) => {
                    self.library.set_path_to_imported(path_id)
                }
                UiCommand::PlaylistAddItem(item) => {
                    if let Some(current_selected_playlist) = self.get_current_selected_playlist_mut() {
                        current_selected_playlist.add(item);
                    }
                }
                UiCommand::PlaylistRemoveItem(remove_id) => {
                    if let Some(current_selected_playlist) = self.get_current_selected_playlist_mut() {
                        current_selected_playlist.remove(remove_id);
                    }
                }
                UiCommand::PlayerSelectTrack(track) => {
                    self.current_playing_playlist_id = self.current_selected_playlist_id;
                    self.player.as_mut().unwrap().select_track(Some(track));
                }
                UiCommand::PlayerPlay => self.player.as_mut().unwrap().play(),
                UiCommand::PlayerStop => self.player.as_mut().unwrap().stop(),
                UiCommand::PlayerPause => self.player.as_mut().unwrap().pause(),
                UiCommand::PlayerNext => self.play_next(),
                UiCommand::PlayerPrev => self.play_previous(),
                UiCommand::CurrentTimestamp(seek_timestamp) => {
                    self.player
                        .as_mut()
                        .unwrap()
                        .set_seek_to_timestamp(seek_timestamp);
                }
                UiCommand::TotalTrackDuration(dur) => {
                    tracing::info!("Received Duration: {}", dur);
                    self.player.as_mut().unwrap().set_duration(dur);
                }
                UiCommand::SampleRate(sr) => {
                    tracing::info!("Received sample_rate: {}", sr);
                    self.player.as_mut().unwrap().set_sample_rate(sr);
                }
                UiCommand::AudioFinished => {
                    tracing::info!("Track finished, getting next...");
                    self.play_next();
                }
                UiCommand::PlaybackError => {
                    tracing::warn!("Loading file failed. Skipping to next track");
                    // TODO: Implement message for user.
                    // Automatically go to next track?
                    self.play_next();
                }
            }
        }

        /* Drag files into playlist from Desktop */
        if let Some(current_selected_playlist) = self.get_current_selected_playlist_mut() {
            ctx.input_mut(|i| {
               for file in i.raw.dropped_files.iter() {
                    if let Some(path) = &file.path {
                        tracing::info!("Dropped file: '{}'", path.display());
                        if path.extension().unwrap_or(std::ffi::OsStr::new("")) == "mp3" {
                            let tag = Tag::read_from_path(&path);
                            let library_item = match tag {
                                Ok(tag) => LibraryItem::new(path.clone(), Id::new())
                                    .set_title(tag.title())
                                    .set_artist(tag.artist())
                                    .set_album(tag.album())
                                    .set_year(tag.year())
                                    .set_genre(tag.genre())
                                    .set_track_number(tag.track()),
                                Err(_err) => {
                                    tracing::warn!("Couldn't parse to id3: {:?}", &path);
                                    LibraryItem::new(path.clone(), Id::new())
                                }
                            };

                            current_selected_playlist.add(library_item);
                            tracing::info!("Added file to playlist: '{}'", &path.display());
                       }
                   }
               } 
            });
        }

        // copy data from the gui ring buffer into a local collection
        // Individual GUI components can now copy the samples at their own cadence
        if let Some(audio_buf) = &self.played_audio_buffer {
            let num_bytes_read = audio_buf.read(&mut self.ui_audio_buffer[..]).unwrap_or(0);
            self.gui_num_bytes_read = num_bytes_read;

            // Set meter values
            let sample_window =
                (self.rms_meter_window_size_millis as f32 / 1000.0) * self.device_sample_rate;
            self.rms_calc_left.set_window_size(sample_window as usize);
            self.rms_calc_right.set_window_size(sample_window as usize);

            for sample in self
                .ui_audio_buffer
                .iter()
                .skip(0)
                .take(sample_window as usize)
                .step_by(2)
            {
                self.rms_calc_left.write_sample(*sample);
            }

            for sample in self
                .ui_audio_buffer
                .iter()
                .skip(1)
                .take(sample_window as usize)
                .step_by(2)
            {
                self.rms_calc_right.write_sample(*sample);
            }

            let left_rms = self.rms_calc_left.get_rms_value();
            let right_rms = self.rms_calc_right.get_rms_value();

            let left_rms_db = 20.0 * left_rms.log10();
            let right_rms_db = 20.0 * right_rms.log10();
            self.rms_meter = [left_rms_db, right_rms_db];

            if let Some(transport) = &self.player {
                if transport.track_state != TrackState::Playing {
                    self.rms_meter = [f32::NEG_INFINITY, f32::NEG_INFINITY];
                    self.rms_calc_left.reset();
                    self.rms_calc_right.reset();
                }
            }
        }

        if let Some(selected_track) = &self.player.as_mut().unwrap().selected_track {
            let display = format!(
                "{} - {} [ Music Player ]",
                &selected_track.artist().unwrap_or("?".to_string()),
                &selected_track.title().unwrap_or("?".to_string())
            );

            ctx.send_viewport_cmd(egui::ViewportCommand::Title(display));
        }
        if self.show_preferences_window {
            let mut window = eframe::egui::Window::new("Preferences")
                .default_width(200.0)
                .default_height(200.0)
                .resizable([false, false])
                .collapsible(false)
                .enabled(true);

            window = window.open(&mut self.show_preferences_window);
                
            window.show(ctx, |ui| {
                ui.add(
                    egui::Slider::new(&mut self.rms_meter_window_size_millis, 5..=5000)
                        .text("RMS Meter Window Size (ms)"),
                );
            });
        }

        egui::TopBottomPanel::top("MusicPlayer").show(ctx, |ui| {
            MenuBar::add(self, ui);
        });

        egui::TopBottomPanel::top("Player").show(ctx, |ui| {
            egui::Frame::new().inner_margin(6).show(ui, |ui| {
                PlayerComponent::add(self, ui);
            });

            if self.show_oscilloscope {
                if !self.process_gui_samples.load(Ordering::Relaxed) {
                    self.process_gui_samples.store(true, Ordering::Relaxed);
                }

                let mut window = eframe::egui::Window::new("Oscilloscope")
                    .default_width(600.0)
                    .default_height(400.0)
                    .resizable([true, true])
                    .collapsible(false)
                    .enabled(true);

                let mut show_osc = self.show_oscilloscope.clone();                    
                window = window.open(&mut show_osc);

                window.show(ctx, |ui| {
                    ScopeComponent::add(self, ui);
                });

                self.show_oscilloscope = show_osc;
            }
        });

        egui::TopBottomPanel::bottom("Footer").show(ctx, |ui| {
            Footer::add(self, ui);
        });

        egui::CentralPanel::default().show(ctx, |_ui| {
            egui::SidePanel::left("Library Window")
                .min_width(250.0)
                .show(ctx, |ui| {
                    LibraryComponent::add(self, ui);
                });
        });

        egui::CentralPanel::default().show(ctx, |_ui| {
            egui::TopBottomPanel::top("Playlist Tabs").show(ctx, |ui| {
                let click_res = ui.interact(ui.response().rect, ui.response().id, egui::Sense::click());

                if click_res.double_clicked() && !self.is_editing_playlist_name {
                    let default_name_count = self
                        .playlists
                        .iter()
                        .filter(|pl| pl.get_name().unwrap().starts_with("New Playlist"))
                        .count();

                    let playlist_name = match default_name_count {
                        0 => "New Playlist".to_string(),
                        _ => format!("New Playlist ({})", default_name_count - 1),
                    };

                    let new_playlist = Playlist::with_name(playlist_name);

                    self.playlists.push(new_playlist.clone());
                    self.current_selected_playlist_id = Some(new_playlist.id());
                }

                PlaylistTabs::add(self, ui);
            });


            egui::CentralPanel::default().show(ctx, |ui| {
                if let Some(_current_selected_playlist) = &mut self.get_current_selected_playlist_mut() {
                    egui::ScrollArea::both().show(ui, |ui| {
                        PlaylistTable::add(self, ui);
                    });
                }

                if self.show_rms_meter {
                    if !self.process_gui_samples.load(Ordering::Relaxed) {
                        self.process_gui_samples.store(true, Ordering::Relaxed);
                    }

                    let mut window = eframe::egui::Window::new("RMS Meter")
                        .default_width(400.0)
                        .default_height(600.0)
                        .resizable([true, true])
                        .collapsible(false);

                    window = window.open(&mut self.show_rms_meter);
                        
                    window.show(ctx, |ui| {
                        ui.add(
                            Meter::new(&[self.rms_meter[0], self.rms_meter[1]])
                                .with_ticks(&DB_TICKS)
                                .with_sections(&DB_SECTIONS)
                                .with_text_above("RMS")
                                .with_bar_width(10.0)
                                .show_max(true)
                                .with_mapper(&DbMapper),
                        );
                    });
                }
            });
        });
    }
}
