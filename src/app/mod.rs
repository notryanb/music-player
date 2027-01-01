use library::{
    Library, LibraryItem, LibraryItemContainer, LibraryPath, LibraryPathStatus,
    LibraryView, ViewType,
};
use player::Player;
use playlist::Playlist;
use rms_calculator::RmsCalculator;
use scope::Scope;

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};

use id3::{Tag, TagLike};
use rayon::prelude::*;
use rayon::ThreadPool;

mod app;
mod components;
mod library;
pub mod meter;
pub mod player;
mod playlist;
pub mod rms_calculator;
pub mod scope;

pub enum AudioCommand {
    Stop,
    Play,
    Pause,
    Seek(u64),
    LoadFile(std::path::PathBuf),
    Select(usize),
    SetVolume(f32),
}

pub enum UiCommand {
    AudioFinished,
    TotalTrackDuration(u64),
    CurrentTimestamp(u64),
    SampleRate(f32),
    LibraryAddView(LibraryView),
    LibraryAddItem(LibraryItem),
    LibraryAddItems(Vec<LibraryItem>),
    LibraryAddPathId(Id),
    PlaylistAddItem(LibraryItem),
    PlaylistRemoveItem(usize),
    PlayerSelectTrack(LibraryItem),
    PlayerPlay,
    PlayerStop,
    PlayerPause,
    PlayerNext,
    PlayerPrev,
    PlaybackError,
}

/// A type which will give a unique ID across the app.
/// To be used with items like playlists
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Id(uuid::Uuid);

impl Id {
    fn new() -> Self {
        Self(uuid::Uuid::new_v4())
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct App {
    pub library: Library,

    pub playlists: Vec<Playlist>,

    pub current_playing_playlist_id: Option<Id>,

    pub current_selected_playlist_id: Option<Id>,

    pub show_oscilloscope: bool,

    pub show_rms_meter: bool,

    pub rms_meter_window_size_millis: u16,

    // I'm kinda regretting making a nested Player struct instead of one giant flat struct
    pub volume: f32,

    pub device_sample_rate: f32,

    #[serde(skip_serializing, skip_deserializing)]
    pub rms_calc_left: RmsCalculator,

    #[serde(skip_serializing, skip_deserializing)]
    pub rms_calc_right: RmsCalculator,

    #[serde(skip_serializing, skip_deserializing)]
    pub show_preferences_window: bool,

    #[serde(skip_serializing, skip_deserializing)]
    pub process_gui_samples: Arc<AtomicBool>,

    #[serde(skip_serializing, skip_deserializing)]
    pub player: Option<Player>,

    #[serde(skip_serializing, skip_deserializing)]
    pub playlist_to_remove_id: Option<Id>,

    #[serde(skip_serializing, skip_deserializing)]
    pub ui_rx: Option<Receiver<UiCommand>>,

    #[serde(skip_serializing, skip_deserializing)]
    pub ui_tx: Option<Sender<UiCommand>>,

    #[serde(skip_serializing, skip_deserializing)]
    pub played_audio_buffer: Option<rb::Consumer<f32>>,

    #[serde(skip_serializing, skip_deserializing)]
    pub ui_audio_buffer: Vec<f32>,

    #[serde(skip_serializing, skip_deserializing)]
    pub gui_num_bytes_read: usize,

    #[serde(skip_serializing, skip_deserializing)]
    pub scope: Option<Scope>,

    #[serde(skip_serializing, skip_deserializing)]
    pub rms_meter: [f32; 2],

    #[serde(skip_serializing, skip_deserializing)]
    pub quit: bool,

    #[serde(skip_serializing, skip_deserializing)]
    pub lib_config_selections: std::collections::HashSet<Id>,

    #[serde(skip_serializing, skip_deserializing)]
    pub is_library_cfg_open: bool,

    #[serde(skip_serializing, skip_deserializing)]
    pub is_editing_playlist_name: bool,

    #[serde(skip_serializing, skip_deserializing)]
    pub thread_pool: Option<Arc<ThreadPool>>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            library: Library::new(),
            playlists: vec![],
            // current_playlist_idx: None,
            current_playing_playlist_id: None,
            current_selected_playlist_id: None,
            // playlist_idx_to_remove: None,
            playlist_to_remove_id: None,
            // All of these show_XYZ booleans can probably be captured in a bitmap
            show_oscilloscope: false,
            show_rms_meter: false,
            show_preferences_window: false,
            volume: 0.707,
            device_sample_rate: 44100.0,
            rms_meter_window_size_millis: 250,
            rms_calc_left: RmsCalculator::new(5000),
            rms_calc_right: RmsCalculator::new(5000),
            process_gui_samples: Arc::new(AtomicBool::new(false)),
            player: None,
            ui_tx: None,
            ui_rx: None,
            played_audio_buffer: None,
            ui_audio_buffer: vec![0.0f32; 4096],
            gui_num_bytes_read: 0,
            scope: Some(Scope::new()),
            rms_meter: [f32::NEG_INFINITY, f32::NEG_INFINITY],
            quit: false,
            lib_config_selections: Default::default(),
            is_library_cfg_open: false,
            is_editing_playlist_name: false,
            thread_pool: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TempError {
    MissingAppState,
}

impl std::fmt::Display for TempError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Couldn't load app state")
    }
}

impl App {
    pub fn load() -> Result<Self, TempError> {
        confy::load("music_player", None).map_err(|_| TempError::MissingAppState)
    }

    pub fn save_state(&self) {
        let store_result = confy::store("music_player", None, &self);
        match store_result {
            Ok(_) => tracing::info!("Store was successfull"),
            Err(err) => tracing::error!("Failed to store the app state: {}", err),
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }

    pub fn play_next(&mut self) {
        let Some(id) = self.current_playing_playlist_id else { return; };
        let Some(playlist) = self.playlists.iter().find(|pl| pl.id() == id) else { return; };

        if let Some(player) = self.player.as_mut() {
            player.next(playlist);
        }
    }

    pub fn play_previous(&mut self) {
        let Some(id) = self.current_playing_playlist_id else { return; };
        let Some(playlist) = self.playlists.iter().find(|pl| pl.id() == id) else { return; };

        if let Some(player) = self.player.as_mut() {
            player.previous(playlist);
        }
    }

    pub fn get_current_playing_playlist_mut(&mut self) -> Option<&mut Playlist> {
        if let Some(playlist_id) = &self.current_playing_playlist_id {
            return self.playlists.iter_mut().find(|pl| pl.id() == *playlist_id);
        }

        None
    }

    pub fn get_current_selected_playlist_mut(&mut self) -> Option<&mut Playlist> {
        if let Some(playlist_id) = &self.current_selected_playlist_id {
            return self.playlists.iter_mut().find(|pl| pl.id() == *playlist_id);
        }

        None
    }

    pub fn get_current_playing_playlist(&self) -> Option<&Playlist> {
        if let Some(playlist_id) = &self.current_playing_playlist_id {
            return self.playlists.iter().find(|pl| pl.id() == *playlist_id);
        }

        None
    }

    pub fn get_current_selected_playlist(&self) -> Option<&Playlist> {
        if let Some(playlist_id) = &self.current_selected_playlist_id {
            return self.playlists.iter().find(|pl| pl.id() == *playlist_id);
        }

        None
    }

    // Spawns a background thread and imports files
    // from each unimported library path
    // TODO - Time and profile this thread
    fn import_library_paths(&self, lib_path: &LibraryPath) {
        if lib_path.status() == LibraryPathStatus::Imported {
            tracing::info!("already imported library path...");
            return;
        }

        tracing::info!("adding library path...");

        let cmd_tx = self.ui_tx.as_ref().unwrap().clone();
        let path = lib_path.path().clone();
        let path_id = lib_path.id().clone();

        if let Some(thread_pool) = &self.thread_pool {
            let thread_pool = thread_pool.clone();

            std::thread::spawn(move || {
                let tx = Mutex::new(cmd_tx.clone());

                let items: Vec<LibraryItem> = thread_pool.install(|| {
                    walkdir::WalkDir::new(path)
                        .into_iter()
                        .filter_map(|e| e.ok())
                        .skip(1)
                        .filter(|entry| {
                            entry.file_type().is_file()
                                && entry.path().extension().unwrap_or(std::ffi::OsStr::new("")).eq_ignore_ascii_case("mp3")
                        })
                        .par_bridge()
                        .map(|entry| {
                            let tag = Tag::read_from_path(&entry.path());

                            let library_item = match tag {
                                Ok(tag) => LibraryItem::new(entry.path().to_path_buf(), path_id)
                                    .set_title(tag.title())
                                    .set_artist(tag.artist())
                                    .set_album(tag.album())
                                    .set_year(tag.year())
                                    .set_genre(tag.genre())
                                    .set_track_number(tag.track()),
                                Err(_err) => {
                                    // tracing::warn!("Couldn't parse to id3: {:?}", &entry.path());
                                    LibraryItem::new(entry.path().to_path_buf(), path_id)
                                }
                            };

                            return library_item;
                        })
                        .inspect(|item| {
                            tx
                                .lock()
                                .unwrap()
                                .send(UiCommand::LibraryAddItem(item.clone()))
                                .expect("Failed to send Library items");
                         })
                        .collect::<Vec<LibraryItem>>()
                });

                tracing::info!("Completed adding path to library");

                let mut grouped: BTreeMap<String, Vec<&LibraryItem>> = BTreeMap::new();
                for item in &items {
                    let key = item.album().unwrap_or_else(|| "<?>".to_string());
                    grouped.entry(key).or_default().push(item);
                }

                let library_view = LibraryView {
                    view_type: ViewType::Album,
                    containers: grouped
                        .into_iter()
                        .map(|(name, items)| LibraryItemContainer {
                            name,
                            items: items.into_iter().cloned().collect(),
                        })
                        .collect(),
                };

                cmd_tx
                    .send(UiCommand::LibraryAddView(library_view))
                    .expect("Failed to send library view");

                cmd_tx
                    .send(UiCommand::LibraryAddPathId(path_id))
                    .expect("Failed to send library view");

                //lib_path.set_imported();
                tracing::info!("Completed creating library view");
            });
        }
    }
}
