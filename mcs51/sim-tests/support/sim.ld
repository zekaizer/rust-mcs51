/* An 8052 with 256 bytes of internal RAM and 32 KiB of XDATA, half of them for the program. */
ENTRY(reset)
MEMORY {
  CODE (rx) : ORIGIN = 0, LENGTH = 0x10000
  XRAM (rw) : ORIGIN = 0, LENGTH = 0x4000
  IRAM (rw) : ORIGIN = 0, LENGTH = 0x100
}
/* Stacks of tasks by the names that the programs use: `blink` alone with 96 bytes, or `first` and `second` with 56 each.
   mcs51-ld computes and places them. */
__mcs51_task_blink_stack_start = 0xa0;
__mcs51_task_first_stack_start = 0x90;
__mcs51_task_second_stack_start = 0xc8;
SECTIONS {
  .vectors 0 : { KEEP(*(.vectors)) } > CODE
  .vector0 0x03 : { KEEP(*(.mcs51.vector.0)) } > CODE
  .vector1 0x0b : { KEEP(*(.mcs51.vector.1)) } > CODE
  .vector2 0x13 : { KEEP(*(.mcs51.vector.2)) } > CODE
  .vector3 0x1b : { KEEP(*(.mcs51.vector.3)) } > CODE
  .vector4 0x23 : { KEEP(*(.mcs51.vector.4)) } > CODE
  .vector5 0x2b : { KEEP(*(.mcs51.vector.5)) } > CODE
  .vector6 0x33 : { KEEP(*(.mcs51.vector.6)) } > CODE
  .startup 0x3b : { *(.startup) } > CODE
  .text : {
    *(.mcs51.common .mcs51.common.*) *(.text .text.*)
    *(.rodata .rodata.* .mcs51.code.rodata .mcs51.code.rodata.*)
  } > CODE
  .data : {
    __mcs51_data_start = .;
    *(.data .data.* .mcs51.xdata.init .mcs51.xdata.init.*)
    __mcs51_data_end = .;
  } > XRAM AT> CODE
  __mcs51_data_load = LOADADDR(.data);
  __mcs51_data_size = SIZEOF(.data);
  .bss (NOLOAD) : {
    __bss_start = .;
    *(.bss .bss.* .mcs51.xdata.bss .mcs51.xdata.bss.* COMMON)
  } > XRAM
  __bss_size = SIZEOF(.bss);
  /* Virtual registers: 0x30 to 0x47. The start-up code clears internal RAM. */
  __mcs51_registers = 0x30;
  .idata 0x48 : {
    __mcs51_idata_start = .;
    *(.mcs51.data1 .mcs51.data1.init .mcs51.data1.init.*)
    __direct_data_end = .;
    *(.mcs51.data2 .mcs51.data2.init .mcs51.data2.init.*)
    __mcs51_idata_end = .;
  } > IRAM AT> CODE
  __mcs51_idata_load = LOADADDR(.idata);
  .iram (NOLOAD) : {
    *(.mcs51.data1.bss .mcs51.data1.bss.*)
    __direct_bss_end = .;
    *(.mcs51.data2.bss .mcs51.data2.bss.*)
    __stack_start = .;
  } > IRAM
  .comment 0 : { *(.comment) }
  .mcs51.calls 0 : { *(.mcs51.calls) }
  .symtab 0 : { *(.symtab) }
  .strtab 0 : { *(.strtab) }
  .shstrtab 0 : { *(.shstrtab) }
  /* Debug information of DWARF 2 to 5, which stays in the ELF file. */
  .debug_abbrev 0 : { *(.debug_abbrev) }
  .debug_addr 0 : { *(.debug_addr) }
  .debug_aranges 0 : { *(.debug_aranges) }
  .debug_frame 0 : { *(.debug_frame) }
  .debug_info 0 : { *(.debug_info) }
  .debug_line 0 : { *(.debug_line) }
  .debug_line_str 0 : { *(.debug_line_str) }
  .debug_loc 0 : { *(.debug_loc) }
  .debug_loclists 0 : { *(.debug_loclists) }
  .debug_names 0 : { *(.debug_names) }
  .debug_ranges 0 : { *(.debug_ranges) }
  .debug_rnglists 0 : { *(.debug_rnglists) }
  .debug_str 0 : { *(.debug_str) }
  .debug_str_offsets 0 : { *(.debug_str_offsets) }
  .unsupported : { *(.mcs51.pdata* .mcs51.bit*) }
}
ASSERT(SIZEOF(.unsupported) == 0, "the start-up code of the simulator tests has nothing for PDATA and bits")
/* From 0x80, a direct address is a special function register. */
ASSERT((__direct_data_end <= 0x80 || __direct_data_end == ADDR(.idata))
       && (__direct_bss_end <= 0x80 || __direct_bss_end == ADDR(.iram)),
       "the variables with direct addresses do not fit below 0x80 in internal RAM")
/* A backend that does not know the section leaves the address of the handler there, and the processor would run it. */
ASSERT(SIZEOF(.vector0) != 2 && SIZEOF(.vector1) != 2 && SIZEOF(.vector2) != 2
       && SIZEOF(.vector3) != 2 && SIZEOF(.vector4) != 2 && SIZEOF(.vector5) != 2,
       "the backend does not make interrupt vectors")
