//! Reading the tags of audio files. Uses lofty's per-format tags: its generic
//! `Tag` drops keys it does not know, among them the disc IDs of rippers.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result, bail};
use lofty::ape::{ApeFile, ApeTag};
use lofty::config::{ParseOptions, ParsingMode};
use lofty::file::{AudioFile, FileType};
use lofty::properties::FileProperties;
use lofty::flac::FlacFile;
use lofty::id3::v2::{Frame, Id3v2Tag};
use lofty::mp4::{AtomData, AtomIdent, Ilst, Mp4File};
use lofty::mpeg::MpegFile;
use lofty::musepack::MpcFile;
use lofty::ogg::tag::VorbisComments;
use lofty::ogg::{OpusFile, SpeexFile, VorbisFile};
use lofty::probe::Probe;
use lofty::tag::ItemValue;
use lofty::wavpack::WavPackFile;

/// The extensions of the files an inventory contains. Not all of them can be
/// read: the others are recorded with an error.
const EXTENSIONS: [&str; 14] =
    ["flac", "mp3", "ogg", "oga", "opus", "spx", "m4a", "m4b", "mpc", "ape", "wv", "wma", "wav", "aiff"];

pub fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

#[derive(Default)]
pub struct Content {
    pub duration_ms: i64,
    pub tags: Vec<(String, String)>,
}

impl Content {
    fn add(&mut self, key: &str, value: &str) {
        self.tags.push((key.to_lowercase(), value.to_string()));
    }

    /// ID3v2 separates several values by NUL.
    fn multi(&mut self, key: &str, values: &str) {
        for v in values.split('\0').filter(|v| !v.is_empty()) {
            self.add(key, v);
        }
    }

    fn duration(&mut self, d: std::time::Duration) {
        self.duration_ms = d.as_millis() as i64;
    }

    fn vorbis(&mut self, t: &VorbisComments) {
        for (k, v) in t.items() {
            // Cover art in base64.
            if !k.eq_ignore_ascii_case("METADATA_BLOCK_PICTURE") && !k.eq_ignore_ascii_case("COVERART") {
                self.add(k, v);
            }
        }
    }

    fn id3v2(&mut self, t: Option<&Id3v2Tag>) {
        for frame in t.into_iter().flatten() {
            match frame {
                Frame::Text(f) => self.multi(frame.id().as_str(), &f.value),
                Frame::Timestamp(f) => self.add(frame.id().as_str(), &f.timestamp.to_string()),
                Frame::UserText(f) => self.multi(&format!("txxx:{}", f.description), &f.content),
                Frame::Comment(f) => self.add(&format!("comm:{}", f.description), &f.content),
                Frame::UniqueFileIdentifier(f) => {
                    self.add(&format!("ufid:{}", f.owner), &String::from_utf8_lossy(&f.identifier))
                }
                _ => {}
            }
        }
    }

    fn ape(&mut self, t: Option<&ApeTag>) {
        for item in t.into_iter().flatten() {
            if let ItemValue::Text(v) | ItemValue::Locator(v) = item.value() {
                self.add(item.key(), v);
            }
        }
    }

    fn ilst(&mut self, t: Option<&Ilst>) {
        for atom in t.into_iter().flatten() {
            let key = match atom.ident() {
                AtomIdent::Fourcc(c) => c.iter().map(|b| char::from(*b)).collect(),
                AtomIdent::Freeform { mean, name } => format!("----:{mean}:{name}"),
            };
            for data in atom.data() {
                if let AtomData::UTF8(v) | AtomData::UTF16(v) = data {
                    self.add(&key, v);
                }
            }
        }
    }
}

/// Read duration and tags. Opens the file read-only. A parser that panics on
/// a corrupt file is an error like any other: one file must not end a scan.
pub fn read(path: &Path) -> Result<Content> {
    // No parsing mode reads everything: the default one fails on malformed
    // dates, the relaxed one on ownerless UFID frames.
    let attempt = |mode| {
        std::panic::catch_unwind(|| read_unguarded(path, mode)).unwrap_or_else(|_| bail!("the tag reader crashed"))
    };
    attempt(ParsingMode::BestAttempt).or_else(|e| attempt(ParsingMode::Relaxed).map_err(|_| e))
}

fn read_unguarded(path: &Path, mode: ParsingMode) -> Result<Content> {
    let ty = Probe::open(path)?.guess_file_type()?.file_type().context("unknown file type")?;
    let mut r = BufReader::new(File::open(path)?);
    let opts = ParseOptions::new().read_cover_art(false).parsing_mode(mode);
    let mut c = Content::default();
    macro_rules! file {
        ($ty:ty) => {{
            let f = <$ty>::read_from(&mut r, opts)?;
            c.duration(FileProperties::from(f.properties().clone()).duration());
            f
        }};
    }
    match ty {
        FileType::Flac => {
            let f = file!(FlacFile);
            if let Some(t) = f.vorbis_comments() {
                c.vorbis(t);
            }
            c.id3v2(f.id3v2());
        }
        FileType::Vorbis => {
            let f = file!(VorbisFile);
            c.vorbis(f.vorbis_comments());
        }
        FileType::Opus => {
            let f = file!(OpusFile);
            c.vorbis(f.vorbis_comments());
        }
        FileType::Speex => {
            let f = file!(SpeexFile);
            c.vorbis(f.vorbis_comments());
        }
        FileType::Mpeg => {
            let f = file!(MpegFile);
            c.id3v2(f.id3v2());
            c.ape(f.ape());
        }
        FileType::Mp4 => {
            let f = file!(Mp4File);
            c.ilst(f.ilst());
        }
        FileType::Mpc => {
            let f = file!(MpcFile);
            c.id3v2(f.id3v2());
            c.ape(f.ape());
        }
        FileType::Ape => {
            let f = file!(ApeFile);
            c.ape(f.ape());
        }
        FileType::WavPack => {
            let f = file!(WavPackFile);
            c.ape(f.ape());
        }
        other => bail!("unsupported format: {other:?}"),
    }
    Ok(c)
}
