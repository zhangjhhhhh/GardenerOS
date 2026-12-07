use core::fmt::{self, Write};

struct OutputLine {
    bytes: [u8; 64],
    len: usize,
}

impl Write for OutputLine {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        let destination = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
        destination.copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn print_line(args: fmt::Arguments) {
    let mut line = OutputLine {
        bytes: [0; 64],
        len: 0,
    };
    line.write_fmt(args).unwrap();
    // Emit each line in a single syscall so preemption cannot split the output.
    user_lib::write(1, &line.bytes[..line.len]);
}

pub fn run(base: u64) -> i32 {
    const LEN: usize = 100;
    const MODULUS: u64 = 998_244_353;
    const ITERATIONS: usize = 200_000;

    let mut powers = [0; LEN];
    let mut current = 0;
    powers[current] = 1;
    for i in 1..=ITERATIONS {
        let next = (current + 1) % LEN;
        powers[next] = powers[current] * base % MODULUS;
        current = next;
        if i % 10_000 == 0 {
            print_line(format_args!("power_{} [{}/{}]\n", base, i, ITERATIONS));
        }
    }
    print_line(format_args!("{}^{} = {}\n", base, ITERATIONS, powers[current]));
    print_line(format_args!("Test power_{} OK!\n", base));
    0
}
