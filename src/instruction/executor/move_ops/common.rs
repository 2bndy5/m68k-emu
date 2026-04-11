use crate::{
    M68k, M68kBus, M68kError,
    instruction::{AddressMode, BriefExtensionWord, EffectiveAddress, Size},
};

pub(super) enum MoveWriteTarget {
    DataRegister(usize),
    Memory {
        address: u32,
        address_mode: AddressMode,
        post_increment: Option<(usize, u32)>,
        pre_decrement: Option<(usize, u32)>,
    },
}

pub(super) enum MoveExecFlow<T> {
    Completed(T),
    AddressError(u8),
}

pub(super) struct MoveWriteContext<'a> {
    pub size: &'a Size,
    pub opcode_bits: u16,
    pub source_mode: Option<AddressMode>,
    pub consumed_words: u32,
}

#[derive(Copy, Clone)]
struct MoveAddressErrorContext<'a> {
    size: &'a Size,
    opcode_bits: u16,
    destination_cycle: bool,
    address_mode: AddressMode,
    consumed_words: u32,
    source_mode: Option<AddressMode>,
    error_profile: MoveAddressErrorProfile,
}

#[derive(Copy, Clone)]
pub(super) enum MoveAddressErrorProfile {
    Move,
    MoveA,
    Chk,
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(super) fn read_move_source(
        &mut self,
        ea: EffectiveAddress,
        size: &Size,
        opcode_bits: u16,
        consumed_words: u32,
        error_profile: MoveAddressErrorProfile,
    ) -> Result<MoveExecFlow<(u32, u32)>, M68kError> {
        let address_mode = ea
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;
        let base_pc = self.extension_base_pc(consumed_words);
        let source_error_ctx = |address_mode| MoveAddressErrorContext {
            size,
            opcode_bits,
            destination_cycle: false,
            address_mode,
            consumed_words,
            source_mode: None,
            error_profile,
        };

        match address_mode {
            AddressMode::DataRegister(reg) => Ok(MoveExecFlow::Completed((
                size.mask_value(self.registers.data[reg as usize]),
                0,
            ))),
            AddressMode::AddressRegister(reg) => {
                if matches!(size, Size::Byte) {
                    return Err(M68kError::UnsupportedOpCode(opcode_bits));
                }

                let value = self.read_address_register(reg as usize);
                Ok(MoveExecFlow::Completed((size.mask_value(value), 0)))
            }
            AddressMode::Address(reg) => {
                let address = self.read_address_register(reg as usize);
                if let Some(cycles) = self.raise_move_address_error_if_unaligned(
                    address,
                    source_error_ctx(address_mode),
                )? {
                    return Ok(MoveExecFlow::AddressError(cycles));
                }

                Ok(MoveExecFlow::Completed((
                    self.read_sized_value(address, size)?,
                    0,
                )))
            }
            AddressMode::AddressWithPostIncrement(reg) => {
                let index = reg as usize;
                let address = self.read_address_register(index);
                let step = size.address_offset(reg);
                if matches!(size, Size::Word) {
                    self.write_address_register(index, address.wrapping_add(step));
                }
                if let Some(cycles) = self.raise_move_address_error_if_unaligned(
                    address,
                    source_error_ctx(address_mode),
                )? {
                    return Ok(MoveExecFlow::AddressError(cycles));
                }

                let value = self.read_sized_value(address, size)?;
                if !matches!(size, Size::Word) {
                    self.write_address_register(index, address.wrapping_add(step));
                }
                Ok(MoveExecFlow::Completed((value, 0)))
            }
            AddressMode::AddressWithPreDecrement(reg) => {
                let index = reg as usize;
                let step = size.address_offset(reg);
                let address = self.read_address_register(index).wrapping_sub(step);
                self.write_address_register(index, address);
                if let Some(cycles) = self.raise_move_address_error_if_unaligned(
                    address,
                    source_error_ctx(address_mode),
                )? {
                    return Ok(MoveExecFlow::AddressError(cycles));
                }

                Ok(MoveExecFlow::Completed((
                    self.read_sized_value(address, size)?,
                    0,
                )))
            }
            AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex => {
                let (address, extension_words) =
                    self.resolve_address_mode_at(address_mode, base_pc, opcode_bits, true)?;
                if let Some(cycles) = self.raise_move_address_error_if_unaligned(
                    address,
                    source_error_ctx(address_mode),
                )? {
                    return Ok(MoveExecFlow::AddressError(cycles));
                }

                Ok(MoveExecFlow::Completed((
                    self.read_sized_value(address, size)?,
                    extension_words,
                )))
            }
            AddressMode::Immediate => {
                let value = match size {
                    Size::Byte => self.bus.read_16(base_pc)? as u32 & 0xFF,
                    Size::Word => self.bus.read_16(base_pc)? as u32,
                    Size::Long => self.bus.read_32(base_pc)?,
                };
                let extension_words = if matches!(size, Size::Long) { 2 } else { 1 };
                Ok(MoveExecFlow::Completed((value, extension_words)))
            }
        }
    }

    pub(super) fn resolve_move_destination(
        &mut self,
        ea: EffectiveAddress,
        size: &Size,
        opcode_bits: u16,
        consumed_words: u32,
    ) -> Result<(MoveWriteTarget, u32), M68kError> {
        let address_mode = ea
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;
        let base_pc = self.extension_base_pc(consumed_words);

        match address_mode {
            AddressMode::DataRegister(reg) => Ok((MoveWriteTarget::DataRegister(reg as usize), 0)),
            AddressMode::Address(reg) => {
                let address = self.read_address_register(reg as usize);
                Ok((
                    MoveWriteTarget::Memory {
                        address,
                        address_mode,
                        post_increment: None,
                        pre_decrement: None,
                    },
                    0,
                ))
            }
            AddressMode::AddressWithPostIncrement(reg) => {
                let index = reg as usize;
                let address = self.read_address_register(index);
                let step = size.address_offset(reg);
                Ok((
                    MoveWriteTarget::Memory {
                        address,
                        address_mode,
                        post_increment: Some((index, step)),
                        pre_decrement: None,
                    },
                    0,
                ))
            }
            AddressMode::AddressWithPreDecrement(reg) => {
                let index = reg as usize;
                let step = size.address_offset(reg);
                let address = self.read_address_register(index).wrapping_sub(step);
                Ok((
                    MoveWriteTarget::Memory {
                        address,
                        address_mode,
                        post_increment: None,
                        pre_decrement: Some((index, address)),
                    },
                    0,
                ))
            }
            AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let (address, extension_words) =
                    self.resolve_address_mode_at(address_mode, base_pc, opcode_bits, false)?;
                Ok((
                    MoveWriteTarget::Memory {
                        address,
                        address_mode,
                        post_increment: None,
                        pre_decrement: None,
                    },
                    extension_words,
                ))
            }
            AddressMode::AddressRegister(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::Immediate => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    pub(super) fn write_move_destination(
        &mut self,
        target: MoveWriteTarget,
        value: u32,
        context: MoveWriteContext<'_>,
    ) -> Result<MoveExecFlow<()>, M68kError> {
        match target {
            MoveWriteTarget::DataRegister(index) => {
                let original = self.registers.data[index];
                self.registers.data[index] = context.size.merge_value(original, value);
            }
            MoveWriteTarget::Memory {
                address,
                address_mode,
                post_increment,
                pre_decrement,
            } => {
                let move_from_sr_fault = context.source_mode.is_none();
                let is_pre_decrement_word_access_fault =
                    matches!(address_mode, AddressMode::AddressWithPreDecrement(_))
                        && matches!(context.size, Size::Word)
                        && move_from_sr_fault;

                let pre_decrement_committed_early = if let Some((register, updated_address)) =
                    pre_decrement
                    && matches!(context.size, Size::Word)
                {
                    self.write_address_register(register, updated_address);
                    true
                } else {
                    false
                };

                let post_increment_committed_early = if move_from_sr_fault
                    && matches!(context.size, Size::Word)
                    && let Some((register, step)) = post_increment
                {
                    self.write_address_register(register, address.wrapping_add(step));
                    true
                } else {
                    false
                };

                let frame_instruction =
                    if matches!(address_mode, AddressMode::AddressWithPreDecrement(_))
                        && matches!(context.size, Size::Word)
                    {
                        if is_pre_decrement_word_access_fault {
                            context.opcode_bits
                        } else {
                            self.bus
                                .read_16(self.extension_base_pc(context.consumed_words))?
                        }
                    } else {
                        context.opcode_bits
                    };

                let error_ctx = MoveAddressErrorContext {
                    size: context.size,
                    opcode_bits: frame_instruction,
                    destination_cycle: !move_from_sr_fault,
                    address_mode,
                    consumed_words: context.consumed_words,
                    source_mode: context.source_mode,
                    error_profile: MoveAddressErrorProfile::Move,
                };
                if let Some(cycles) = self.raise_move_address_error_if_unaligned(
                    if pre_decrement.is_some() && matches!(context.size, Size::Long) {
                        address.wrapping_add(2)
                    } else {
                        address
                    },
                    error_ctx,
                )? {
                    return Ok(MoveExecFlow::AddressError(cycles));
                }

                if pre_decrement.is_some() && matches!(context.size, Size::Long) {
                    self.bus
                        .write_16(Self::mask_address(address.wrapping_add(2)), value as u16)?;
                    self.bus
                        .write_16(Self::mask_address(address), (value >> 16) as u16)?;
                } else {
                    self.write_sized_value(address, value, context.size)?;
                }
                if let Some((register, updated_address)) = pre_decrement
                    && !pre_decrement_committed_early
                {
                    self.write_address_register(register, updated_address);
                }
                if let Some((register, step)) = post_increment
                    && !post_increment_committed_early
                {
                    self.write_address_register(register, address.wrapping_add(step));
                }
            }
        }

        Ok(MoveExecFlow::Completed(()))
    }

    fn raise_move_address_error_if_unaligned(
        &mut self,
        address: u32,
        context: MoveAddressErrorContext<'_>,
    ) -> Result<Option<u8>, M68kError> {
        if !matches!(context.size, Size::Word | Size::Long) || (address & 1) == 0 {
            return Ok(None);
        }

        let program_space = matches!(
            context.address_mode,
            AddressMode::PCWithDisplacement | AddressMode::PCWithIndex
        );
        let function_code = if self.registers.status.sys().supervisor_state() {
            if program_space { 0x06 } else { 0x05 }
        } else if program_space {
            0x02
        } else {
            0x01
        };

        let base = match context.error_profile {
            MoveAddressErrorProfile::MoveA => {
                if matches!(
                    context.address_mode,
                    AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
                ) {
                    0x50
                } else {
                    0x70
                }
            }
            MoveAddressErrorProfile::Chk => {
                if matches!(
                    context.address_mode,
                    AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
                ) {
                    0x90
                } else {
                    0xB0
                }
            }
            MoveAddressErrorProfile::Move => {
                // WinUAE formula: mode word = (opcode & ~31) | R/W | N/I | FC
                // R/W: bit 4 — set (0x10) for read (source fault), clear for write (destination
                // fault). N/I: bit 3 — set for group-1-generating instructions; regular MOVE is
                // never a group-1 instruction so this is always 0. Bits 7-5 come directly from
                // the opcode bits 7-5 (i.e. low byte's upper nibble).
                let rw_bit: u8 = if context.destination_cycle {
                    0x00
                } else {
                    0x10
                };
                (context.opcode_bits as u8 & 0xE0) | rw_bit
            }
        };
        let ssw_low = base | function_code;

        let base_pc = self
            .registers
            .pc
            .wrapping_add(2)
            .wrapping_add(context.consumed_words.wrapping_mul(2));
        let stacked_pc = match context.address_mode {
            AddressMode::AddressWithPreDecrement(_)
                if context.destination_cycle || matches!(context.size, Size::Word) =>
            {
                base_pc.wrapping_add(2)
            }
            AddressMode::AddressWithPostIncrement(_) if context.destination_cycle => {
                base_pc.wrapping_add(2)
            }
            AddressMode::Address(_) if context.destination_cycle => base_pc.wrapping_add(2),
            AddressMode::AddressWithDisplacement(_) | AddressMode::AddressWithIndex(_)
                if context.destination_cycle =>
            {
                base_pc.wrapping_add(2)
            }
            AddressMode::AbsoluteShort => base_pc.wrapping_add(2),
            AddressMode::AbsoluteLong => {
                if context.destination_cycle && source_mode_reads_memory(context.source_mode) {
                    base_pc.wrapping_add(2)
                } else {
                    base_pc.wrapping_add(4)
                }
            }
            _ => base_pc,
        };

        self.raise_address_error_with_custom_ssw(
            address,
            context.opcode_bits,
            ssw_low,
            stacked_pc,
        )?;

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }
}

pub(super) fn sign_extend_word(value: u32) -> u32 {
    value as i16 as u32
}

pub(super) fn source_mode_reads_memory(mode: Option<AddressMode>) -> bool {
    matches!(
        mode,
        Some(AddressMode::Address(_))
            | Some(AddressMode::AddressWithPostIncrement(_))
            | Some(AddressMode::AddressWithPreDecrement(_))
            | Some(AddressMode::AddressWithDisplacement(_))
            | Some(AddressMode::AddressWithIndex(_))
            | Some(AddressMode::AbsoluteShort)
            | Some(AddressMode::AbsoluteLong)
            | Some(AddressMode::PCWithDisplacement)
            | Some(AddressMode::PCWithIndex)
    )
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(super) fn resolve_indexed_address(&self, base: u32, extension: &BriefExtensionWord) -> u32 {
        let index = extension.index_value_with(&self.registers.data, |register| {
            self.read_address_register(register)
        });
        let displacement = extension.displacement_u32();
        base.wrapping_add(index).wrapping_add(displacement)
    }

    pub(super) fn resolve_address_mode_at(
        &self,
        address_mode: AddressMode,
        base_pc: u32,
        opcode_bits: u16,
        allow_pc_relative: bool,
    ) -> Result<(u32, u32), M68kError> {
        match address_mode {
            AddressMode::Address(reg) => Ok((self.read_address_register(reg as usize), 0)),
            AddressMode::AddressWithDisplacement(reg) => {
                let extension = self.bus.read_16(base_pc)?;
                let displacement = sign_extend_word(extension as u32);
                let address = self
                    .read_address_register(reg as usize)
                    .wrapping_add(displacement);
                Ok((address, 1))
            }
            AddressMode::AddressWithIndex(reg) => {
                let extension = BriefExtensionWord::from_bits(self.bus.read_16(base_pc)?);
                let base = self.read_address_register(reg as usize);
                let address = self.resolve_indexed_address(base, &extension);
                Ok((address, 1))
            }
            AddressMode::AbsoluteShort => {
                let address = sign_extend_word(self.bus.read_16(base_pc)? as u32);
                Ok((address, 1))
            }
            AddressMode::AbsoluteLong => {
                let address = self.bus.read_32(base_pc)?;
                Ok((address, 2))
            }
            AddressMode::PCWithDisplacement if allow_pc_relative => {
                let extension = self.bus.read_16(base_pc)?;
                let displacement = sign_extend_word(extension as u32);
                Ok((base_pc.wrapping_add(displacement), 1))
            }
            AddressMode::PCWithIndex if allow_pc_relative => {
                let extension = BriefExtensionWord::from_bits(self.bus.read_16(base_pc)?);
                let address = self.resolve_indexed_address(base_pc, &extension);
                Ok((address, 1))
            }
            _ => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }
}
