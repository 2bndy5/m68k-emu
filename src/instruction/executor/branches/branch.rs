use crate::{M68k, M68kBus, M68kError, instruction::BranchOpcode};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_bra(&mut self, opcode: BranchOpcode) -> Result<u8, M68kError> {
        let branch = self.resolve_branch_displacement(opcode)?;
        if let Some(cycles) = self.branch_to_target_or_address_error(opcode.into_bits(), branch)? {
            return Ok(cycles);
        }
        Ok(10)
    }

    pub(crate) fn execute_bsr(&mut self, opcode: BranchOpcode) -> Result<u8, M68kError> {
        let branch = self.resolve_branch_displacement(opcode)?;
        let stack_pointer = self.read_address_register(7).wrapping_sub(4);
        self.write_address_register(7, stack_pointer);
        self.bus
            .write_32(Self::mask_address(stack_pointer), branch.next_pc)?;

        if (branch.displacement & 1) != 0 {
            let opcode_bits = opcode.into_bits();
            self.registers.pc = branch.target;
            self.raise_address_error_with_custom_ssw(
                branch.target,
                opcode_bits,
                self.prefetch_address_error_ssw_low(opcode_bits),
                branch.target,
            )?;
            return Ok(Self::ADDRESS_ERROR_CYCLES);
        }

        self.registers.pc = branch.target;
        Ok(18)
    }

    pub(crate) fn execute_bcc(&mut self, opcode: BranchOpcode) -> Result<u8, M68kError> {
        let branch = self.resolve_branch_displacement(opcode)?;

        if self.condition_is_true(opcode.condition()) {
            if let Some(cycles) = self.branch_address_error_cycles(opcode.into_bits(), branch)? {
                return Ok(cycles);
            }
            self.registers.pc = branch.target;
            Ok(10)
        } else {
            self.registers.pc = branch.next_pc;
            if branch.has_extension { Ok(12) } else { Ok(8) }
        }
    }

    fn resolve_branch_displacement(
        &mut self,
        opcode: BranchOpcode,
    ) -> Result<ResolvedBranch, M68kError> {
        let base = self.registers.pc.wrapping_add(2);
        let displacement = if opcode.displacement() == 0 {
            self.bus.read_16(base)? as i16 as i32
        } else {
            opcode.displacement() as i8 as i32
        };

        let has_extension = opcode.displacement() == 0;
        let next_pc = if has_extension {
            self.registers.pc.wrapping_add(4)
        } else {
            self.registers.pc.wrapping_add(2)
        };

        let target = base.wrapping_add(displacement as u32);

        Ok(ResolvedBranch {
            target,
            next_pc,
            has_extension,
            displacement,
        })
    }

    fn branch_to_target_or_address_error(
        &mut self,
        opcode_bits: u16,
        branch: ResolvedBranch,
    ) -> Result<Option<u8>, M68kError> {
        if let Some(cycles) = self.branch_address_error_cycles(opcode_bits, branch)? {
            return Ok(Some(cycles));
        }

        self.registers.pc = branch.target;
        Ok(None)
    }

    fn branch_address_error_cycles(
        &mut self,
        opcode_bits: u16,
        branch: ResolvedBranch,
    ) -> Result<Option<u8>, M68kError> {
        if (branch.displacement & 1) == 0 {
            return Ok(None);
        }

        self.raise_address_error_with_custom_ssw(
            branch.target,
            opcode_bits,
            self.prefetch_address_error_ssw_low(opcode_bits),
            self.registers.pc.wrapping_add(2),
        )?;

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }
}

#[derive(Clone, Copy)]
struct ResolvedBranch {
    target: u32,
    next_pc: u32,
    has_extension: bool,
    displacement: i32,
}
