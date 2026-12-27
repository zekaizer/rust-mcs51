/* An 8052 with 256 bytes of internal RAM and XDATA at 0x0100. Globals can be in either, whatever plain pointers mean. */
ENTRY(reset)
MEMORY {
  CODE (rx) : ORIGIN = 0, LENGTH = 0x10000
  XRAM (rw) : ORIGIN = 0x0100, LENGTH = 0x7A00
  DATA_RAM (rw) : ORIGIN = 0, LENGTH = 0x100
}
SECTIONS {
  .vectors 0 : { KEEP(*(.vectors)) } > CODE
  .vector.0 0x0003 : { KEEP(*(.mcs51.vector.0)) } > CODE
  .vector.1 0x000b : { KEEP(*(.mcs51.vector.1)) } > CODE
  .vector.2 0x0013 : { KEEP(*(.mcs51.vector.2)) } > CODE
  .vector.3 0x001b : { KEEP(*(.mcs51.vector.3)) } > CODE
  .vector.4 0x0023 : { KEEP(*(.mcs51.vector.4)) } > CODE
  .vector.5 0x002b : { KEEP(*(.mcs51.vector.5)) } > CODE
  .text 0x0030 : {
    *(.text.startup)
    *(.mcs51.common .mcs51.common.*) *(.text .text.*)
    *(.rodata .rodata.* .mcs51.code.rodata .mcs51.code.rodata.*)
  } > CODE
  .data : {
    __mcs51_data_start = .;
    *(.data .data.* .mcs51.xdata.init .mcs51.xdata.init.*)
    __mcs51_data_end = .;
  } > XRAM AT> CODE
  __mcs51_data_load = LOADADDR(.data);
  .bss (NOLOAD) : {
    __bss_start = .;
    *(.bss .bss.* .mcs51.xdata.bss .mcs51.xdata.bss.* COMMON)
    __bss_end = .;
  } > XRAM
  /* The virtual registers end here. */
  .idata __mcs51_registers_end : {
    __mcs51_idata_start = .;
    *(.mcs51.data1 .mcs51.data1.init.*)
    __direct_data_end = .;
    *(.mcs51.data2 .mcs51.data2.init.*)
    __mcs51_idata_end = .;
  } > DATA_RAM AT> CODE
  __mcs51_idata_load = LOADADDR(.idata);
  .ibss (NOLOAD) : {
    *(.mcs51.data1.bss .mcs51.data1.bss.*)
    __direct_bss_end = .;
    *(.mcs51.data2.bss .mcs51.data2.bss.*)
    __stack_start = .;
  } > DATA_RAM
  .unsupported : { *(.mcs51.pdata* .mcs51.bit*) }
}
ASSERT(SIZEOF(.unsupported) == 0, "PDATA or BIT globals: startup code does not handle them")
/* From 0x80, a direct address is a special function register. */
ASSERT((__direct_data_end <= 0x80 || __direct_data_end == ADDR(.idata))
       && (__direct_bss_end <= 0x80 || __direct_bss_end == ADDR(.ibss)),
       "the variables with direct addresses do not fit below 0x80 in internal RAM")
