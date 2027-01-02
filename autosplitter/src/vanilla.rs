use asr::{Address, PointerSize, Process};
use bytemuck::AnyBitPattern;

use crate::{memory::Values, signatures::FoundLayout};

#[derive(Clone, Copy)]
pub enum Root {
    CelesteInstance,
    SaveDataInstance,
}

#[derive(Clone, Copy)]
pub enum GameType {
    String,
    AutoSplitterInfo,
    SaveData,
    LevelLoader,
    Session,
}

#[derive(Clone, Copy)]
pub enum GameField {
    StringLength,
    StringChars,
    Scene,
    AutoSplitterInfo,
    Chapter,
    Mode,
    Level,
    TimerActive,
    ChapterStarted,
    ChapterComplete,
    ChapterTime,
    ChapterStrawberries,
    ChapterCassette,
    ChapterHeart,
    FileTime,
    FileStrawberries,
    FileCassettes,
    FileHearts,
    TotalDeaths,
    SaveTime,
    LevelLoaderSession,
    SessionJustStarted,
}

pub enum Layout {
    V1_4(FoundLayout),
}

impl Layout {
    fn pointer_size(&self) -> PointerSize {
        match self {
            Self::V1_4(layout) => layout.pointer_size(),
        }
    }

    fn root(&self, process: &Process, root: Root) -> Option<Address> {
        match self {
            Self::V1_4(layout) => layout.root(process, root),
        }
    }

    fn object(&self, process: &Process, object: Address, expected: GameType) -> Option<Vec<u8>> {
        match self {
            Self::V1_4(layout) => layout.object(process, object, expected),
        }
    }

    fn offset(&self, field: GameField) -> u64 {
        match self {
            Self::V1_4(layout) => layout.offset(field),
        }
    }
}

pub struct Vanilla {
    pub layout: Layout,
}

impl Vanilla {
    pub fn read(&self, process: &Process) -> Option<Values> {
        let layout = &self.layout;
        let celeste = layout.root(process, Root::CelesteInstance)?;
        let info = self
            .reference(process, celeste, GameField::AutoSplitterInfo)
            .and_then(|info| layout.object(process, info, GameType::AutoSplitterInfo))?;
        let save = layout
            .root(process, Root::SaveDataInstance)
            .and_then(|save| {
                if save.is_null() {
                    Some(None)
                } else {
                    layout.object(process, save, GameType::SaveData).map(Some)
                }
            });
        Some(Values {
            chapter: self.value(&info, GameField::Chapter)?,
            mode: self.value(&info, GameField::Mode)?,
            level: self.string(process, self.pointer(&info, GameField::Level)?),
            timer_active: self.flag(&info, GameField::TimerActive)?,
            chapter_started: self.flag(&info, GameField::ChapterStarted)?,
            chapter_complete: self.flag(&info, GameField::ChapterComplete)?,
            chapter_time: self.value(&info, GameField::ChapterTime)?,
            chapter_strawberries: self.value(&info, GameField::ChapterStrawberries)?,
            chapter_cassette: self.flag(&info, GameField::ChapterCassette)?,
            chapter_heart: self.flag(&info, GameField::ChapterHeart)?,
            file_time: self.value(&info, GameField::FileTime)?,
            file_strawberries: self.value(&info, GameField::FileStrawberries)?,
            file_cassettes: self.value(&info, GameField::FileCassettes)?,
            file_hearts: self.value(&info, GameField::FileHearts)?,
            deaths: save
                .as_ref()
                .and_then(Option::as_ref)
                .and_then(|save| self.value(save, GameField::TotalDeaths)),
            starting_new_file: save.as_ref().and_then(|save| match save {
                None => Some(false),
                Some(save) => self
                    .value::<i64>(save, GameField::SaveTime)
                    .map(|time| time == 0),
            }),
            reloading: self.reloading(process, celeste).unwrap_or(false),
            everest: None,
        })
    }

    fn reloading(&self, process: &Process, celeste: Address) -> Option<bool> {
        let layout = &self.layout;
        let scene = self.reference(process, celeste, GameField::Scene)?;
        let loader = layout.object(process, scene, GameType::LevelLoader)?;
        let session = self.pointer(&loader, GameField::LevelLoaderSession)?;
        let session = layout.object(process, session, GameType::Session)?;
        Some(!self.flag(&session, GameField::SessionJustStarted)?)
    }

    fn string(&self, process: &Process, string: Address) -> Option<String> {
        let header = self.layout.object(process, string, GameType::String)?;
        let len: i32 = self.value(&header, GameField::StringLength)?;
        if !(0..=512).contains(&len) {
            return None;
        }
        if len == 0 {
            return Some(String::new());
        }
        let mut buf = vec![0u16; len as usize];
        process
            .read_into_slice(
                string + self.layout.offset(GameField::StringChars),
                &mut buf,
            )
            .ok()?;
        String::from_utf16(&buf).ok()
    }

    fn reference(&self, process: &Process, object: Address, field: GameField) -> Option<Address> {
        let layout = &self.layout;
        process
            .read_pointer(object + layout.offset(field), layout.pointer_size())
            .ok()
    }

    fn value<T: AnyBitPattern>(&self, object: &[u8], field: GameField) -> Option<T> {
        let start = self.layout.offset(field) as usize;
        object
            .get(start..start + size_of::<T>())
            .map(bytemuck::pod_read_unaligned)
    }

    fn flag(&self, object: &[u8], field: GameField) -> Option<bool> {
        Some(self.value::<u8>(object, field)? != 0)
    }

    fn pointer(&self, object: &[u8], field: GameField) -> Option<Address> {
        let layout = &self.layout;
        pointer(object, layout.offset(field), layout.pointer_size())
    }
}

pub fn pointer(object: &[u8], offset: u64, size: PointerSize) -> Option<Address> {
    let start = offset as usize;
    object.get(start..start + size as usize).map(address)
}

pub fn address(bytes: &[u8]) -> Address {
    let mut value = [0; 8];
    value[..bytes.len()].copy_from_slice(bytes);
    Address::new(u64::from_le_bytes(value))
}
