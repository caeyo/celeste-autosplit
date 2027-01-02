use asr::{Address, PointerSize, Process};
use bytemuck::AnyBitPattern;

use crate::memory::Values;

#[derive(Clone, Copy)]
pub enum Root {
    CelesteInstance,
    SaveDataInstance,
}

#[derive(Clone, Copy)]
pub enum ObjectType {
    String,
    AutoSplitterInfo,
    SaveData,
    LevelLoader,
    Session,
}

#[derive(Clone, Copy)]
pub enum ObjectField {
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
    fn object(&self, process: &Process, object: Address, expected: ObjectType) -> Option<Vec<u8>>;
    fn offset(&self, field: ObjectField) -> u64;
}

pub struct Vanilla {
    pub layout: Box<dyn Layout>,
}

impl Vanilla {
    pub fn read(&self, process: &Process) -> Option<Values> {
        let layout = &self.layout;
        let celeste = layout.root(process, Root::CelesteInstance)?;
        let info = self
            .reference(process, celeste, ObjectField::AutoSplitterInfo)
            .and_then(|info| layout.object(process, info, ObjectType::AutoSplitterInfo))?;
        let save = layout
            .root(process, Root::SaveDataInstance)
            .and_then(|save| {
                if save.is_null() {
                    Some(None)
                } else {
                    layout.object(process, save, ObjectType::SaveData).map(Some)
                }
            });
        Some(Values {
            chapter: self.value(&info, ObjectField::Chapter)?,
            mode: self.value(&info, ObjectField::Mode)?,
            level: self.string(process, self.pointer(&info, ObjectField::Level)?),
            timer_active: self.flag(&info, ObjectField::TimerActive)?,
            chapter_started: self.flag(&info, ObjectField::ChapterStarted)?,
            chapter_complete: self.flag(&info, ObjectField::ChapterComplete)?,
            chapter_time: self.value(&info, ObjectField::ChapterTime)?,
            chapter_strawberries: self.value(&info, ObjectField::ChapterStrawberries)?,
            chapter_cassette: self.flag(&info, ObjectField::ChapterCassette)?,
            chapter_heart: self.flag(&info, ObjectField::ChapterHeart)?,
            file_time: self.value(&info, ObjectField::FileTime)?,
            file_strawberries: self.value(&info, ObjectField::FileStrawberries)?,
            file_cassettes: self.value(&info, ObjectField::FileCassettes)?,
            file_hearts: self.value(&info, ObjectField::FileHearts)?,
            deaths: save
                .as_ref()
                .and_then(Option::as_ref)
                .and_then(|save| self.value(save, ObjectField::TotalDeaths)),
            starting_new_file: save.as_ref().and_then(|save| match save {
                None => Some(false),
                Some(save) => self
                    .value::<i64>(save, ObjectField::SaveTime)
                    .map(|time| time == 0),
            }),
            reloading: self.reloading(process, celeste).unwrap_or(false),
            everest: None,
        })
    }

    fn reloading(&self, process: &Process, celeste: Address) -> Option<bool> {
        let layout = &self.layout;
        let scene = self.reference(process, celeste, ObjectField::Scene)?;
        let loader = layout.object(process, scene, ObjectType::LevelLoader)?;
        let session = self.pointer(&loader, ObjectField::LevelLoaderSession)?;
        let session = layout.object(process, session, ObjectType::Session)?;
        Some(!self.flag(&session, ObjectField::SessionJustStarted)?)
    }

    fn string(&self, process: &Process, string: Address) -> Option<String> {
        let header = self.layout.object(process, string, ObjectType::String)?;
        let len: i32 = self.value(&header, ObjectField::StringLength)?;
        if !(0..=512).contains(&len) {
            return None;
        }
        if len == 0 {
            return Some(String::new());
        }
        let mut buf = vec![0u16; len as usize];
        process
            .read_into_slice(
                string + self.layout.offset(ObjectField::StringChars),
                &mut buf,
            )
            .ok()?;
        String::from_utf16(&buf).ok()
    }

    fn reference(&self, process: &Process, object: Address, field: ObjectField) -> Option<Address> {
        let layout = &self.layout;
        process
            .read_pointer(object + layout.offset(field), layout.pointer_size())
            .ok()
    }

    fn value<T: AnyBitPattern>(&self, object: &[u8], field: ObjectField) -> Option<T> {
        let start = self.layout.offset(field) as usize;
        object
            .get(start..start + size_of::<T>())
            .map(bytemuck::pod_read_unaligned)
    }

    fn flag(&self, object: &[u8], field: ObjectField) -> Option<bool> {
        Some(self.value::<u8>(object, field)? != 0)
    }

    fn pointer(&self, object: &[u8], field: ObjectField) -> Option<Address> {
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
