use crate::{
    M68k, M68kBus, M68kError,
    instruction::{OpCode, Size},
};

mod arithmetic;
mod branches;
mod line_f;
mod move_ops;

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute(&mut self, instruction: OpCode) -> Result<u8, M68kError> {
        match instruction {
            OpCode::OriToCcr => self.execute_ori_to_ccr(),
            OpCode::OriToSr => self.execute_ori_to_sr(),
            OpCode::Ori(opcode) => self.execute_ori(opcode),
            OpCode::AndiToCcr => self.execute_andi_to_ccr(),
            OpCode::AndiToSr => self.execute_andi_to_sr(),
            OpCode::Andi(opcode) => self.execute_andi(opcode),
            OpCode::Subi(opcode) => self.execute_subi(opcode),
            OpCode::Addi(opcode) => self.execute_addi(opcode),
            OpCode::EoriToCcr => self.execute_eori_to_ccr(),
            OpCode::EoriToSr => self.execute_eori_to_sr(),
            OpCode::Eori(opcode) => self.execute_eori(opcode),
            OpCode::Cmpi(opcode) => self.execute_cmpi(opcode),
            OpCode::BtstStatic(opcode) => self.execute_btst_static(opcode),
            OpCode::BchgStatic(opcode) => self.execute_bchg_static(opcode),
            OpCode::BclrStatic(opcode) => self.execute_bclr_static(opcode),
            OpCode::BsetStatic(opcode) => self.execute_bset_static(opcode),
            OpCode::BtstDynamic(opcode) => self.execute_btst_dynamic(opcode),
            OpCode::BchgDynamic(opcode) => self.execute_bchg_dynamic(opcode),
            OpCode::BclrDynamic(opcode) => self.execute_bclr_dynamic(opcode),
            OpCode::BsetDynamic(opcode) => self.execute_bset_dynamic(opcode),
            OpCode::MoveP(opcode) => self.execute_move_p(opcode),
            OpCode::MoveA(opcode) => self.execute_move_a(opcode),
            OpCode::Move(opcode) => self.execute_move(opcode),
            OpCode::MoveFromSr(effective_address) => self.execute_move_from_sr(effective_address),
            OpCode::MoveToCcr(effective_address) => self.execute_move_to_ccr(effective_address),
            OpCode::MoveToSr(effective_address) => self.execute_move_to_sr(effective_address),
            OpCode::MoveM(opcode) => self.execute_move_m(opcode),
            OpCode::MoveQ(opcode) => self.execute_move_q(opcode),
            OpCode::Negx(opcode) => self.execute_negx(opcode),
            OpCode::Clr(opcode) => self.execute_clr(opcode),
            OpCode::Neg(opcode) => self.execute_neg(opcode),
            OpCode::Not(opcode) => self.execute_not(opcode),
            OpCode::Ext(opcode) => self.execute_ext(opcode),
            OpCode::Nbcd(effective_address) => self.execute_nbcd(effective_address),
            OpCode::Swap(address_op_code) => self.execute_swap(address_op_code),
            OpCode::Pea(effective_address) => self.execute_pea(effective_address),
            OpCode::Illegal => self.execute_illegal(),
            OpCode::Tas(effective_address) => self.execute_tas(effective_address),
            OpCode::Tst(opcode) => self.execute_tst(opcode),
            OpCode::Trap(vector) => self.execute_trap(vector),
            OpCode::Link(address_op_code) => self.execute_link(address_op_code),
            OpCode::Unlink(address_op_code) => self.execute_unlink(address_op_code),
            OpCode::MoveUsp(opcode) => self.execute_move_usp(opcode),
            OpCode::LineA => self.execute_line_a(),
            OpCode::Reset => self.execute_reset(),
            OpCode::Nop => self.execute_nop(),
            OpCode::Stop => self.execute_stop(),
            OpCode::Rte => self.execute_rte(),
            OpCode::Rts => self.execute_rts(),
            OpCode::Trapv => self.execute_trapv(),
            OpCode::Rtr => self.execute_rtr(),
            OpCode::Jsr(effective_address) => self.execute_jsr(effective_address),
            OpCode::Jmp(effective_address) => self.execute_jmp(effective_address),
            OpCode::Lea(opcode) => self.execute_lea(opcode),
            OpCode::Chk(opcode) => self.execute_chk(opcode),
            OpCode::Addq(opcode) => self.execute_addq(opcode),
            OpCode::Subq(opcode) => self.execute_subq(opcode),
            OpCode::Scc(opcode) => self.execute_scc(opcode),
            OpCode::Dbcc(opcode) => self.execute_dbcc(opcode),
            OpCode::Bra(opcode) => self.execute_bra(opcode),
            OpCode::Bsr(opcode) => self.execute_bsr(opcode),
            OpCode::Bcc(opcode) => self.execute_bcc(opcode),
            OpCode::Divu(opcode) => self.execute_divu(opcode),
            OpCode::Divs(opcode) => self.execute_divs(opcode),
            OpCode::Sbcd(opcode) => self.execute_sbcd(opcode),
            OpCode::Or(opcode) => self.execute_or(opcode),
            OpCode::Sub(opcode) => self.execute_sub(opcode),
            OpCode::Subx(opcode) => self.execute_subx(opcode),
            OpCode::Suba(opcode) => self.execute_suba(opcode),
            OpCode::Eor(opcode) => self.execute_eor(opcode),
            OpCode::CmpM(opcode) => self.execute_cmp_m(opcode),
            OpCode::Cmp(opcode) => self.execute_cmp(opcode),
            OpCode::Cmpa(opcode) => self.execute_cmpa(opcode),
            OpCode::Mulu(opcode) => self.execute_mulu(opcode),
            OpCode::Muls(opcode) => self.execute_muls(opcode),
            OpCode::Abcd(opcode) => self.execute_abcd(opcode),
            OpCode::Exg(opcode) => self.execute_exg(opcode),
            OpCode::And(opcode) => self.execute_and(opcode),
            OpCode::Add(opcode) => self.execute_add(opcode),
            OpCode::Addx(opcode) => self.execute_addx(opcode),
            OpCode::Adda(opcode) => self.execute_adda(opcode),
            OpCode::AsMem(opcode) => self.execute_as_mem(opcode),
            OpCode::LsMem(opcode) => self.execute_ls_mem(opcode),
            OpCode::RoxMem(opcode) => self.execute_rox_mem(opcode),
            OpCode::RoMem(opcode) => self.execute_ro_mem(opcode),
            OpCode::AsReg(opcode) => self.execute_as_reg(opcode),
            OpCode::LsReg(opcode) => self.execute_ls_reg(opcode),
            OpCode::RoxReg(opcode) => self.execute_rox_reg(opcode),
            OpCode::RoReg(opcode) => self.execute_ro_reg(opcode),
            OpCode::Bgnd => self.execute_bgnd(),
            OpCode::Psave(opcode) => self.execute_psave(opcode),
            OpCode::Prestore(opcode) => self.execute_prestore(opcode),
            OpCode::Pflush(opcode) => self.execute_pflush(opcode),
            OpCode::Ptest(opcode) => self.execute_ptest(opcode),
            OpCode::NeedsLineFParams(opcode) => self.execute_line_f(opcode),
        }
    }

    fn read_sized_value(&self, address: u32, size: &Size) -> Result<u32, M68kError> {
        let address = Self::mask_address(address);
        let value = match size {
            Size::Byte => self.bus.read_8(address)? as u32,
            Size::Word => self.bus.read_16(address)? as u32,
            Size::Long => self.bus.read_32(address)?,
        };
        Ok(value)
    }

    fn advance_pc_by_words(&mut self, extension_words: u32) {
        self.registers.pc = self.registers.pc.wrapping_add(2 + (extension_words * 2));
    }

    fn extension_base_pc(&self, consumed_words: u32) -> u32 {
        self.registers
            .pc
            .wrapping_add(2)
            .wrapping_add(consumed_words.wrapping_mul(2))
    }

    fn write_sized_value(
        &mut self,
        address: u32,
        value: u32,
        size: &Size,
    ) -> Result<(), M68kError> {
        let address = Self::mask_address(address);
        match size {
            Size::Byte => {
                let write_value = value as u8;
                self.bus.write_8(address, write_value)?;
            }
            Size::Word => {
                let write_value = value as u16;
                self.bus.write_16(address, write_value)?;
            }
            Size::Long => {
                self.bus.write_32(address, value)?;
            }
        }
        Ok(())
    }

    fn read_address_register(&self, register: usize) -> u32 {
        if register == 7 {
            if self.registers.status.sys().supervisor_state() {
                self.registers.ssp
            } else {
                self.registers.usp
            }
        } else {
            self.registers.addr[register]
        }
    }

    fn write_address_register(&mut self, register: usize, value: u32) {
        if register == 7 {
            if self.registers.status.sys().supervisor_state() {
                self.registers.ssp = value;
            } else {
                self.registers.usp = value;
            }
        } else {
            self.registers.addr[register] = value;
        }
    }
}
