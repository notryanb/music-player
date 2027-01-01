use super::AppComponent;
use crate::app::App;
use eframe::egui;

pub struct PlaylistTabs;

impl AppComponent for PlaylistTabs {
    type Context = App;

    fn add(ctx: &mut Self::Context, ui: &mut eframe::egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for playlist in ctx.playlists.iter_mut() {
                let mut playlist_name = playlist.get_name().unwrap();

                if ctx.is_editing_playlist_name && playlist.is_editing_name {
                    let response = ui.add(egui::TextEdit::singleline(&mut playlist_name));

                    if response.changed() {
                        playlist.set_name(playlist_name);
                    }

                    if response.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        ctx.is_editing_playlist_name = false;
                        playlist.is_editing_name = false;
                    }
                } else {
                    let playlist_tab =
                        ui.add(egui::Label::new(playlist_name).sense(egui::Sense::click()));

                    if playlist_tab.clicked() {
                        ctx.current_selected_playlist_id = Some(playlist.id());
                    }

                    egui::containers::Popup::context_menu(&playlist_tab)
                        .id(egui::Id::new(format!("playlist_options_menu {}", playlist.id().to_string())))
                        .show(|ui| {
                            if ui.button("Remove Playlist").clicked() {
                                // ctx.playlist_idx_to_remove = Some(idx);
                                ctx.playlist_to_remove_id = Some(playlist.id());
                            }
                        });

                    if playlist_tab.double_clicked() && !ctx.is_editing_playlist_name {
                        playlist.is_editing_name = true;
                        ctx.is_editing_playlist_name = true;
                    }
                }
            }

            if let Some(id_to_remove) = ctx.playlist_to_remove_id {
                ctx.playlist_to_remove_id  = None;

                let pos_to_remove = ctx.playlists.iter().position(|pl| pl.id() == id_to_remove);

                if let Some(pos_to_remove) = pos_to_remove {
                    ctx.playlists.remove(pos_to_remove);

                    /*
                        Removing the currently playing playlist:
                        - set the current playing playlist to none and remove the list.
                    */

                    if let Some(current_playlist_id) = ctx.current_playing_playlist_id {
                        if current_playlist_id == id_to_remove {
                            ctx.current_playing_playlist_id = None;
                        }
                    }

                    /*
                        Removing the currently selected playlist:
                        - Try to select the next available playlist
                    */
                    if let Some(current_selected_playlist_id) = ctx.current_selected_playlist_id {
                        if current_selected_playlist_id == id_to_remove {
                            ctx.current_selected_playlist_id = ctx.playlists.last().map(|pl| pl.id());     
                        }
                    }

                }
            }
        });
    }
}
