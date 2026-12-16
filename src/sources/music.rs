//! What is playing, according to the media controls of Windows.
use super::Outlet;
use std::sync::Arc;

/// An image as it comes from the player, such as a PNG or a JPEG.
#[derive(Debug)]
pub struct Cover {
    /// Different for every image.
    pub id: u64,
    pub data: Vec<u8>,
}

impl PartialEq for Cover {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Music {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    /// Seconds. Zero if the player does not say it.
    pub position: f64,
    pub length: f64,
    pub cover: Option<Arc<Cover>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Title,
    Artist,
    Album,
    /// 1 or 0: there is something to show, even if it is paused.
    Active,
    /// 1 or 0.
    Playing,
    Position,
    Length,
    /// Percent of the length.
    Progress,
}

impl Key {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "title" => Self::Title,
            "artist" => Self::Artist,
            "album" => Self::Album,
            "active" => Self::Active,
            "playing" => Self::Playing,
            "position" => Self::Position,
            "length" => Self::Length,
            "progress" => Self::Progress,
            _ => return None,
        })
    }

    pub fn numeric(self) -> bool {
        !matches!(self, Self::Title | Self::Artist | Self::Album)
    }

    pub fn number(self, music: &Music) -> Option<f64> {
        let known = |seconds: f64| (music.length > 0.).then_some(seconds);
        match self {
            Self::Title | Self::Artist | Self::Album => None,
            Self::Active => Some((!music.title.is_empty()).into()),
            Self::Playing => Some(music.playing.into()),
            Self::Position => known(music.position),
            Self::Length => known(music.length),
            Self::Progress => known(music.position / music.length * 100.),
        }
    }

    pub fn range(self) -> Option<(f64, f64)> {
        match self {
            Self::Active | Self::Playing => Some((0., 1.)),
            Self::Progress => Some((0., 100.)),
            _ => None,
        }
    }

    pub fn text(self, music: &Music) -> Option<(String, String)> {
        let plain = |text: &str| Some((text.to_owned(), String::new()));
        match self {
            Self::Title => plain(&music.title),
            Self::Artist => plain(&music.artist),
            Self::Album => plain(&music.album),
            Self::Active | Self::Playing => {
                Some((format!("{:.0}", self.number(music)?), String::new()))
            }
            Self::Progress => Some((format!("{:.0}", self.number(music)?), "%".into())),
            Self::Position | Self::Length => {
                let seconds = self.number(music)? as u64;
                let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
                let seconds = seconds % 60;
                plain(&if hours > 0 {
                    format!("{hours}:{minutes:02}:{seconds:02}")
                } else {
                    format!("{minutes}:{seconds:02}")
                })
            }
        }
    }
}

pub fn run(_outlet: Outlet<Music>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_like_a_player_does() {
        let mut music = Music {
            position: 65.9,
            length: 3725.,
            ..Music::default()
        };
        let text = |key: Key, music: &Music| key.text(music).map(|(value, _)| value);
        assert_eq!(text(Key::Position, &music).unwrap(), "1:05");
        assert_eq!(text(Key::Length, &music).unwrap(), "1:02:05");
        assert_eq!(text(Key::Progress, &music).unwrap(), "2");
        music.length = 0.;
        assert_eq!(text(Key::Position, &music), None);
        assert_eq!(text(Key::Title, &music).unwrap(), "");
    }
}
