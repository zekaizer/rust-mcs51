//! Where the emulator and ucsim 0.8.15 differ on purpose.
//!
//! Each case is a program that shows one difference, with the reason why the emulator does it its way. The pages are
//! those of the MCS-51 Microcontroller Family User's Manual, Intel, February 1994. The random tests stay away from these
//! differences, or [`Comparison`](crate::compare::Comparison) makes the emulator do what ucsim does.

use mcs51_emu::peripherals::Standard8052;
use mcs51_emu::{Config, Image, Machine};

use crate::compare::drive;
use crate::s51::{self, End, File, Levels};
use crate::state::State;

pub struct Case {
    pub what: &'static str,
    /// What the manual says, and what ucsim does.
    why: &'static str,
    /// The code at MAIN. After it, the program jumps to itself.
    main: &'static [u8],
    /// Clocks after the start of `main` at which to compare.
    clocks: u64,
    /// The places that differ: in the emulator and in ucsim.
    differ: &'static [(&'static str, u64, u64)],
}

/// Something outside pulls P2.0 low. Only the case of `movx @ri` depends on it.
const LEVELS: Levels = [0xff, 0xff, 0xfe, 0xff];

/// Where `main` starts, after the code that clears internal RAM.
const MAIN: usize = 0x0046;
/// Clocks until then.
const START: u64 = 24 + 12 + 255 * 36;

#[rustfmt::skip]
pub const CASES: &[Case] = &[
    Case {
        what: "the parity flag after a write to PSW",
        why: "2-11: P is set or cleared by hardware in each instruction cycle. ucsim keeps what the program writes until \
              A changes.",
        main: &[
            0x75, 0xd0, 0x01,       // mov psw,#1
            0xa2, 0xd0,             // mov c,psw.0
        ],
        clocks: 36,
        differ: &[("PSW", 0x00, 0x80)],
    },
    Case {
        what: "push sp",
        why: "2-64: (SP) <- (SP) + 1, then ((SP)) <- (direct). ucsim stores the value before.",
        main: &[0xc0, 0x81],        // push sp
        clocks: 24,
        differ: &[("iram[0x08]", 0x08, 0x07)],
    },
    Case {
        what: "the register bank after a bit instruction",
        why: "2-11: RS0 and RS1 select the bank, and PSW is bit addressable. ucsim changes the bank only when a program \
              writes all of PSW.",
        main: &[
            0xd2, 0xd3,             // setb rs0
            0x78, 0x5a,             // mov r0,#0x5a
        ],
        clocks: 24,
        differ: &[("iram[0x00]", 0x00, 0x5a), ("iram[0x08]", 0x5a, 0x00)],
    },
    Case {
        what: "the time of the entry of an interrupt",
        why: "3-25: the call takes two machine cycles. In ucsim it takes one, in which no timer counts.",
        main: &[
            0x75, 0xa8, 0x82,       // mov ie,#0x82
            0x00,                   // nop
            0xd2, 0x8d,             // setb tf0
        ],
        clocks: 60,
        differ: &[("clock", START + 72, START + 60)],
    },
    Case {
        what: "requests of different priority at the same time",
        why: "3-24: the one of higher priority is serviced; 3-25: one that comes while the call to a handler of lower \
              priority is made is served before any instruction of that handler. ucsim enters the first one in the order \
              of polling, does one instruction there and only then goes on to the other.",
        main: &[
            0x75, 0x88, 0x0f,       // mov tcon,#0x0f           ie0 and ie1
            0x75, 0xb8, 0x04,       // mov ip,#4                px1
            0x75, 0xa8, 0x85,       // mov ie,#0x85
            0x00,                   // nop
        ],
        clocks: 109,
        differ: &[("PC", 0x14, 0x13), ("SP", 0x09, 0x0b), ("TCON", 0x07, 0x05), ("iram[0x0a]", 0x00, 0x04)],
    },
    Case {
        what: "the instruction after a write to IE or IP",
        why: "3-24: after RETI or any write to IE or IP, one more instruction runs before an interrupt. In ucsim it does so \
              only after a write to all of IE.",
        main: &[
            0x75, 0xa8, 0x02,       // mov ie,#2
            0xd2, 0x8d,             // setb tf0
            0xd2, 0xaf,             // setb ea
            0x00,                   // nop
        ],
        clocks: 60,
        differ: &[("PC", 0x4e, 0x0b), ("SP", 0x07, 0x09), ("TCON", 0x20, 0x00), ("iram[0x08]", 0x00, 0x4d)],
    },
    Case {
        what: "the instruction after a read of IE or IP",
        why: "The manual says both: any write (3-24), any access (3-25). The emulator waits, ucsim does not.",
        main: &[
            0xd2, 0x8d,             // setb tf0
            0x75, 0xa8, 0x82,       // mov ie,#0x82
            0xe5, 0xa8,             // mov a,ie
            0x00,                   // nop
        ],
        clocks: 60,
        differ: &[("PC", 0x4e, 0x0b), ("SP", 0x07, 0x09), ("TCON", 0x20, 0x00), ("iram[0x08]", 0x00, 0x4d)],
    },
    Case {
        what: "the request of an external interrupt after its level has gone",
        why: "3-25: the inverted level of the pin is latched into IE0 in every machine cycle. ucsim sets IE0 and leaves it.",
        main: &[
            0x75, 0xb0, 0xfb,       // mov p3,#0xfb             int0 low
            0x00,                   // nop
            0x75, 0xb0, 0xff,       // mov p3,#0xff
            0x00,                   // nop
        ],
        clocks: 72,
        differ: &[("TCON", 0x00, 0x02)],
    },
    Case {
        what: "when a write counts",
        why: "3-7: a new value arrives in the latch of a port at the end of the last cycle of the instruction. The emulator \
              takes this for all registers. In ucsim the timer already counts the time of the instruction that starts it.",
        main: &[
            0xd2, 0x8c,             // setb tr0
            0x00,                   // nop
        ],
        clocks: 24,
        differ: &[("TL0", 0x01, 0x02)],
    },
    Case {
        what: "the upper three bits of TL0 in mode 0",
        why: "3-10: they are indeterminate and should be ignored. They count in the emulator. In ucsim they stay as they are \
              until the lower five bits overflow, and are 0 then.",
        main: &[
            0x75, 0x8a, 0x5e,       // mov tl0,#0x5e
            0xd2, 0x8c,             // setb tr0
            0x00, 0x00, 0x00,       // nop; nop; nop
        ],
        clocks: 72,
        differ: &[("TL0", 0x61, 0x02)],
    },
    Case {
        what: "timer 1 while timer 0 is in mode 3",
        why: "3-11: it runs, whatever TR1 is, unless it is in its own mode 3. In ucsim it stands still.",
        main: &[
            0x75, 0x89, 0x13,       // mov tmod,#0x13
            0x00, 0x00, 0x00, 0x00, // nop; nop; nop; nop
        ],
        clocks: 72,
        differ: &[("TL1", 0x04, 0x00)],
    },
    Case {
        what: "pulses on T0",
        why: "3-10: a counter goes up by one for each fall of its pin. In ucsim it goes up by two for each rise.",
        main: &[
            0x75, 0x89, 0x05,       // mov tmod,#5
            0xd2, 0x8c,             // setb tr0
            0xc2, 0xb4, 0x00,       // clr p3.4; nop
            0xd2, 0xb4, 0x00,       // setb p3.4; nop
            0xc2, 0xb4, 0x00,
            0xd2, 0xb4, 0x00,
            0xc2, 0xb4, 0x00,
            0xd2, 0xb4, 0x00,
        ],
        clocks: 180,
        differ: &[("TL0", 0x03, 0x06)],
    },
    Case {
        what: "pulses on T2",
        why: "3-12: with C/T2 = 1, timer 2 counts pulses on its pin. In ucsim it still counts machine cycles.",
        main: &[
            0x75, 0xc8, 0x06,       // mov t2con,#6
            0x00, 0x00,             // nop; nop
        ],
        clocks: 48,
        differ: &[("TL2", 0x00, 0x04)],
    },
    Case {
        what: "a fall of T2EX before EXEN2 is set",
        why: "3-13: EXEN2 = 0 makes timer 2 ignore events at T2EX. In ucsim EXF2 rises for the old fall once EXEN2 is 1.",
        main: &[
            0xc2, 0x91,             // clr p1.1
            0x00,                   // nop
            0x75, 0xc8, 0x08,       // mov t2con,#8
            0x00,                   // nop
        ],
        clocks: 60,
        differ: &[("T2CON", 0x08, 0x48)],
    },
    Case {
        what: "the timers in idle mode",
        why: "3-28: the clock of the processor stops, but not that of the interrupts, the timers and the serial port. In \
              ucsim the timers stop.",
        main: &[
            0xd2, 0x8c,             // setb tr0
            0x43, 0x87, 0x01,       // orl pcon,#1
        ],
        clocks: 120,
        differ: &[("TL0", 0x09, 0x03)],
    },
    Case {
        what: "the time of a byte in mode 0 of the serial port",
        why: "3-17: TI rises in the tenth machine cycle after the write to SBUF. In ucsim it does so after seven.",
        main: &[0x75, 0x99, 0x55],  // mov sbuf,#0x55
        clocks: 24 + 8 * 12,
        differ: &[("SCON", 0x00, 0x02)],
    },
    Case {
        what: "the time of a byte in mode 1 of the serial port",
        why: "3-20: the transmitter starts at the next rollover of the divider by 16, which runs all the time, and TI rises \
              at the tenth one after the write to SBUF. That is after nine to ten bits. In ucsim it is always after ten.",
        main: &[
            0x75, 0x98, 0x40,       // mov scon,#0x40
            0x75, 0x89, 0x20,       // mov tmod,#0x20
            0x75, 0x8d, 0xff,       // mov th1,#0xff
            0x75, 0x8b, 0xff,       // mov tl1,#0xff
            0xd2, 0x8e,             // setb tr1                 a bit takes 32 machine cycles
            0x7f, 0x0c, 0xdf, 0xfe, // mov r7,#12; djnz r7,.
            0x75, 0x99, 0x55,       // mov sbuf,#0x55
        ],
        clocks: 96 + 12 + 12 + 12 * 24 + 24 + 305 * 12,
        differ: &[("SCON", 0x42, 0x40)],
    },
    Case {
        what: "the baud rate of mode 2 of the serial port",
        why: "3-15: it is 1/64 of the frequency of the oscillator, or 1/32 with SMOD. In ucsim it is twice as much.",
        main: &[
            0x75, 0x98, 0x80,       // mov scon,#0x80
            0x75, 0x99, 0x55,       // mov sbuf,#0x55
        ],
        clocks: 48 + 11 * 32,
        differ: &[("SCON", 0x80, 0x82)],
    },
    Case {
        what: "receiving in mode 0 of the serial port",
        why: "3-17: REN = 1 and RI = 0 start it, and RI rises in the tenth machine cycle. The pin is high here, as nothing \
              is connected to it. In ucsim nothing comes in.",
        main: &[0x75, 0x98, 0x10],  // mov scon,#0x10
        clocks: 24 + 20 * 12,
        differ: &[("SCON", 0x11, 0x10), ("SBUF", 0xff, 0x00)],
    },
    Case {
        what: "the high byte of the address of movx @ri",
        why: "3-9: it is the contents of the SFR of P2. ucsim takes the pins, and here something outside pulls P2.0 low.",
        main: &[
            0x90, 0xfe, 0x00,       // mov dptr,#0xfe00
            0xf0,                   // movx @dptr,a
            0x04,                   // inc a
            0x90, 0xff, 0x00,       // mov dptr,#0xff00
            0xf0,                   // movx @dptr,a
            0x78, 0x00,             // mov r0,#0
            0xe2,                   // movx a,@r0
        ],
        clocks: 144,
        differ: &[("PSW", 0x01, 0x00), ("ACC", 0x01, 0x00)],
    },
    Case {
        what: "movc past the end of program memory",
        why: "2-57: the address is the sum of A and the 16 bits of DPTR or the program counter. The emulator goes on at 0, as \
              `jmp @a+dptr` does. ucsim reads 0.",
        main: &[
            0x74, 0xff,             // mov a,#0xff
            0x02, 0xff, 0xf0,       // ljmp 0xfff0              movc a,@a+pc
        ],
        clocks: 60,
        differ: &[("ACC", 0x5a, 0x00)],
    },
];

impl Case {
    fn image(&self) -> Image {
        let mut code = vec![0; 0x1_0000];
        let mut put = |address: usize, bytes: &[u8]| code[address..address + bytes.len()].copy_from_slice(bytes);
        put(0, &[0x80, 0x3e]); // sjmp 0x40
        for number in 0..6 {
            put(8 * number + 3, &[0x04, 0x80, 0xfe]); // inc a; sjmp .
        }
        put(0x40, &[0x78, 0xff, 0x76, 0x00, 0xd8, 0xfc]); // mov r0,#0xff; 1$: mov @r0,#0; djnz r0,1$
        put(MAIN, self.main);
        put(MAIN + self.main.len(), &[0x80, 0xfe]); // sjmp .
        put(0xf0, &[0x5a]);
        put(0xfff0, &[0x83]); // movc a,@a+pc
        Image::from_binary(0, &code)
    }

    /// Fails unless the machines differ in exactly the way described here.
    pub fn check(&self) -> Result<(), String> {
        let image = self.image();
        let start = s51::start(0)?;
        let end = START + self.clocks;
        let mut machine = Machine::new(Config::default(), Standard8052::default());
        machine.load(&image);
        machine.bus.iram = start.iram;
        machine.bus.xdata = start.xdata;
        drive(&mut machine.bus.pins, LEVELS);
        while machine.bus.clock < end {
            machine.step().map_err(|fault| format!("{}: {fault}", self.what))?;
        }
        let ucsim = s51::run(&File::of(&image), 0, LEVELS, End::Clock(end))?.end;
        let found = State::of(&mut machine).differences(&ucsim);
        let same = found.iter().map(|(place, a, b)| (place.as_str(), *a, *b)).eq(self.differ.iter().copied());
        if same { Ok(()) } else { Err(format!("{}: {found:#x?}, not {:#x?}\n{}", self.what, self.differ, self.why)) }
    }
}
