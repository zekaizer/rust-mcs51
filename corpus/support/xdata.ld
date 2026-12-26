ENTRY(reset)
MEMORY {
  CODE (rx) : ORIGIN = 0, LENGTH = 0x10000
  XRAM (rw) : ORIGIN = 0x0100, LENGTH = 0x7A00
  DATA_RAM (rw) : ORIGIN = 0, LENGTH = 0x100
}
SECTIONS {
  .vectors 0 : { KEEP(*(.vectors)) } > CODE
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
  /* Virtual registers: 0x30..0x47. */
  .mcs51_data1 0x48 (NOLOAD) : {
    *(.mcs51.data1.bss .mcs51.data2.bss)
    __stack_start = .;
  } > DATA_RAM
  .unsupported : { *(.mcs51.data1 .mcs51.data2 .mcs51.pdata* .mcs51.bit*) }
}
ASSERT(SIZEOF(.unsupported) == 0, "initialized DATA, PDATA or BIT globals: startup code does not handle them")
