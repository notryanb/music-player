use crate::app::LibraryItem;
use crate::{AudioCommand, Id};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    id: Id,
    name: Option<String>,
    // NOTE: Using a vec seems good, until I want to re-order and drag/drop songs.
    // ex: What if the playlist was 100,000 songs long and I moved the last item to the beginning.
    // Then all of the 99k tracks need to be shifted back by 1. Maybe a linked list is the right choice?
    pub tracks: Vec<LibraryItem>,
    pub selected: Option<LibraryItem>,
    pub is_editing_name: bool,
}

impl Default for Playlist {
    fn default() -> Self {
        Self {
            id: Id::new(),
            name: None,
            tracks: vec![],
            selected: None,
            is_editing_name: false,
        }
    }
}

impl Playlist {
    pub fn new() -> Self {
        Self {
            id: Id::new(),
            name: None,
            tracks: vec![],
            selected: None,
            is_editing_name: false,
        }
    }

    pub fn with_name(name: String) -> Self {
        Self {
            id: Id::new(),
            name: Some(name),
            tracks: vec![],
            selected: None,
            is_editing_name: false,
        }
    }

    pub fn id(&self) -> Id {
        self.id
    }

    pub fn set_name(&mut self, name: String) {
        self.name = Some(name);
    }

    pub fn get_name(&self) -> Option<String> {
        self.name.clone()
    }

    pub fn add(&mut self, track: LibraryItem) {
        self.tracks.push(track);
    }

    // TODO - should probably return a Result
    pub fn remove(&mut self, idx: usize) {
        self.tracks.remove(idx);
    }

    // TODO - should probably return a Result
    pub fn reorder(&mut self, current_pos: usize, destination_pos: usize) {
        let track = self.tracks.remove(current_pos);
        self.tracks.insert(destination_pos, track);
    }

    // TODO - should probably return a Result
    pub fn select(&mut self, idx: usize, audio_cmd_tx: &Sender<AudioCommand>) {
        tracing::info!("SELECTED");
        let track = self.tracks[idx].clone();
        let path = &track.path();
        audio_cmd_tx
            .send(AudioCommand::LoadFile((*path).clone()))
            .expect("Failed to send to audio thread");

        self.selected = Some(track);
    }

    pub fn get_pos(&self, track: &LibraryItem) -> Option<usize> {
        self.tracks.iter().position(|t| t == track)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn create_playlist() {
        let playlist = Playlist::new();

        assert_eq!(playlist.name, None);
        assert_eq!(playlist.tracks.len(), 0);
        assert_eq!(playlist.selected, None);
    }

    #[test]
    fn set_name() {
        let mut playlist = Playlist::new();
        playlist.set_name("Test".to_string());

        assert_eq!(playlist.name, playlist.get_name());
        assert_eq!(playlist.tracks.len(), 0);
        assert_eq!(playlist.selected, None);
    }

    #[test]
    fn add_track_to_playlist() {
        let track = LibraryItem::new(PathBuf::from(r"C:\music\song.mp3"), Id::new());

        let mut playlist = Playlist::new();
        playlist.add(track);

        assert_eq!(playlist.tracks.len(), 1);
    }

    #[test]
    fn remove_track_from_playlist() {
        let path1 = PathBuf::from(r"C:\music\song1.mp3");
        let path2 = PathBuf::from(r"C:\music\song2.mp3");
        let path3 = PathBuf::from(r"C:\music\song3.mp3");
        let library_id = Id::new();

        let mut playlist = Playlist {
            name: Some("test".to_string()),
            id: Id::new(),
            is_editing_name: false,
            tracks: vec![
                LibraryItem::new(path1.clone(), library_id),
                LibraryItem::new(path2.clone(), library_id),
                LibraryItem::new(path3.clone(), library_id),
            ],
            selected: None,
        };

        assert_eq!(playlist.tracks.len(), 3);

        playlist.remove(1);

        assert_eq!(playlist.tracks.len(), 2);
        assert_eq!(playlist.tracks.first().unwrap().path(), path1);
        assert_eq!(playlist.tracks.last().unwrap().path(), path3);
    }

    #[test]
    fn reorder_track_in_playlist() {
        let path1 = PathBuf::from(r"C:\music\song1.mp3");
        let path2 = PathBuf::from(r"C:\music\song2.mp3");
        let path3 = PathBuf::from(r"C:\music\song3.mp3");
        let library_id = Id::new();

        let mut playlist = Playlist {
            name: Some("test".to_string()),
            id: Id::new(),
            is_editing_name: false,
            tracks: vec![
                LibraryItem::new(path1.clone(), library_id),
                LibraryItem::new(path2.clone(), library_id),
                LibraryItem::new(path3.clone(), library_id),
            ],
            selected: None,
        };

        assert_eq!(playlist.tracks.len(), 3);

        playlist.reorder(0, 2);

        assert_eq!(playlist.tracks.len(), 3);
        assert_eq!(playlist.tracks[0].path(), path2);
        assert_eq!(playlist.tracks[1].path(), path3);
        assert_eq!(playlist.tracks[2].path(), path1);
    }

    // #[test]
    // fn select_track() {
    //     let track1 = LibraryItem::new(PathBuf::from(r"C:\music\song1.mp3"));
    //     let track2 = LibraryItem::new(PathBuf::from(r"C:\music\song2.mp3"));
    //     let track3 = LibraryItem::new(PathBuf::from(r"C:\music\song3.mp3"));

    //     let mut playlist = Playlist {
    //         name: Some("test".to_string()),
    //         tracks: vec![track1, track2, track3.clone()],
    //         selected: None,
    //     };

    //     assert_eq!(playlist.tracks.len(), 3);

    //     playlist.select(2);

    //     assert_eq!(playlist.selected, Some(track3));
    // }
}
