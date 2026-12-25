use bitfield_struct::bitfield;

use crate::instruction::Size;
use crate::state::SNAPSHOT_LENGTH;

/// The registers that a program can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Registers {
    /// Data Registers (D0 - D7)
    pub(crate) data: [u32; 8],

    /// Address Registers (A0 - A6)
    pub(crate) addr: [u32; 7],

    /// User Stack Pointer
    pub(crate) usp: u32,

    /// Supervisor Stack Pointer
    pub(crate) ssp: u32,

    /// Status Register
    pub(crate) status: StatusRegister,

    /// Program Counter
    pub(crate) pc: u32,

    /// Vector Base Register
    pub(crate) vector_base: u32,
}

#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct StatusRegister {
    /// System Byte
    #[bits(8)]
    pub sys: SystemByte,

    /// Condition Code Register
    #[bits(8)]
    pub ccr: ControlCodeRegister,
}

impl StatusRegister {
    pub const MASK_68000: u16 = 0xA71F;

    pub fn from_bits_68000(value: u16) -> Self {
        Self::from_bits(value & Self::MASK_68000)
    }
}

#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct ControlCodeRegister {
    #[bits(3)]
    _unused: u8,
    pub extend: bool,
    pub negate: bool,
    pub zero: bool,
    pub overflow: bool,
    pub carry: bool,
}

#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct SystemByte {
    pub trace_mode: bool,
    _unused: bool,
    pub supervisor_state: bool,
    #[bits(2)]
    _unused2: u8,
    #[bits(3)]
    pub interrupt_mask: u8,
}

impl ControlCodeRegister {
    pub(crate) const MASK: u8 = 0x1F;

    pub(crate) fn from_masked_bits(value: u8) -> Self {
        Self::from_bits(value & Self::MASK)
    }

    pub(crate) fn or_immediate(previous: Self, immediate: u8) -> Self {
        Self::from_masked_bits(previous.into_bits() | immediate)
    }

    pub(crate) fn and_immediate(previous: Self, immediate: u8) -> Self {
        Self::from_masked_bits(previous.into_bits() & immediate)
    }

    pub(crate) fn xor_immediate(previous: Self, immediate: u8) -> Self {
        Self::from_masked_bits(previous.into_bits() ^ immediate)
    }

    pub(crate) fn for_nbcd(previous: Self, result: u8, carry: bool, overflow: bool) -> Self {
        let mut ccr = previous
            .with_negate((result & 0x80) != 0)
            .with_overflow(overflow)
            .with_carry(carry)
            .with_extend(carry);

        if result != 0 {
            ccr = ccr.with_zero(false);
        }

        ccr
    }

    /// Builds the condition-code flags for an addition result.
    ///
    /// This computes the N, Z, V, C, and X flags from `destination + source`
    /// for the provided operand `size`.
    pub(crate) fn for_add(destination: u32, source: u32, result: u32, size: &Size) -> Self {
        let mask = size.mask();
        let sign = size.sign_bit_mask();
        let lhs = destination & mask;
        let rhs = source & mask;
        let sum = lhs as u64 + rhs as u64;
        let carry = sum > mask as u64;
        let overflow = ((!(lhs ^ rhs) & (lhs ^ result)) & sign) != 0;

        Self::new()
            .with_negate((result & sign) != 0)
            .with_zero((result & mask) == 0)
            .with_overflow(overflow)
            .with_carry(carry)
            .with_extend(carry)
    }

    /// Builds the condition-code flags for a subtraction result.
    ///
    /// This computes the N, Z, V, C, and X flags from `destination - source`
    /// for the provided operand `size`.
    pub(crate) fn for_sub(destination: u32, source: u32, result: u32, size: &Size) -> Self {
        let mask = size.mask();
        let sign = size.sign_bit_mask();
        let lhs = destination & mask;
        let rhs = source & mask;
        let borrow = rhs > lhs;
        let overflow = (((lhs ^ rhs) & (lhs ^ result)) & sign) != 0;

        Self::new()
            .with_negate((result & sign) != 0)
            .with_zero((result & mask) == 0)
            .with_overflow(overflow)
            .with_carry(borrow)
            .with_extend(borrow)
    }

    /// Builds condition-code flags for logical-style operations.
    ///
    /// This updates N and Z from `result` for the provided operand `size`,
    /// clears V and C, and preserves X from `previous`.
    pub(crate) fn for_logic(previous: Self, result: u32, size: &Size) -> Self {
        previous
            .with_negate((result & size.sign_bit_mask()) != 0)
            .with_zero((result & size.mask()) == 0)
            .with_overflow(false)
            .with_carry(false)
    }

    /// Builds condition-code flags for compare-style subtraction.
    ///
    /// This computes N, Z, V, and C from `destination - source` for the
    /// provided operand `size`, and preserves X from `previous`.
    pub(crate) fn for_compare(
        previous: Self,
        destination: u32,
        source: u32,
        result: u32,
        size: &Size,
    ) -> Self {
        let mask = size.mask();
        let sign = size.sign_bit_mask();
        let lhs = destination & mask;
        let rhs = source & mask;
        let borrow = rhs > lhs;
        let overflow = (((lhs ^ rhs) & (lhs ^ result)) & sign) != 0;

        previous
            .with_negate((result & sign) != 0)
            .with_zero((result & mask) == 0)
            .with_overflow(overflow)
            .with_carry(borrow)
    }

    /// Builds arithmetic flags for either addition or subtraction.
    ///
    /// When `is_sub` is `false`, this uses [`Self::for_add`].
    /// When `is_sub` is `true`, this uses [`Self::for_sub`].
    pub(crate) fn for_add_sub(
        is_sub: bool,
        destination: u32,
        source: u32,
        result: u32,
        size: &Size,
    ) -> Self {
        if is_sub {
            Self::for_sub(destination, source, result, size)
        } else {
            Self::for_add(destination, source, result, size)
        }
    }
}

impl Registers {
    pub fn save(&self) -> [u8; SNAPSHOT_LENGTH] {
        let mut data = [0u8; SNAPSHOT_LENGTH];
        let mut index = 0;
        let mut slice_end = 4;
        // Save data registers D0-D7
        for reg in &self.data {
            data[index..slice_end].copy_from_slice(&reg.to_be_bytes());
            index = slice_end;
            slice_end += 4;
        }
        // Save address registers A0-A6
        for reg in &self.addr {
            data[index..slice_end].copy_from_slice(&reg.to_be_bytes());
            index = slice_end;
            slice_end += 4;
        }
        // Save USP, SSP, PC, and Vector Base Register
        for reg in &[self.usp, self.ssp, self.pc, self.vector_base] {
            data[index..slice_end].copy_from_slice(&reg.to_be_bytes());
            index = slice_end;
            slice_end += 4;
        }
        // Save Status Register
        let status_bytes = self.status.into_bits().to_be_bytes();
        slice_end = index + status_bytes.len();
        data[index..slice_end].copy_from_slice(&status_bytes);
        data
    }

    pub fn load(&mut self, snapshot: [u8; SNAPSHOT_LENGTH]) {
        let mut index = 0;
        let mut slice_end = 4;
        // Load data registers D0-D7
        for reg in &mut self.data {
            *reg = u32::from_be_bytes([
                snapshot[index],
                snapshot[index + 1],
                snapshot[index + 2],
                snapshot[index + 3],
            ]);
            index = slice_end;
            slice_end += 4;
        }
        // Load address registers A0-A6
        for reg in &mut self.addr {
            *reg = u32::from_be_bytes([
                snapshot[index],
                snapshot[index + 1],
                snapshot[index + 2],
                snapshot[index + 3],
            ]);
            index = slice_end;
            slice_end += 4;
        }
        // Load USP, SSP, PC, and Vector Base Register
        for reg in [
            &mut self.usp,
            &mut self.ssp,
            &mut self.pc,
            &mut self.vector_base,
        ] {
            *reg = u32::from_be_bytes([
                snapshot[index],
                snapshot[index + 1],
                snapshot[index + 2],
                snapshot[index + 3],
            ]);
            index = slice_end;
            slice_end += 4;
        }
        // Load Status Register
        self.status =
            StatusRegister::from_bits(u16::from_be_bytes([snapshot[index], snapshot[index + 1]]));
    }

    pub fn new(
        data: [u32; 8],
        addr: [u32; 7],
        usp: u32,
        ssp: u32,
        status: StatusRegister,
        pc: u32,
    ) -> Self {
        Self {
            data,
            addr,
            usp,
            ssp,
            status,
            pc,
            vector_base: 0,
        }
    }

    /// Gets the value of a data register by `index` (0-7).
    ///
    /// Returns [`None`] if the `index` is out of bounds.
    pub fn data(&self, index: usize) -> Option<u32> {
        self.data.get(index).cloned()
    }

    /// Gets the value of an address register by `index` (0-6).
    ///
    /// Returns [`None`] if the `index` is out of bounds.
    pub fn addr(&self, index: usize) -> Option<u32> {
        self.addr.get(index).cloned()
    }

    /// Gets the value of the User Stack Pointer (USP).
    pub fn usp(&self) -> u32 {
        self.usp
    }

    /// Gets the value of the Supervisor Stack Pointer (SSP).
    pub fn ssp(&self) -> u32 {
        self.ssp
    }

    /// Gets the value of the Program Counter (PC).
    pub fn pc(&self) -> u32 {
        self.pc
    }

    /// Gets the value of the [`StatusRegister`].
    pub fn status(&self) -> StatusRegister {
        self.status
    }

    /// Gets the value of the Vector Base Register.
    pub fn vector_base(&self) -> u32 {
        self.vector_base
    }

    /// Builder method to set the vector_base register with a pre-existing value.
    ///
    /// Only useful for testing and debugging purposes.
    pub fn with_vector_base(self, vector_base: u32) -> Self {
        Self {
            vector_base,
            ..self
        }
    }
}
