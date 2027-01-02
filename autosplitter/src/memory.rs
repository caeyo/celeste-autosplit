use asr::{future::retry, Process};

use crate::{
    everest::{self, Everest},
    signatures,
    vanilla::Vanilla,
};

pub struct Values {
    pub chapter: i32,
    pub mode: i32,
    pub level: Option<String>,
    pub timer_active: bool,
    pub chapter_started: bool,
    pub chapter_complete: bool,
    pub chapter_time: i64,
    pub chapter_strawberries: i32,
    pub chapter_cassette: bool,
    pub chapter_heart: bool,
    pub file_time: i64,
    pub file_strawberries: i32,
    pub file_cassettes: i32,
    pub file_hearts: i32,
    pub deaths: Option<i32>,
    pub starting_new_file: Option<bool>,
    pub reloading: bool,
    pub everest: Option<EverestValues>,
}

pub struct EverestValues {
    pub file_golden_strawberries: i32,
    pub grabbed_golden: bool,
    pub level_set: Option<String>,
    pub chapter_sid: Option<String>,
    pub is_debug: bool,
    pub assist_mode: bool,
    pub variants_mode: bool,
    pub file_active: bool,
}

pub enum GameState {
    Vanilla(Vanilla),
    Everest(Everest),
}

impl GameState {
    pub fn read(&self, process: &Process) -> Option<Values> {
        match self {
            Self::Vanilla(vanilla) => vanilla.read(process),
            Self::Everest(everest) => everest.read(process),
        }
    }
}

const PROCESS_NAMES: &[&str] = &[
    "Celeste.bin.x86_64",
    "Celeste.bin.x86",
    "Celeste.exe",
    "Celeste",
];

pub async fn wait_attach() -> Process {
    retry(|| PROCESS_NAMES.iter().find_map(|&name| Process::attach(name))).await
}

#[derive(Clone, Copy, PartialEq)]
pub enum Failure {
    NotFound,
    EverestVersion(u8),
}

fn init_everest(process: &Process) -> Result<GameState, Failure> {
    let mut failure = Failure::NotFound;
    for region in process.memory_ranges() {
        let Ok(base) = region.address() else {
            continue;
        };
        let Ok(info) = process.read::<everest::CoreAutoSplitterInfo>(base) else {
            continue;
        };
        if info.magic != everest::MAGIC_BYTES {
            continue;
        }
        match info.info_version {
            everest::CURRENT_VERSION => return Ok(GameState::Everest(Everest { info: base })),
            everest::UPDATING_VERSION => {}
            version => failure = Failure::EverestVersion(version),
        }
    }
    Err(failure)
}

fn init_vanilla(process: &Process) -> Option<GameState> {
    signatures::find(process).map(GameState::Vanilla)
}

pub fn init(process: &Process) -> Result<GameState, Failure> {
    init_everest(process).or_else(|failure| init_vanilla(process).ok_or(failure))
}
