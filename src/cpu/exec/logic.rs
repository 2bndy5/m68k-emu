//! Logic instructions, `Scc` and `TAS`.

use crate::{
    M68kDebugger,
    cpu::{
        Exec, M68k, M68kBus,
        address::{Operand, mode_of},
    },
    instruction::{
        AddressMode, Condition, EffectiveAddress, SccDbccOpcode, SingleEaSizeOpcode, Size,
    },
};

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    pub(super) fn not(&mut self, opcode: SingleEaSizeOpcode) -> Exec<()> {
        let size = opcode.size();
        self.modify(opcode.ea(), size, 2, |cpu, old| {
            cpu.set_logic_flags(!old, size);
            !old
        })
    }

    /// Whether the flags satisfy a condition.
    pub(super) fn is_true(&self, condition: Condition) -> bool {
        let ccr = self.registers.status.ccr();
        let less = ccr.negate() != ccr.overflow();
        match condition {
            Condition::True => true,
            Condition::False => false,
            Condition::Higher => !ccr.carry() && !ccr.zero(),
            Condition::LowerOrSame => ccr.carry() || ccr.zero(),
            Condition::CarryClear => !ccr.carry(),
            Condition::CarrySet => ccr.carry(),
            Condition::NotEqual => !ccr.zero(),
            Condition::Equal => ccr.zero(),
            Condition::OverflowClear => !ccr.overflow(),
            Condition::OverflowSet => ccr.overflow(),
            Condition::Plus => !ccr.negate(),
            Condition::Minus => ccr.negate(),
            Condition::GreaterOrEqual => !less,
            Condition::LessThan => less,
            Condition::GreaterThan => !less && !ccr.zero(),
            Condition::LesserOrEqual => less || ccr.zero(),
        }
    }

    pub(super) fn scc(&mut self, opcode: SccDbccOpcode) -> Exec<()> {
        let value = if self.is_true(opcode.condition()) {
            0xFF
        } else {
            0
        };
        self.modify(opcode.ea(), Size::Byte, 0, |_, _| value)?;
        if value != 0 && matches!(mode_of(opcode.ea()), AddressMode::DataRegister(_)) {
            self.idle(2);
        }
        Ok(())
    }

    pub(super) fn tas(&mut self, ea: EffectiveAddress) -> Exec<()> {
        let value = match self.resolve(ea, Size::Byte)? {
            Operand::Memory { address, .. } => self.test_and_set(address)?.into(),
            Operand::Data(register) => {
                let value = self.data_register(register);
                self.set_data_register(register, value | 0x80, Size::Byte);
                value
            }
            // The decoder rejects these.
            Operand::Address(_) | Operand::Immediate(_) => 0,
        };
        self.set_logic_flags(value, Size::Byte);
        self.prefetch()
    }
}
