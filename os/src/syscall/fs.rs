use crate::{sbi::console_putchar, task::with_current_space};

const FD_STDOUT: usize = 1;

pub fn sys_write(fd: usize, buffer: *const u8, len: usize) -> isize {
    if fd != FD_STDOUT || len > isize::MAX as usize {
        return -1;
    }

    with_current_space(|space| {
        let Some(chunks) = space.read_buffer(buffer as usize, len) else {
            return -1;
        };
        for chunk in chunks {
            for &byte in chunk {
                console_putchar(byte as usize);
            }
        }
        len as isize
    })
}
