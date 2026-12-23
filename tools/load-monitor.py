"""Record Linux guest pressure while a low-load command is running."""
import datetime
import os
from pathlib import Path
import resource
import shutil
import signal
import subprocess
import sys
import time


def disk_reserves(root):
    # The ext4 filesystem can report hundreds of GiB free even when the
    # Windows volume backing its dynamically growing VHDX is nearly full.
    target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).absolute()
    while not target.exists():
        target = target.parent
    yield target, 8
    if "microsoft" in os.uname().release.lower():
        drive = Path(os.environ.get("JAVAWC_WSL_HOST_DRIVE", "/mnt/c"))
        if not drive.is_mount():
            raise OSError(f"cannot check WSL host volume {drive}, set JAVAWC_WSL_HOST_DRIVE")
        yield drive, 16


def snapshot():
    mem = {}
    for line in Path("/proc/meminfo").read_text().splitlines():
        key, value = line.split(":", 1)
        if key in ("MemAvailable", "SwapFree", "Dirty", "Writeback"):
            mem[key] = int(value.split()[0]) // 1024
    fields = [f"{key}_MiB={value}" for key, value in mem.items()]
    for kind in ("cpu", "memory", "io"):
        path = Path("/proc/pressure") / kind
        if path.exists():
            fields.append(f"{kind}_pressure_{path.read_text().split()[1]}")
    return " ".join(fields)


def main():
    root = Path(os.environ["JAVAWC_LOW_LOAD_ROOT"])
    try:
        volumes = list(disk_reserves(root))
        for path, reserve in volumes:
            free = shutil.disk_usage(path).free / 2**30
            if free < reserve:
                print(f"low-load: {path} has {free:.2f} GiB free "
                      f"(minimum {reserve} GiB). Command not started.", file=sys.stderr)
                return 75
    except OSError as exc:
        print(f"low-load: {exc}", file=sys.stderr)
        return 75
    # Select from the inherited mask, which may be sparse or contain just one CPU.
    cpus = sorted(os.sched_getaffinity(0))[:4]
    os.sched_setaffinity(0, cpus)
    os.environ["CARGO_BUILD_JOBS"] = "1"
    os.environ["RAYON_NUM_THREADS"] = str(len(cpus))
    log = root / "target" / "low-load.log"
    # Avoid storing arbitrary arguments, paths or environment variables.
    args = sys.argv[1:]
    if Path(args[0]).name == "env":
        # Recognize env NAME=value ... bash tests/example.sh without logging values.
        index = 1
        while index < len(args) and "=" in args[index]:
            index += 1
        if index < len(args) and not args[index].startswith("-"):
            args = args[index:]
    command = Path(args[0]).name
    if command in ("bash", "sh") and len(args) > 1 and args[1].endswith(".sh"):
        command = Path(args[1]).name
        if command == "check-native.sh" and os.environ.get("RUSTC_WRAPPER") == str(root / "tests/native-group-size.py"):
            command = "measure-native-size"
    start = time.monotonic()

    previous = None

    def record(event):
        nonlocal previous
        try:
            with open("/proc/stat") as stats:
                ticks = list(map(int, stats.readline().split()[1:9]))
            total, idle = sum(ticks), ticks[3] + ticks[4]
            if previous and total > previous[0]:
                busy = 1 - (idle - previous[1]) / (total - previous[0])
                event += f" guest_busy_pct={100 * busy:.1f}"
            previous = total, idle
            now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
            space = " ".join(f"disk{i}_free_MiB={shutil.disk_usage(p).free // 2**20}"
                             for i, (p, _) in enumerate(volumes))
            line = (f"{now} pid={os.getpid()} cmd={command!r} {event} "
                    f"elapsed={time.monotonic()-start:.1f}s {space} {snapshot()}\n")
            log.parent.mkdir(exist_ok=True)
            with log.open("a", encoding="utf-8") as out:
                out.write(line)
        except OSError:
            # Diagnostics must not change the command's result.
            pass

    record(f"start cpus={len(cpus)}")
    try:
        child = subprocess.Popen(sys.argv[1:])
    except OSError as exc:
        print(exc, file=sys.stderr)
        record("spawn-failed")
        return 127 if isinstance(exc, FileNotFoundError) else 126
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, lambda signum, frame: child.send_signal(signum))
    while True:
        try:
            status = child.wait(timeout=5)
            break
        except subprocess.TimeoutExpired:
            record("running")
        except KeyboardInterrupt:
            child.send_signal(signal.SIGINT)
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    record(f"exit={status} maxrss_KiB={usage.ru_maxrss} "
           f"cpu_s={usage.ru_utime + usage.ru_stime:.2f}")
    return status if status >= 0 else 128 - status


if __name__ == "__main__":
    sys.exit(main())
