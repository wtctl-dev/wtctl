use std::os::unix::process::CommandExt;
use std::process::Command;

/// Makes the program that `command` starts independent of whoever runs this
/// one. Call it right before the start.
pub fn detach(command: &mut Command) {
    // A terminal sends an interrupt, and the hangup when it closes, to the
    // process group in its foreground. A group of the program's own is never
    // that one.
    command.process_group(0);

    // Files that were open when this process began would stay open for as long
    // as the program runs. A caller that waits for the end of a pipe, or holds
    // a lock on a file, would then wait for that long. The standard streams are
    // not affected.
    close_fds::set_fds_cloexec(3, &[]);
}
