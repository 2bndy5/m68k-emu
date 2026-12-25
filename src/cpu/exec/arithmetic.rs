//! Binary arithmetic, and the shape it shares with the logic instructions.

use super::transfer::sign_extend;
use crate::{
    ControlCodeRegister, M68kDebugger,
    cpu::{
        Exec, M68k, M68kBus,
        access::LongOrder,
        address::{Operand, mode_of},
    },
    instruction::{
        AddSubAndOrEorCmpOpcode, AddSubQuickOpcode, AddaSubaCmpaOpcode, AddressMode,
        AddxSubxOpcode, ArithmeticExtendMode, CmpMOpCode, EffectiveAddress, ExtOpcode,
        ImmediateEaOpcode, OperationOrder, SingleEaSizeOpcode, Size,
    },
};

/// Operations of the form `destination = destination op source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Alu {
    Add,
    Sub,
    And,
    Or,
    Eor,
}

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    /// Calculates a result and sets the flags.
    fn calculate(&mut self, operation: Alu, destination: u32, source: u32, size: Size) -> u32 {
        let logic = |result| {
            let previous = self.registers.status.ccr();
            (
                result,
                ControlCodeRegister::for_logic(previous, result, &size),
            )
        };
        let (result, ccr) = match operation {
            Alu::And => logic(destination & source),
            Alu::Or => logic(destination | source),
            Alu::Eor => logic(destination ^ source),
            Alu::Add => {
                let result = destination.wrapping_add(source);
                let ccr = ControlCodeRegister::for_add(destination, source, result, &size);
                (result, ccr)
            }
            Alu::Sub => {
                let result = destination.wrapping_sub(source);
                let ccr = ControlCodeRegister::for_sub(destination, source, result, &size);
                (result, ccr)
            }
        };
        self.set_ccr(ccr);
        result
    }

    /// Sets the flags of `destination - source`, and keeps X.
    fn compare(&mut self, destination: u32, source: u32, size: Size) {
        let result = destination.wrapping_sub(source);
        let previous = self.registers.status.ccr();
        let ccr = ControlCodeRegister::for_compare(previous, destination, source, result, &size);
        self.set_ccr(ccr);
    }

    /// Reads an operand, changes it and writes it back.
    ///
    /// Changing a register takes `register_idle` more clocks.
    pub(super) fn modify(
        &mut self,
        ea: EffectiveAddress,
        size: Size,
        register_idle: u32,
        change: impl FnOnce(&mut Self, u32) -> u32,
    ) -> Exec<()> {
        let operand = self.resolve(ea, size)?;
        let old = self.read_operand(operand, size)?;
        let new = change(self, old);
        match operand {
            Operand::Data(register) => {
                self.set_data_register(register, new, size);
                self.prefetch()?;
                self.idle(register_idle);
                Ok(())
            }
            Operand::Memory { address, .. } => {
                self.prefetch()?;
                self.write_data(address, new, size, LongOrder::LowFirst)
            }
            // The decoder rejects these as destinations.
            Operand::Address(_) | Operand::Immediate(_) => self.prefetch(),
        }
    }

    /// `op <ea>,Dn` and `op Dn,<ea>`.
    pub(super) fn alu(&mut self, operation: Alu, opcode: AddSubAndOrEorCmpOpcode) -> Exec<()> {
        let size = opcode.size();
        let register = opcode.data_reg();
        if opcode.direction() == OperationOrder::DnToEa {
            let source = self.data_register(register);
            return self.modify(opcode.ea(), size, if_long(size, 4), |cpu, old| {
                cpu.calculate(operation, old, source, size)
            });
        }
        let source = self.read_source(opcode.ea(), size)?;
        let result = self.calculate(operation, self.data_register(register), source, size);
        self.set_data_register(register, result, size);
        self.prefetch()?;
        if size == Size::Long {
            self.idle(long_source_idle(opcode.ea()));
        }
        Ok(())
    }

    /// `op #data,<ea>`.
    pub(super) fn alu_immediate(&mut self, operation: Alu, opcode: ImmediateEaOpcode) -> Exec<()> {
        let size = opcode.size();
        let source = self.immediate(size)?;
        self.modify(opcode.ea(), size, if_long(size, 4), |cpu, old| {
            cpu.calculate(operation, old, source, size)
        })
    }

    /// `ADDQ` and `SUBQ`.
    pub(super) fn alu_quick(&mut self, operation: Alu, opcode: AddSubQuickOpcode) -> Exec<()> {
        let source = match opcode.data() {
            0 => 8,
            data => u32::from(data),
        };
        if let AddressMode::AddressRegister(register) = mode_of(opcode.ea()) {
            return self.alu_address_register(operation, register, source, 4);
        }
        let size = opcode.size();
        self.modify(opcode.ea(), size, if_long(size, 4), |cpu, old| {
            cpu.calculate(operation, old, source, size)
        })
    }

    /// `ADDA` and `SUBA`.
    pub(super) fn alu_address(&mut self, operation: Alu, opcode: AddaSubaCmpaOpcode) -> Exec<()> {
        let size = opcode.size();
        let source = sign_extend(self.read_source(opcode.ea(), size)?, size);
        let idle = match size {
            Size::Long => long_source_idle(opcode.ea()),
            _ => 4,
        };
        self.alu_address_register(operation, opcode.addr_reg(), source, idle)
    }

    /// Changes all of an address register, and no flags.
    fn alu_address_register(
        &mut self,
        operation: Alu,
        register: u8,
        source: u32,
        idle: u32,
    ) -> Exec<()> {
        let old = self.address_register(register);
        let new = match operation {
            Alu::Sub => old.wrapping_sub(source),
            _ => old.wrapping_add(source),
        };
        self.set_address_register(register, new);
        self.prefetch()?;
        self.idle(idle);
        Ok(())
    }

    pub(super) fn cmp(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Exec<()> {
        let size = opcode.size();
        let source = self.read_source(opcode.ea(), size)?;
        self.compare(self.data_register(opcode.data_reg()), source, size);
        self.prefetch()?;
        if size == Size::Long {
            self.idle(2);
        }
        Ok(())
    }

    pub(super) fn cmpa(&mut self, opcode: AddaSubaCmpaOpcode) -> Exec<()> {
        let size = opcode.size();
        let source = sign_extend(self.read_source(opcode.ea(), size)?, size);
        self.compare(self.address_register(opcode.addr_reg()), source, Size::Long);
        self.prefetch()?;
        self.idle(2);
        Ok(())
    }

    pub(super) fn cmpi(&mut self, opcode: ImmediateEaOpcode) -> Exec<()> {
        let size = opcode.size();
        let source = self.immediate(size)?;
        let destination = self.read_source(opcode.ea(), size)?;
        self.compare(destination, source, size);
        self.prefetch()?;
        if size == Size::Long && !mode_of(opcode.ea()).is_memory() {
            self.idle(2);
        }
        Ok(())
    }

    pub(super) fn cmpm(&mut self, opcode: CmpMOpCode) -> Exec<()> {
        let size = opcode.size();
        let source = self.read_increment(opcode.ea().reg(), size, 2)?;
        let destination = self.read_increment(opcode.reg_other(), size, 0)?;
        self.compare(destination, source, size);
        self.prefetch()
    }

    /// Reads an operand of `CMPM`.
    ///
    /// If reading fails, its register still advances by `fault_step`.
    fn read_increment(&mut self, register: u8, size: Size, fault_step: u32) -> Exec<u32> {
        let address = self.address_register(register);
        let result = self.read_data(address, size);
        let step = match result {
            Ok(_) => size.address_offset(register),
            Err(_) => fault_step,
        };
        self.set_address_register(register, address.wrapping_add(step));
        result.map_err(|fault| fault.with_pc_offset(2))
    }

    /// Adds or subtracts with X, and sets the flags. Z is only ever cleared.
    fn calculate_extended(&mut self, operation: Alu, old: u32, source: u32, size: Size) -> u32 {
        let previous = self.registers.status.ccr();
        let extend = u32::from(previous.extend());
        let (old, source) = (size.mask_value(old), size.mask_value(source));
        let total = u64::from(source) + u64::from(extend);
        let (result, carry, overflow) = match operation {
            Alu::Sub => {
                let result = old.wrapping_sub(source).wrapping_sub(extend);
                let overflow = (old ^ source) & (old ^ result);
                (result, total > u64::from(old), overflow)
            }
            _ => {
                let result = old.wrapping_add(source).wrapping_add(extend);
                let overflow = !(old ^ source) & (old ^ result);
                (
                    result,
                    u64::from(old) + total > u64::from(size.mask()),
                    overflow,
                )
            }
        };
        let sign = size.sign_bit_mask();
        self.set_ccr(
            ControlCodeRegister::new()
                .with_extend(carry)
                .with_negate(result & sign != 0)
                .with_zero(previous.zero() && size.mask_value(result) == 0)
                .with_overflow(overflow & sign != 0)
                .with_carry(carry),
        );
        result
    }

    /// `ADDX` and `SUBX`.
    pub(super) fn alu_extended(&mut self, operation: Alu, opcode: AddxSubxOpcode) -> Exec<()> {
        let size = opcode.size();
        if opcode.mode() == ArithmeticExtendMode::DataRegister {
            let source = self.data_register(opcode.src_reg());
            let old = self.data_register(opcode.dst_reg());
            let result = self.calculate_extended(operation, old, source, size);
            self.set_data_register(opcode.dst_reg(), result, size);
            self.prefetch()?;
            if size == Size::Long {
                self.idle(4);
            }
            return Ok(());
        }
        self.idle(2);
        let source = self.read_decrement(opcode.src_reg(), size)?;
        let old = self.read_decrement(opcode.dst_reg(), size)?;
        let address = self.address_register(opcode.dst_reg());
        let result = self.calculate_extended(operation, old, source, size);
        if size == Size::Long {
            // The next instruction is fetched between the two halves.
            let low_address = address.wrapping_add(2);
            self.write_data(low_address, result, Size::Word, LongOrder::HighFirst)?;
            self.prefetch()?;
            self.write_data(address, result >> 16, Size::Word, LongOrder::HighFirst)
        } else {
            self.prefetch()?;
            self.write_data(address, result, size, LongOrder::HighFirst)
        }
    }

    /// Reads the operand before an address register, with its low word first.
    pub(super) fn read_decrement(&mut self, register: u8, size: Size) -> Exec<u32> {
        let old_address = self.address_register(register);
        let address = self.predecrement(register, size);
        let result = if size == Size::Long {
            self.read_data(address.wrapping_add(2), Size::Word)
                .and_then(|low| Ok(self.read_data(address, Size::Word)? << 16 | low))
        } else {
            self.read_data(address, size)
        };
        result.map_err(|fault| {
            if size == Size::Long {
                self.set_address_register(register, old_address);
            }
            fault.with_pc_offset(2)
        })
    }

    pub(super) fn neg(&mut self, opcode: SingleEaSizeOpcode) -> Exec<()> {
        let size = opcode.size();
        self.modify(opcode.ea(), size, if_long(size, 2), |cpu, old| {
            cpu.calculate(Alu::Sub, 0, old, size)
        })
    }

    pub(super) fn negx(&mut self, opcode: SingleEaSizeOpcode) -> Exec<()> {
        let size = opcode.size();
        self.modify(opcode.ea(), size, if_long(size, 2), |cpu, old| {
            cpu.calculate_extended(Alu::Sub, 0, old, size)
        })
    }

    /// The chip reads the operand although it does not need it.
    pub(super) fn clr(&mut self, opcode: SingleEaSizeOpcode) -> Exec<()> {
        let size = opcode.size();
        self.modify(opcode.ea(), size, if_long(size, 2), |cpu, _| {
            cpu.set_logic_flags(0, size);
            0
        })
    }

    pub(super) fn tst(&mut self, opcode: SingleEaSizeOpcode) -> Exec<()> {
        let value = self.read_source(opcode.ea(), opcode.size())?;
        self.set_logic_flags(value, opcode.size());
        self.prefetch()
    }

    pub(super) fn ext(&mut self, opcode: ExtOpcode) -> Exec<()> {
        let size = opcode.size();
        let from = match size {
            Size::Long => Size::Word,
            _ => Size::Byte,
        };
        let value = sign_extend(self.data_register(opcode.reg()), from);
        self.set_data_register(opcode.reg(), value, size);
        self.set_logic_flags(value, size);
        self.prefetch()
    }
}

/// Idle clocks after an operation on a long in a register.
///
/// Part of the work overlaps with reading a source from memory.
fn long_source_idle(source: EffectiveAddress) -> u32 {
    let mode = mode_of(source);
    if mode.is_memory() && mode != AddressMode::Immediate {
        2
    } else {
        4
    }
}

/// Clocks that only an operation on a long takes.
pub(super) fn if_long(size: Size, clocks: u32) -> u32 {
    if size == Size::Long { clocks } else { 0 }
}
