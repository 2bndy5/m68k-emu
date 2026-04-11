use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AbcdSbcdOpcode, ArithmeticExtendMode, Size},
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_sbcd(&mut self, opcode: AbcdSbcdOpcode) -> Result<u8, M68kError> {
        self.execute_abcd_sbcd(opcode, BcdArithmetic::Sub)
    }

    pub(crate) fn execute_abcd(&mut self, opcode: AbcdSbcdOpcode) -> Result<u8, M68kError> {
        self.execute_abcd_sbcd(opcode, BcdArithmetic::Add)
    }

    fn execute_abcd_sbcd(
        &mut self,
        opcode: AbcdSbcdOpcode,
        arithmetic: BcdArithmetic,
    ) -> Result<u8, M68kError> {
        let previous_ccr = self.registers.status.ccr();
        let extend = previous_ccr.extend();
        let src_index = opcode.src_reg() as usize;
        let dst_index = opcode.dst_reg() as usize;

        let (source, destination) = match opcode.mode() {
            ArithmeticExtendMode::DataRegister => (
                (self.registers.data[src_index] & 0xFF) as u8,
                (self.registers.data[dst_index] & 0xFF) as u8,
            ),
            ArithmeticExtendMode::PreDecrementAddressRegister => {
                let src_step = Size::Byte.address_offset(opcode.src_reg());
                let src_addr = self.read_address_register(src_index).wrapping_sub(src_step);
                self.write_address_register(src_index, src_addr);
                let source = self.read_sized_value(src_addr, &Size::Byte)? as u8;

                let dst_step = Size::Byte.address_offset(opcode.dst_reg());
                let dst_addr = self.read_address_register(dst_index).wrapping_sub(dst_step);
                self.write_address_register(dst_index, dst_addr);
                let destination = self.read_sized_value(dst_addr, &Size::Byte)? as u8;

                (source, destination)
            }
        };

        let outcome = arithmetic.outcome(source, destination, extend);

        match opcode.mode() {
            ArithmeticExtendMode::DataRegister => {
                self.write_data_register_sized(dst_index, &Size::Byte, outcome.result as u32);
            }
            ArithmeticExtendMode::PreDecrementAddressRegister => {
                let dst_addr = self.read_address_register(dst_index);
                self.write_sized_value(dst_addr, outcome.result as u32, &Size::Byte)?;
            }
        }

        self.registers.status = self
            .registers
            .status
            .with_ccr(bcd_ccr(previous_ccr, outcome));
        self.registers.pc = self.registers.pc.wrapping_add(2);

        Ok(abcd_sbcd_cycles(opcode.mode()))
    }
}

#[derive(Copy, Clone)]
enum BcdArithmetic {
    Add,
    Sub,
}

impl BcdArithmetic {
    fn outcome(self, source: u8, destination: u8, extend_in: bool) -> BcdOutcome {
        match self {
            Self::Add => abcd_outcome(source, destination, extend_in),
            Self::Sub => sbcd_outcome(source, destination, extend_in),
        }
    }
}

#[derive(Copy, Clone)]
struct BcdOutcome {
    result: u8,
    negate: bool,
    zero: bool,
    carry: bool,
    overflow: bool,
}

fn abcd_outcome(source: u8, destination: u8, extend_in: bool) -> BcdOutcome {
    let extend = if extend_in { 1u16 } else { 0u16 };
    let newv_lo = (source as u16 & 0x0F)
        .wrapping_add(destination as u16 & 0x0F)
        .wrapping_add(extend);
    let newv_hi = (source as u16 & 0xF0).wrapping_add(destination as u16 & 0xF0);
    let mut newv = newv_hi.wrapping_add(newv_lo);
    let tmp_newv = newv;

    if newv_lo > 9 {
        newv = newv.wrapping_add(6);
    }

    let carry = (newv & 0x03F0) > 0x0090;
    if carry {
        newv = newv.wrapping_add(0x0060);
    }

    let result = (newv & 0x00FF) as u8;
    let overflow = (tmp_newv & 0x0080) == 0 && (newv & 0x0080) != 0;

    BcdOutcome {
        result,
        negate: (result & 0x80) != 0,
        zero: result == 0,
        carry,
        overflow,
    }
}

fn sbcd_outcome(source: u8, destination: u8, extend_in: bool) -> BcdOutcome {
    let extend = if extend_in { 1u16 } else { 0u16 };

    let newv_lo = (destination as u16 & 0x0F)
        .wrapping_sub(source as u16 & 0x0F)
        .wrapping_sub(extend);
    let newv_hi = (destination as u16 & 0xF0).wrapping_sub(source as u16 & 0xF0);
    let mut newv = newv_hi.wrapping_add(newv_lo);
    let tmp_newv = newv;
    let mut bcd_adjust = 0u16;

    if (newv_lo & 0x00F0) != 0 {
        newv = newv.wrapping_sub(0x0006);
        bcd_adjust = 0x0006;
    }

    if ((destination as u16 & 0x00FF)
        .wrapping_sub(source as u16 & 0x00FF)
        .wrapping_sub(extend)
        & 0x0100)
        > 0x00FF
    {
        newv = newv.wrapping_sub(0x0060);
    }

    let carry = ((destination as u16 & 0x00FF)
        .wrapping_sub(source as u16 & 0x00FF)
        .wrapping_sub(bcd_adjust)
        .wrapping_sub(extend)
        & 0x0300)
        > 0x00FF;

    let result = (newv & 0x00FF) as u8;
    let overflow = (tmp_newv & 0x0080) != 0 && (newv & 0x0080) == 0;

    BcdOutcome {
        result,
        negate: (result & 0x80) != 0,
        zero: result == 0,
        carry,
        overflow,
    }
}

fn bcd_ccr(previous: ControlCodeRegister, outcome: BcdOutcome) -> ControlCodeRegister {
    previous
        .with_negate(outcome.negate)
        .with_zero(previous.zero() && outcome.zero)
        .with_overflow(outcome.overflow)
        .with_carry(outcome.carry)
        .with_extend(outcome.carry)
}

fn abcd_sbcd_cycles(mode: ArithmeticExtendMode) -> u8 {
    match mode {
        ArithmeticExtendMode::DataRegister => 6,
        ArithmeticExtendMode::PreDecrementAddressRegister => 18,
    }
}
