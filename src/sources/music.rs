//! What is playing, according to the media controls of Windows.
use super::Outlet;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::{
        Buffer, DataReader, IRandomAccessStreamReference, IRandomAccessStreamWithContentType,
        InputStreamOptions,
    },
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
    core::{HSTRING, Result},
};

const LOOK: Duration = Duration::from_secs(1);
/// Before asking again for the media controls, if Windows did not give them.
const RETRY: Duration = Duration::from_secs(5);
/// Seconds after a change of track when its cover is read. Many players
/// announce the title first, and leave the previous cover for a moment.
const READS: [f64; 4] = [0., 1., 2., 4.];
/// Bytes. A bigger cover is ignored.
const LARGEST: u64 = 8 * 1024 * 1024;
/// UTF-16 units of a title. None that is real comes close.
const LONGEST: usize = 300;
/// Seconds from 1601, where Windows starts counting, to 1970.
const EPOCH: f64 = 11_644_473_600.;
const DAY: f64 = 86_400.;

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

pub fn run(outlet: Outlet<Music>) {
    // SAFETY: undone below by the same thread, when no object is left.
    let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    follow(&outlet);
    if started {
        // SAFETY: see above.
        unsafe { CoUninitialize() };
    }
}

/// Publishes what plays until the source has to end.
fn follow(outlet: &Outlet<Music>) {
    let mut manager = None;
    let mut sleeve = Sleeve::default();
    loop {
        if manager.is_none() {
            manager = Manager::RequestAsync()
                .and_then(|request| request.join())
                .ok();
        }
        let pause = if manager.is_some() { LOOK } else { RETRY };
        let music = match manager.as_ref().map(Manager::GetCurrentSession) {
            Some(Ok(session)) => read(&session, &mut sleeve).unwrap_or_default(),
            Some(Err(error)) => {
                sleeve = Sleeve::default();
                // Having no session is an error without a code. Any other means
                // that this manager may not work again.
                if error.code().is_err() {
                    manager = None;
                }
                Music::default()
            }
            None => Music::default(),
        };
        outlet.publish(music);
        if !outlet.wait(pause) {
            break;
        }
    }
}

fn read(session: &Session, sleeve: &mut Sleeve) -> Result<Music> {
    let media = session.TryGetMediaPropertiesAsync()?.join()?;
    let title = clipped(&media.Title()?);
    let artist = clipped(&media.Artist()?);
    let album = clipped(&media.AlbumTitle()?);

    let playback = session.GetPlaybackInfo()?;
    let playing = playback.PlaybackStatus()? == Status::Playing;
    let rate = playback
        .PlaybackRate()
        .and_then(|rate| rate.Value())
        .ok()
        .filter(|rate| rate.is_finite())
        .unwrap_or(1.);

    let timeline = session.GetTimelineProperties()?;
    let start = seconds(timeline.StartTime()?.Duration);
    let length = (seconds(timeline.EndTime()?.Duration) - start).max(0.);
    let position = seconds(timeline.Position()?.Duration) - start;
    let since = now() - seconds(timeline.LastUpdatedTime()?.UniversalTime);

    let app = session.SourceAppUserModelId()?.to_string();
    let track = [title.clone(), artist.clone(), album.clone(), app];
    let cover = sleeve.cover(track, Instant::now(), || image(&media.Thumbnail()?));
    Ok(Music {
        title,
        artist,
        album,
        playing,
        // Whole seconds, so as not to publish differences that nobody sees.
        position: advanced(position, length, since, rate, playing).floor(),
        length,
        cover,
    })
}

/// Any web page that plays something chooses these texts, and drawing one
/// without end would stop the app.
fn clipped(text: &HSTRING) -> String {
    String::from_utf16_lossy(&text[..text.len().min(LONGEST)])
}

/// From the units of 100 ns that Windows uses.
fn seconds(units: i64) -> f64 {
    units as f64 / 1e7
}

/// Seconds since 1601, like the times of the players.
fn now() -> f64 {
    let unix = SystemTime::now().duration_since(UNIX_EPOCH);
    EPOCH + unix.unwrap_or_default().as_secs_f64()
}

/// Where the track is now, if the player said `position` a while ago. `since`
/// is in seconds.
fn advanced(position: f64, length: f64, since: f64, rate: f64, playing: bool) -> f64 {
    // The clock of the player may be ahead, and some never say the time.
    let useful = playing && (0. ..=DAY).contains(&since);
    let moved = if useful { since * rate } else { 0. };
    (position + moved).min(length).max(0.)
}

/// Whether the cover has to be read, `since` seconds after the change of track
/// and with this many reads already done.
fn due(since: f64, reads: usize) -> bool {
    READS.get(reads).is_some_and(|&at| since >= at)
}

/// The cover of the current track. Reading it is expensive, so it is done only
/// a few times after each change.
#[derive(Default)]
struct Sleeve {
    /// Title, artist, album and app, and when they were first seen.
    track: Option<([String; 4], Instant)>,
    reads: usize,
    cover: Option<Arc<Cover>>,
}

impl Sleeve {
    fn cover(
        &mut self,
        track: [String; 4],
        now: Instant,
        read: impl FnOnce() -> Result<Option<Vec<u8>>>,
    ) -> Option<Arc<Cover>> {
        let changed = match &self.track {
            Some((current, changed)) if *current == track => *changed,
            _ => {
                self.track = Some((track, now));
                self.reads = 0;
                now
            }
        };
        if due((now - changed).as_secs_f64(), self.reads) {
            self.reads += 1;
            // A failed read leaves no cover: the one there was may belong to
            // the previous track.
            self.cover = read().ok().flatten().map(|data| {
                let mut hasher = DefaultHasher::new();
                data.hash(&mut hasher);
                let id = hasher.finish();
                match self.cover.take() {
                    Some(cover) if cover.id == id => cover,
                    _ => Arc::new(Cover { id, data }),
                }
            });
        }
        self.cover.clone()
    }
}

/// The bytes of an image. `None` if it is empty or too big.
fn image(reference: &IRandomAccessStreamReference) -> Result<Option<Vec<u8>>> {
    let stream = reference.OpenReadAsync()?.join()?;
    let data = bytes(&stream);
    // Dropping it is enough, but this frees the player's file right now.
    let _ = stream.Close();
    data
}

fn bytes(stream: &IRandomAccessStreamWithContentType) -> Result<Option<Vec<u8>>> {
    let size = stream.Size()?;
    if size == 0 || size > LARGEST {
        return Ok(None);
    }
    let size = size as u32;
    let buffer = Buffer::Create(size)?;
    let buffer = stream
        .ReadAsync(&buffer, size, InputStreamOptions::None)?
        .join()?;
    let mut data = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(&buffer)?.ReadBytes(&mut data)?;
    Ok(Some(data).filter(|data| !data.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{
        Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
        core::{Error, Interface},
    };

    #[test]
    fn endless_titles_are_clipped() {
        assert_eq!(clipped(&"Año".into()), "Año");
        assert_eq!(clipped(&"x".repeat(100_000).into()).len(), LONGEST);
    }

    #[test]
    fn the_position_advances_while_it_plays() {
        assert_eq!(advanced(10., 200., 5., 1., true), 15.);
        assert_eq!(advanced(10., 200., 5., 1., false), 10.);
        assert_eq!(advanced(10., 200., 5., 2., true), 20.);
        assert_eq!(advanced(198., 200., 5., 1., true), 200.);
        assert_eq!(advanced(10., 200., -3., 1., true), 10.);
        assert_eq!(advanced(10., 200., 1e9, 1., true), 10.);
        assert_eq!(advanced(-2., 200., 0., 1., true), 0.);
    }

    #[test]
    fn the_cover_is_read_at_the_change_and_three_times_more() {
        let mut reads = 0;
        let mut times = Vec::new();
        for second in 0..20 {
            if due(second.into(), reads) {
                reads += 1;
                times.push(second);
            }
        }
        assert_eq!(times, [0, 1, 2, 4]);
        assert!(!due(0.9, 1));
    }

    #[test]
    fn a_cover_stays_until_another_is_read() {
        let track = |title: &str| [title, "artist", "album", "app"].map(str::to_owned);
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut sleeve = Sleeve::default();

        let first = sleeve
            .cover(track("a"), at(0), || Ok(Some(vec![1])))
            .unwrap();
        let again = sleeve
            .cover(track("a"), at(1), || Ok(Some(vec![1])))
            .unwrap();
        assert!(Arc::ptr_eq(&first, &again), "the same image");
        let late = sleeve
            .cover(track("a"), at(2), || Ok(Some(vec![2])))
            .unwrap();
        assert_ne!(first, late);
        let kept = sleeve.cover(track("a"), at(3), || panic!("it is not time"));
        assert!(Arc::ptr_eq(&late, &kept.unwrap()));

        let failed = sleeve.cover(track("b"), at(3), || Err(Error::empty()));
        assert_eq!(failed, None, "it was the cover of another track");
        let found = sleeve.cover(track("b"), at(4), || Ok(Some(vec![3])));
        assert_eq!(found.unwrap().data, [3]);
    }

    #[test]
    fn images_are_read_unless_empty_or_too_big() {
        let load = |data: &[u8]| {
            let stream = InMemoryRandomAccessStream::new().unwrap();
            let writer = DataWriter::CreateDataWriter(&stream).unwrap();
            writer.WriteBytes(data).unwrap();
            let buffer = writer.DetachBuffer().unwrap();
            stream.WriteAsync(&buffer).unwrap().join().unwrap();
            let reference = RandomAccessStreamReference::CreateFromStream(&stream).unwrap();
            image(&reference.cast().unwrap()).unwrap()
        };
        let picture: Vec<u8> = (0..100_000u32).map(|byte| byte as u8).collect();
        assert_eq!(load(&picture), Some(picture));
        assert_eq!(load(&[]), None);
        assert_eq!(load(&vec![1; LARGEST as usize + 1]), None);
    }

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
