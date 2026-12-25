use bitfield_struct::bitfield;

use crate::instruction::Size;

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

/// The status register (SR).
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
    /// The bits that a 68000 has.
    pub const MASK_68000: u16 = 0xA71F;

    /// Creates a register without the bits that a 68000 does not have.
    pub fn from_bits_68000(value: u16) -> Self {
        Self::from_bits(value & Self::MASK_68000)
    }
}

/// The condition code register (CCR), the low byte of SR.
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

/// The high byte of SR, which only supervisor mode can change.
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
        let ccr = Self::for_compare(Self::new(), destination, source, result, size);
        ccr.with_extend(ccr.carry())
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
}

impl Registers {
    /// Creates registers with the given values. The vector base register is 0.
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

    /// Gives access to a data register by `index` (0-7), to change it.
    ///
    /// Returns [`None`] if the `index` is out of bounds.
    pub fn data_mut(&mut self, index: usize) -> Option<&mut u32> {
        self.data.get_mut(index)
    }

    /// Gets the value of an address register by `index` (0-6).
    ///
    /// Returns [`None`] if the `index` is out of bounds. A7 is the
    /// [`usp`](Self::usp) in user mode and the [`ssp`](Self::ssp) in supervisor
    /// mode.
    pub fn addr(&self, index: usize) -> Option<u32> {
        self.addr.get(index).cloned()
    }

    /// Gives access to an address register by `index` (0-6), to change it.
    ///
    /// Returns [`None`] if the `index` is out of bounds.
    pub fn addr_mut(&mut self, index: usize) -> Option<&mut u32> {
        self.addr.get_mut(index)
    }

    /// Gets the value of the User Stack Pointer (USP).
    pub fn usp(&self) -> u32 {
        self.usp
    }

    /// Sets the User Stack Pointer (USP).
    pub fn set_usp(&mut self, usp: u32) {
        self.usp = usp;
    }

    /// Gets the value of the Supervisor Stack Pointer (SSP).
    pub fn ssp(&self) -> u32 {
        self.ssp
    }

    /// Sets the Supervisor Stack Pointer (SSP).
    pub fn set_ssp(&mut self, ssp: u32) {
        self.ssp = ssp;
    }

    /// Gets the value of the Program Counter (PC).
    pub fn pc(&self) -> u32 {
        self.pc
    }

    /// Sets the Program Counter (PC).
    ///
    /// The CPU has already fetched the words at the old PC. To continue
    /// somewhere else, use [`M68k::jump_to`](crate::M68k::jump_to) instead.
    pub fn set_pc(&mut self, pc: u32) {
        self.pc = pc;
    }

    /// Gets the value of the [`StatusRegister`].
    pub fn status(&self) -> StatusRegister {
        self.status
    }

    /// Sets the [`StatusRegister`].
    pub fn set_status(&mut self, status: StatusRegister) {
        self.status = status;
    }

    /// Gets the value of the Vector Base Register.
    ///
    /// A 68000 does not have this register: its vectors are always at
    /// address 0.
    pub fn vector_base(&self) -> u32 {
        self.vector_base
    }

    /// Builder method to set the vector_base register with a pre-existing value.
    ///
    /// This changes nothing for a 68000, which does not have this register.
    pub fn with_vector_base(self, vector_base: u32) -> Self {
        Self {
            vector_base,
            ..self
        }
    }
}
