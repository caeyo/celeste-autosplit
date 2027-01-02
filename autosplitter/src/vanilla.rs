use asr::{Address, PointerSize, Process};
use bytemuck::AnyBitPattern;

use crate::memory::Values;

#[derive(Clone, Copy)]
pub enum Root {
    CelesteInstance,
    SaveDataInstance,
}

#[derive(Clone, Copy)]
pub enum Type {
    String,
    AutoSplitterInfo,
    SaveData,
    LevelLoader,
    Session,
}

#[derive(Clone, Copy)]
pub enum Field {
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

pub trait Layout {
    fn pointer_size(&self) -> PointerSize;
    fn root(&self, process: &Process, root: Root) -> Option<Address>;
    fn object(&self, process: &Process, object: Address, expected: Type) -> Option<Vec<u8>>;
    fn offset(&self, field: Field) -> u64;
}

pub struct Vanilla {
    pub layout: Box<dyn Layout>,
}

impl Vanilla {
    pub fn read(&self, process: &Process) -> Option<Values> {
        let layout = &self.layout;
        let celeste = layout.root(process, Root::CelesteInstance)?;
        let info = self
            .reference(process, celeste, Field::AutoSplitterInfo)
            .and_then(|info| layout.object(process, info, Type::AutoSplitterInfo))?;
        let save = layout
            .root(process, Root::SaveDataInstance)
            .and_then(|save| {
                if save.is_null() {
                    Some(None)
                } else {
                    layout.object(process, save, Type::SaveData).map(Some)
                }
            });
        Some(Values {
            chapter: self.value(&info, Field::Chapter)?,
            mode: self.value(&info, Field::Mode)?,
            level: self.string(process, self.pointer(&info, Field::Level)?),
            timer_active: self.flag(&info, Field::TimerActive)?,
            chapter_started: self.flag(&info, Field::ChapterStarted)?,
            chapter_complete: self.flag(&info, Field::ChapterComplete)?,
            chapter_time: self.value(&info, Field::ChapterTime)?,
            chapter_strawberries: self.value(&info, Field::ChapterStrawberries)?,
            chapter_cassette: self.flag(&info, Field::ChapterCassette)?,
            chapter_heart: self.flag(&info, Field::ChapterHeart)?,
            file_time: self.value(&info, Field::FileTime)?,
            file_strawberries: self.value(&info, Field::FileStrawberries)?,
            file_cassettes: self.value(&info, Field::FileCassettes)?,
            file_hearts: self.value(&info, Field::FileHearts)?,
            deaths: save
                .as_ref()
                .and_then(Option::as_ref)
                .and_then(|save| self.value(save, Field::TotalDeaths)),
            starting_new_file: save.as_ref().and_then(|save| match save {
                None => Some(false),
                Some(save) => self
                    .value::<i64>(save, Field::SaveTime)
                    .map(|time| time == 0),
            }),
            reloading: self.reloading(process, celeste).unwrap_or(false),
            everest: None,
        })
    }

    fn reloading(&self, process: &Process, celeste: Address) -> Option<bool> {
        let layout = &self.layout;
        let scene = self.reference(process, celeste, Field::Scene)?;
        let loader = layout.object(process, scene, Type::LevelLoader)?;
        let session = self.pointer(&loader, Field::LevelLoaderSession)?;
        let session = layout.object(process, session, Type::Session)?;
        Some(!self.flag(&session, Field::SessionJustStarted)?)
    }

    fn string(&self, process: &Process, string: Address) -> Option<String> {
        let header = self.layout.object(process, string, Type::String)?;
        let len: i32 = self.value(&header, Field::StringLength)?;
        if !(0..=512).contains(&len) {
            return None;
        }
        if len == 0 {
            return Some(String::new());
        }
        let mut buf = vec![0u16; len as usize];
        process
            .read_into_slice(string + self.layout.offset(Field::StringChars), &mut buf)
            .ok()?;
        String::from_utf16(&buf).ok()
    }

    fn reference(&self, process: &Process, object: Address, field: Field) -> Option<Address> {
        let layout = &self.layout;
        process
            .read_pointer(object + layout.offset(field), layout.pointer_size())
            .ok()
    }

    fn value<T: AnyBitPattern>(&self, object: &[u8], field: Field) -> Option<T> {
        let start = self.layout.offset(field) as usize;
        object
            .get(start..start + size_of::<T>())
            .map(bytemuck::pod_read_unaligned)
    }

    fn flag(&self, object: &[u8], field: Field) -> Option<bool> {
        Some(self.value::<u8>(object, field)? != 0)
    }

    fn pointer(&self, object: &[u8], field: Field) -> Option<Address> {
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
