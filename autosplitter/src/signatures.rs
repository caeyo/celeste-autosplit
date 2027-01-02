use core::{iter, slice};

use asr::{
    deep_pointer::DeepPointer, signature::Signature, Address, MemoryRangeFlags, PointerSize,
    Process,
};

use crate::vanilla::{address, pointer, Layout, ObjectField, ObjectType, Root, Vanilla};

const WINDOW: u64 = 256;

struct Pattern {
    before: &'static [Option<u8>],
    width: usize,
    after: &'static [Option<u8>],
}

struct Anchor {
    signature: &'static str,
    references: &'static [Pattern],
}

struct CodePatterns {
    celeste_instance: Anchor,
    auto_splitter_info_store: Pattern,
    save_data_instance: Anchor,
}

struct FixedLayout {
    pointer_size: PointerSize,
    type_size_path: &'static [u64],
    size_before_object: u32,
    size: fn(ObjectType) -> u32,
    offset: fn(ObjectField, u64) -> u64,
}

const CLR32: FixedLayout = FixedLayout {
    pointer_size: PointerSize::Bit32,
    type_size_path: &[0x4],
    size_before_object: 0x4,
    size: |expected| match expected {
        ObjectType::String => 0xe,
        ObjectType::AutoSplitterInfo => 0x3c,
        ObjectType::SaveData => 0x80,
        ObjectType::LevelLoader => 0x4c,
        ObjectType::Session => 0x8c,
    },
    offset: |field, info| match field {
        ObjectField::StringLength => 0x4,
        ObjectField::StringChars => 0x8,
        ObjectField::Scene => info - 0x14,
        ObjectField::AutoSplitterInfo => info,
        ObjectField::Chapter => 0x18,
        ObjectField::Mode => 0x1c,
        ObjectField::Level => 0x14,
        ObjectField::TimerActive => 0x30,
        ObjectField::ChapterStarted => 0x31,
        ObjectField::ChapterComplete => 0x32,
        ObjectField::ChapterTime => 0x4,
        ObjectField::ChapterStrawberries => 0x20,
        ObjectField::ChapterCassette => 0x33,
        ObjectField::ChapterHeart => 0x34,
        ObjectField::FileTime => 0xc,
        ObjectField::FileStrawberries => 0x24,
        ObjectField::FileCassettes => 0x28,
        ObjectField::FileHearts => 0x2c,
        ObjectField::TotalDeaths => 0x30,
        ObjectField::SaveTime => 0x4,
        ObjectField::LevelLoaderSession => 0x30,
        ObjectField::SessionJustStarted => 0x6a,
    },
};

const CLR32_PATTERNS: CodePatterns = CodePatterns {
    celeste_instance: Anchor {
        signature: "68 38 04 00 00 68 c0 03 00 00 68 1c 02 00 00 ff 35",
        references: &[Pattern {
            before: &[Some(0x8d), Some(0x15)],
            width: 4,
            after: &[Some(0xe8)],
        }],
    },
    auto_splitter_info_store: Pattern {
        before: &[Some(0x8d), Some(0x96)],
        width: 4,
        after: &[Some(0xe8)],
    },
    save_data_instance: Anchor {
        signature: "75 06 33 c9 33 d2 eb 09 8b 47 2c 8b 48 04 8b 50 08 89 4e 04 89 56 08",
        references: &[Pattern {
            before: &[Some(0x8b), Some(0x0d)],
            width: 4,
            after: &[Some(0x85), Some(0xc9)],
        }],
    },
};

const MONO64: FixedLayout = FixedLayout {
    pointer_size: PointerSize::Bit64,
    type_size_path: &[0x0, 0x1c],
    size_before_object: 0x0,
    size: |expected| match expected {
        ObjectType::String => 0x18,
        ObjectType::AutoSplitterInfo => 0x50,
        ObjectType::SaveData => 0xb0,
        ObjectType::LevelLoader => 0x88,
        ObjectType::Session => 0xd0,
    },
    offset: |field, info| match field {
        ObjectField::StringLength => 0x10,
        ObjectField::StringChars => 0x14,
        ObjectField::Scene => info - 0x20,
        ObjectField::AutoSplitterInfo => info,
        ObjectField::Chapter => 0x18,
        ObjectField::Mode => 0x1c,
        ObjectField::Level => 0x10,
        ObjectField::TimerActive => 0x20,
        ObjectField::ChapterStarted => 0x21,
        ObjectField::ChapterComplete => 0x22,
        ObjectField::ChapterTime => 0x28,
        ObjectField::ChapterStrawberries => 0x30,
        ObjectField::ChapterCassette => 0x34,
        ObjectField::ChapterHeart => 0x35,
        ObjectField::FileTime => 0x38,
        ObjectField::FileStrawberries => 0x40,
        ObjectField::FileCassettes => 0x44,
        ObjectField::FileHearts => 0x48,
        ObjectField::TotalDeaths => 0x80,
        ObjectField::SaveTime => 0x50,
        ObjectField::LevelLoaderSession => 0x60,
        ObjectField::SessionJustStarted => 0xce,
    },
};

const MONO64_PATTERNS: CodePatterns = CodePatterns {
    celeste_instance: Anchor {
        signature: "be 80 07 00 00 ba 38 04 00 00 b9 c0 03 00 00 41 b8 1c 02 00 00",
        references: &[
            Pattern {
                before: &[Some(0xb8)],
                width: 4,
                after: &[Some(0x4c), Some(0x89), Some(0x38)],
            },
            Pattern {
                before: &[Some(0x48), Some(0xb8)],
                width: 8,
                after: &[Some(0x4c), Some(0x89), Some(0x38)],
            },
        ],
    },
    auto_splitter_info_store: Pattern {
        before: &[Some(0x49), Some(0x8d), Some(0x87)],
        width: 4,
        after: &[],
    },
    save_data_instance: Anchor {
        signature: "75 04 33 ed eb 0b 49 8b 46 58 48 8b a8 98 00 00 00 49 89 6c 24 28",
        references: &[
            Pattern {
                before: &[Some(0x48), Some(0x8b), Some(0x04), Some(0x25)],
                width: 4,
                after: &[],
            },
            Pattern {
                before: &[Some(0x48), Some(0xb8)],
                width: 8,
                after: &[Some(0x48), Some(0x8b), Some(0x00)],
            },
        ],
    },
};

struct FoundLayout {
    fixed: &'static FixedLayout,
    instance: Address,
    info: u64,
    save_data: Address,
}

impl Layout for FoundLayout {
    fn pointer_size(&self) -> PointerSize {
        self.fixed.pointer_size
    }

    fn root(&self, process: &Process, root: Root) -> Option<Address> {
        let slot = match root {
            Root::CelesteInstance => self.instance,
            Root::SaveDataInstance => self.save_data,
        };
        process.read_pointer(slot, self.fixed.pointer_size).ok()
    }

    fn object(&self, process: &Process, object: Address, expected: ObjectType) -> Option<Vec<u8>> {
        let fixed = self.fixed;
        let size = (fixed.size)(expected);
        let len = size - fixed.size_before_object;
        let bytes = process.read_vec::<u8>(object, len as usize).ok()?;
        let type_pointer = pointer(&bytes, 0, fixed.pointer_size)?;
        let type_size: u32 = process
            .read_pointer_path(type_pointer, fixed.pointer_size, fixed.type_size_path)
            .ok()?;
        (type_size == size).then_some(bytes)
    }

    fn offset(&self, field: ObjectField) -> u64 {
        (self.fixed.offset)(field, self.info)
    }
}

type Scan = fn(&Process, (Address, u64)) -> Vec<Address>;

macro_rules! scan {
    ($anchor:expr) => {
        |process, range| {
            static SIGNATURE: Signature<{ pattern_len($anchor.signature) }> =
                Signature::new($anchor.signature);
            signature_ends(&SIGNATURE, process, range)
        }
    };
}

struct Runtime {
    oses: &'static [&'static str],
    layout: &'static FixedLayout,
    patterns: &'static CodePatterns,
    scan_instance: Scan,
    scan_save_data: Scan,
}

const RUNTIMES: &[Runtime] = &[
    Runtime {
        oses: &["windows"],
        layout: &CLR32,
        patterns: &CLR32_PATTERNS,
        scan_instance: scan!(CLR32_PATTERNS.celeste_instance),
        scan_save_data: scan!(CLR32_PATTERNS.save_data_instance),
    },
    Runtime {
        oses: &["linux", "macos"],
        layout: &MONO64,
        patterns: &MONO64_PATTERNS,
        scan_instance: scan!(MONO64_PATTERNS.celeste_instance),
        scan_save_data: scan!(MONO64_PATTERNS.save_data_instance),
    },
];

const fn pattern_len(signature: &str) -> usize {
    (signature.len() + 1) / 3
}

fn signature_ends<const N: usize>(
    signature: &Signature<N>,
    process: &Process,
    range: (Address, u64),
) -> Vec<Address> {
    signature
        .scan_iter(process, range)
        .map(|start| start + N as u64)
        .collect()
}

fn find_instance(process: &Process, runtime: &Runtime) -> Option<(Address, u64)> {
    let patterns = runtime.patterns;
    let signature_len = pattern_len(patterns.celeste_instance.signature) as u64;
    let references = patterns.celeste_instance.references;
    let store = slice::from_ref(&patterns.auto_splitter_info_store);
    scan_executable(process, |region| {
        (runtime.scan_instance)(process, region)
            .into_iter()
            .find_map(|code| {
                let slot = search(process, region, code, Side::After, references)?;
                let signature = Address::new(code.value() - signature_len);
                let info = search(process, region, signature, Side::Before, store)?.value();
                runtime
                    .layout
                    .has_info(process, slot, info)
                    .then_some((slot, info))
            })
    })
}

fn find_save_data(process: &Process, runtime: &Runtime) -> Option<Address> {
    let references = runtime.patterns.save_data_instance.references;
    scan_executable(process, |region| {
        (runtime.scan_save_data)(process, region)
            .into_iter()
            .find_map(|code| search(process, region, code, Side::After, references))
    })
}

#[derive(Clone, Copy)]
enum Side {
    After,
    Before,
}

fn search(
    process: &Process,
    (region, size): (Address, u64),
    edge: Address,
    side: Side,
    patterns: &[Pattern],
) -> Option<Address> {
    let (start, len) = match side {
        Side::After => (edge, WINDOW.min(region.value() + size - edge.value())),
        Side::Before => {
            let len = WINDOW.min(edge.value() - region.value());
            (Address::new(edge.value() - len), len)
        }
    };
    let code = process.read_vec::<u8>(start, len as usize).ok()?;
    let found = |at: usize| {
        patterns
            .iter()
            .find_map(|pattern| match_pattern(pattern, &code[at..]))
    };
    match side {
        Side::After => (0..code.len()).find_map(found),
        Side::Before => (0..code.len()).rev().find_map(found),
    }
}

impl FixedLayout {
    fn field(&self, slot: Address, field: u64) -> DeepPointer<2> {
        DeepPointer::new(slot, self.pointer_size, &[0, field])
    }

    fn has_info(&self, process: &Process, slot: Address, info: u64) -> bool {
        let Ok(field) = self.field(slot, info).deref_offsets(process) else {
            return false;
        };
        process
            .read_pointer(field, self.pointer_size)
            .is_ok_and(|object| !object.is_null())
    }
}

fn match_pattern(pattern: &Pattern, code: &[u8]) -> Option<Address> {
    let (before, code) = code.split_at_checked(pattern.before.len())?;
    let (value, after) = code.split_at_checked(pattern.width)?;
    let matches = |expected: &[Option<u8>], actual: &[u8]| {
        actual.len() >= expected.len()
            && iter::zip(expected, actual)
                .all(|(expected, actual)| expected.is_none_or(|expected| expected == *actual))
    };
    if !matches(pattern.before, before) || !matches(pattern.after, after) {
        return None;
    }
    Some(address(value))
}

fn scan_executable<T>(
    process: &Process,
    mut scan: impl FnMut((Address, u64)) -> Option<T>,
) -> Option<T> {
    for region in process.memory_ranges() {
        let Ok(flags) = region.flags() else {
            continue;
        };
        if !flags.contains(MemoryRangeFlags::EXECUTE) {
            continue;
        }
        let Ok(range) = region.range() else {
            continue;
        };
        if let Some(found) = scan(range) {
            return Some(found);
        }
    }
    None
}

pub fn find(process: &Process) -> Option<Vanilla> {
    let os = asr::get_os().ok()?;
    let runtime = RUNTIMES
        .iter()
        .find(|runtime| runtime.oses.contains(&os.as_str()))?;
    let (instance, info) = find_instance(process, runtime)?;
    let save_data = find_save_data(process, runtime)?;
    Some(Vanilla {
        layout: Box::new(FoundLayout {
            fixed: runtime.layout,
            instance,
            info,
            save_data,
        }),
    })
}
