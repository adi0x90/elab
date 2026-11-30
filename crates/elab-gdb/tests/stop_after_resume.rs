#![cfg(unix)]
use elab_core::Machine;
use elab_gdb::Gdb;
use std::os::unix::fs::PermissionsExt;

#[test]
fn stop_after_resume_interrupts_running_target() {
    let dir = std::env::temp_dir().join(format!("elab-stop-resume-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("gdb");
    let log = dir.join("commands");
    std::fs::write(
        &script,
        r##"#!/bin/sh
# SYNTHETIC GDB/MI protocol fixture, not hardware evidence.
running=0
continues=0
while IFS= read -r cmd; do
  printf '%s\n' "$cmd" >> "$ELAB_TEST_LOG"
  case "$cmd" in
    '-exec-continue')
      continues=$((continues + 1))
      running=1
      printf '%s\n' '^running' '*running,thread-id="all"'
      if [ "$continues" -ge 2 ]; then
        running=0
        printf '%s\n' '*stopped,reason="breakpoint-hit",frame={addr="0x1000"}'
      fi ;;
    '-exec-step-instruction')
      printf '%s\n' '^running'
      printf '%s\n' '*stopped,reason="end-stepping-range",frame={addr="0x1000"}' ;;
    '-exec-interrupt --all')
      printf '%s\n' '^done'
      sleep 0.05
      running=0
      printf '%s\n' '*stopped,reason="signal-received",frame={addr="0x1000"}' ;;
    '-interpreter-exec console "monitor halt"')
      if [ "$running" -eq 1 ]; then
        printf '%s\n' '^error,msg="Cannot execute this command while the target is running."'
      else
        printf '%s\n' '^done'
      fi ;;
    '-break-insert'*)
      if [ "$running" -eq 1 ]; then
        printf '%s\n' '^error,msg="Cannot execute this command while the target is running."'
      else
        printf '%s\n' '^done,bkpt={number="1",type="breakpoint",addr="0x1000"}'
      fi ;;
    '-data-evaluate-expression '*)
      printf '%s\n' '^done,value="0x1000"' ;;
    '-gdb-exit') exit 0 ;;
    *) printf '%s\n' '^done' ;;
  esac
done
"##,
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("ELAB_GDB", &script);
    std::env::set_var("ELAB_TEST_LOG", &log);

    let mut gdb = Gdb::new("unused.elf").unwrap();
    gdb.set_timeout_ms(500);
    Machine::resume(&mut gdb).unwrap();
    let pc = Machine::stop(&mut gdb, 0x1000, None).unwrap();
    assert_eq!(pc, 0x1000);
    gdb.detach().unwrap();

    let commands = std::fs::read_to_string(&log).unwrap();
    assert!(commands.contains("-exec-interrupt --all"));
    assert!(!commands.contains("monitor halt"));

    std::env::remove_var("ELAB_GDB");
    std::env::remove_var("ELAB_TEST_LOG");
    std::fs::remove_dir_all(&dir).unwrap();
}
