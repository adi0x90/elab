#![cfg(unix)]
use elab_core::Machine;
use elab_gdb::Gdb;
use std::os::unix::fs::PermissionsExt;

#[test]
fn repeated_stop_at_same_address_steps_over_before_rearm() {
    let dir = std::env::temp_dir().join(format!("elab-stop-rearm-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("gdb");
    let log = dir.join("commands");
    std::fs::write(
        &script,
        r##"#!/bin/sh
# SYNTHETIC GDB/MI protocol fixture, not hardware evidence.
pc=0
armed=0
stepped=0
while IFS= read -r cmd; do
  printf '%s\n' "$cmd" >> "$ELAB_TEST_LOG"
  case "$cmd" in
    '-break-insert'*)
      armed=1
      printf '%s\n' '^done,bkpt={number="1",type="breakpoint"}' ;;
    '-exec-step-instruction')
      stepped=1
      if [ "$pc" = "0x1000" ]; then pc=0x1002; fi
      printf '%s\n' '^running' '*running,thread-id="all"'
      printf '%s\n' "*stopped,reason=\"end-stepping-range\",frame={addr=\"$pc\"}" ;;
    '-exec-continue')
      if [ "$armed" -eq 1 ] && [ "$pc" = "0x1000" ] && [ "$stepped" -eq 0 ]; then
        printf '%s\n' '^error,msg="breakpoint immediately re-fired at current pc"'
      else
        armed=0
        stepped=0
        pc=0x1000
        printf '%s\n' '^running' '*running,thread-id="all"'
        printf '%s\n' '*stopped,reason="breakpoint-hit",frame={addr="0x1000"}'
      fi ;;
    '-interpreter-exec console "monitor halt"')
      printf '%s\n' '^done' ;;
    '-data-evaluate-expression '*)
      printf '%s\n' "^done,value=\"$pc\"" ;;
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
    assert_eq!(Machine::stop(&mut gdb, 0x1000, None).unwrap(), 0x1000);
    assert_eq!(Machine::stop(&mut gdb, 0x1000, None).unwrap(), 0x1000);
    gdb.detach().unwrap();

    let commands = std::fs::read_to_string(&log).unwrap();
    assert!(commands.contains("-exec-step-instruction"));

    std::env::remove_var("ELAB_GDB");
    std::env::remove_var("ELAB_TEST_LOG");
    std::fs::remove_dir_all(&dir).unwrap();
}
