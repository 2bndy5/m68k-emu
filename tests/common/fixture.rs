//! Reads the `.json.bin` single-step fixtures completely.
//!
//! `tests/single-step-assets/decode.py` is the reference for the format.

use std::{fs, path::PathBuf};

const FILE_MAGIC: u32 = 0x1A3F_5D71;
const CASE_MAGIC: u32 = 0xABC1_2367;
const NAME_MAGIC: u32 = 0x89AB_CDEF;
const STATE_MAGIC: u32 = 0x0123_4567;
const ACTIVITY_MAGIC: u32 = 0x4567_89AB;
const EXTENSION: &str = ".json.bin";

/// One instruction, with the machine before and after it.
#[derive(Debug, Clone)]
pub struct Case {
    pub name: String,
    pub initial: State,
    pub last: State,
    pub clocks: u32,
    pub activity: Vec<Activity>,
}

#[derive(Debug, Clone)]
pub struct State {
    pub data: [u32; 8],
    pub addr: [u32; 7],
    pub usp: u32,
    pub ssp: u32,
    pub sr: u16,
    /// The fixture's `m_au`: the next prefetch address.
    pub prefetch_address: u32,
    pub prefetch: [u16; 2],
    /// Words of RAM by even address.
    pub ram: Vec<(u32, u16)>,
}

/// What the CPU did on the bus, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
    Idle(u32),
    Access {
        write: bool,
        address: u32,
        function_code: u8,
        upper: bool,
        lower: bool,
        data: u16,
    },
    /// An access to an odd address, which never reaches the bus (`re` or `we`).
    FaultedAccess {
        write: bool,
        address: u32,
        function_code: u8,
    },
}

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/single-step-assets/v1")
}

/// The names of all fixture files without their extension, sorted.
pub fn all_file_stems() -> Vec<String> {
    let mut stems: Vec<String> = fs::read_dir(directory())
        .expect("run `git submodule update --init tests/single-step-assets`")
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(EXTENSION).map(str::to_owned)
        })
        .collect();
    stems.sort();
    stems
}

/// Loads every case of one file, such as `ADD.w`.
pub fn load(file_stem: &str) -> Vec<Case> {
    let path = directory().join(format!("{file_stem}{EXTENSION}"));
    let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut reader = Reader { rest: &bytes };
    reader.expect_magic(FILE_MAGIC);
    let count = reader.u32();
    let cases = (0..count).map(|_| reader.case()).collect();
    assert!(reader.rest.is_empty(), "{file_stem}: trailing bytes");
    cases
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let (head, tail) = self.rest.split_first_chunk().expect("truncated fixture");
        self.rest = tail;
        *head
    }

    fn u8(&mut self) -> u8 {
        self.bytes::<1>()[0]
    }

    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.bytes())
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.bytes())
    }

    /// A 16-bit value stored in 32 bits.
    fn wide_u16(&mut self) -> u16 {
        u16::try_from(self.u32()).unwrap()
    }

    fn expect_magic(&mut self, magic: u32) {
        assert_eq!(self.u32(), magic, "wrong block type");
    }

    /// Skips a block's byte count and checks its type.
    fn block(&mut self, magic: u32) {
        let _byte_count = self.u32();
        self.expect_magic(magic);
    }

    fn case(&mut self) -> Case {
        self.block(CASE_MAGIC);
        let name = self.name();
        let initial = self.state();
        let last = self.state();
        self.block(ACTIVITY_MAGIC);
        let clocks = self.u32();
        let count = self.u32();
        let activity = (0..count).map(|_| self.activity()).collect();
        Case {
            name,
            initial,
            last,
            clocks,
            activity,
        }
    }

    fn name(&mut self) -> String {
        self.block(NAME_MAGIC);
        let length = self.u32() as usize;
        let (name, rest) = self.rest.split_at(length);
        self.rest = rest;
        String::from_utf8(name.to_vec()).unwrap()
    }

    fn state(&mut self) -> State {
        self.block(STATE_MAGIC);
        State {
            data: std::array::from_fn(|_| self.u32()),
            addr: std::array::from_fn(|_| self.u32()),
            usp: self.u32(),
            ssp: self.u32(),
            sr: self.wide_u16(),
            prefetch_address: self.u32(),
            prefetch: std::array::from_fn(|_| self.wide_u16()),
            ram: {
                let count = self.u32();
                (0..count).map(|_| (self.u32(), self.u16())).collect()
            },
        }
    }

    fn activity(&mut self) -> Activity {
        let kind = self.u8();
        let clocks = self.u32();
        if kind == 0 {
            return Activity::Idle(clocks);
        }
        assert_eq!(clocks, 4, "unexpected access length");
        let function_code = self.u32() as u8;
        let address = self.u32();
        let data = self.wide_u16();
        let upper = self.u32() == 1;
        let lower = self.u32() == 1;
        match kind {
            1 | 2 => Activity::Access {
                write: kind == 1,
                address,
                function_code,
                upper,
                lower,
                data,
            },
            4 | 5 => Activity::FaultedAccess {
                write: kind == 5,
                address,
                function_code,
            },
            _ => panic!("unknown activity kind {kind}"),
        }
    }
}
