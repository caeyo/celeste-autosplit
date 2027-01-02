use core::mem::offset_of;

use asr::{Address, Process};
use bytemuck::{Pod, Zeroable};

use crate::memory::{EverestValues, Values};

pub const MAGIC_BYTES: [u8; 20] = *b"EVERESTAUTOSPLIT\xf0\xf1\xf2\xf3";
pub const CURRENT_VERSION: u8 = 3;
pub const UPDATING_VERSION: u8 = 0xff;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct CoreAutoSplitterInfo {
    pub magic: [u8; 20],
    pub celeste_version_major: u8,
    pub celeste_version_minor: u8,
    pub celeste_version_build: u8,
    pub info_version: u8,
    pub everest_version_str_ptr: u64,
    pub level_set_str_ptr: u64,
    pub chapter_sid_str_ptr: u64,
    pub chapter_id: i32,
    pub chapter_mode: i32,
    pub room_name_str_ptr: u64,
    pub chapter_time: i64,
    pub chapter_strawberries: i32,
    pub chapter_flags: u32,
    pub file_time: i64,
    pub file_strawberries: i32,
    pub file_golden_strawberries: i32,
    pub file_cassettes: i32,
    pub file_hearts: i32,
    pub file_flags: u32,
    pub padding: [u8; 4],
}

pub const INFO_VERSION: u64 = offset_of!(CoreAutoSplitterInfo, info_version) as u64;

const _: () = {
    assert!(size_of::<CoreAutoSplitterInfo>() == 0x70);
    assert!(offset_of!(CoreAutoSplitterInfo, magic) == 0x00);
    assert!(offset_of!(CoreAutoSplitterInfo, celeste_version_major) == 0x14);
    assert!(offset_of!(CoreAutoSplitterInfo, celeste_version_minor) == 0x15);
    assert!(offset_of!(CoreAutoSplitterInfo, celeste_version_build) == 0x16);
    assert!(offset_of!(CoreAutoSplitterInfo, info_version) == 0x17);
    assert!(offset_of!(CoreAutoSplitterInfo, everest_version_str_ptr) == 0x18);
    assert!(offset_of!(CoreAutoSplitterInfo, level_set_str_ptr) == 0x20);
    assert!(offset_of!(CoreAutoSplitterInfo, chapter_sid_str_ptr) == 0x28);
    assert!(offset_of!(CoreAutoSplitterInfo, chapter_id) == 0x30);
    assert!(offset_of!(CoreAutoSplitterInfo, chapter_mode) == 0x34);
    assert!(offset_of!(CoreAutoSplitterInfo, room_name_str_ptr) == 0x38);
    assert!(offset_of!(CoreAutoSplitterInfo, chapter_time) == 0x40);
    assert!(offset_of!(CoreAutoSplitterInfo, chapter_strawberries) == 0x48);
    assert!(offset_of!(CoreAutoSplitterInfo, chapter_flags) == 0x4c);
    assert!(offset_of!(CoreAutoSplitterInfo, file_time) == 0x50);
    assert!(offset_of!(CoreAutoSplitterInfo, file_strawberries) == 0x58);
    assert!(offset_of!(CoreAutoSplitterInfo, file_golden_strawberries) == 0x5c);
    assert!(offset_of!(CoreAutoSplitterInfo, file_cassettes) == 0x60);
    assert!(offset_of!(CoreAutoSplitterInfo, file_hearts) == 0x64);
    assert!(offset_of!(CoreAutoSplitterInfo, file_flags) == 0x68);
    assert!(offset_of!(CoreAutoSplitterInfo, padding) == 0x6c);
};

pub const CHAPTER_STARTED: u32 = 1 << 0;
pub const CHAPTER_COMPLETE: u32 = 1 << 1;
pub const CHAPTER_CASSETTE: u32 = 1 << 2;
pub const CHAPTER_HEART: u32 = 1 << 3;
pub const GRABBED_GOLDEN: u32 = 1 << 4;
pub const TIMER_ACTIVE: u32 = 1 << 31;

pub const IS_DEBUG: u32 = 1 << 0;
pub const ASSIST_MODE: u32 = 1 << 1;
pub const VARIANTS_MODE: u32 = 1 << 2;
pub const STARTING_NEW_FILE: u32 = 1 << 30;
pub const FILE_ACTIVE: u32 = 1 << 31;

pub struct Everest {
    pub info: Address,
}

impl Everest {
    pub fn read(&self, process: &Process) -> Option<Values> {
        let info: CoreAutoSplitterInfo = process.read(self.info).ok()?;
        let version: u8 = process.read(self.info + INFO_VERSION).ok()?;
        if info.info_version == UPDATING_VERSION || version == UPDATING_VERSION {
            return None;
        }
        let string = |ptr| read_string(process, ptr);
        let chapter = |flag| info.chapter_flags & flag != 0;
        let file = |flag| info.file_flags & flag != 0;
        Some(Values {
            chapter: info.chapter_id,
            mode: info.chapter_mode,
            level: string(info.room_name_str_ptr),
            timer_active: chapter(TIMER_ACTIVE),
            chapter_started: chapter(CHAPTER_STARTED),
            chapter_complete: chapter(CHAPTER_COMPLETE),
            chapter_time: info.chapter_time,
            chapter_strawberries: info.chapter_strawberries,
            chapter_cassette: chapter(CHAPTER_CASSETTE),
            chapter_heart: chapter(CHAPTER_HEART),
            file_time: info.file_time,
            file_strawberries: info.file_strawberries,
            file_cassettes: info.file_cassettes,
            file_hearts: info.file_hearts,
            deaths: None,
            starting_new_file: Some(file(STARTING_NEW_FILE)),
            reloading: false,
            everest: Some(EverestValues {
                file_golden_strawberries: info.file_golden_strawberries,
                grabbed_golden: chapter(GRABBED_GOLDEN),
                level_set: string(info.level_set_str_ptr),
                chapter_sid: string(info.chapter_sid_str_ptr),
                is_debug: file(IS_DEBUG),
                assist_mode: file(ASSIST_MODE),
                variants_mode: file(VARIANTS_MODE),
                file_active: file(FILE_ACTIVE),
            }),
        })
    }
}

fn read_string(process: &Process, ptr: u64) -> Option<String> {
    if ptr == 0 {
        return Some(String::new());
    }
    let len: u16 = process.read(ptr - 2).ok()?;
    if len == 0 {
        return Some(String::new());
    }
    if len > 512 {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    process.read_into_slice(ptr, &mut buf).ok()?;
    String::from_utf8(buf).ok()
}
