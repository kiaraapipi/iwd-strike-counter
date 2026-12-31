"""Measure an isolated Linux release under Xvfb, without native input."""
import os
from pathlib import Path
import subprocess
import tempfile
import time


def sample(process):
    if process.poll() is not None:
        raise RuntimeError("Counter exited during measurement")
    root = Path("/proc") / str(process.pid)
    fields = (root / "stat").read_text().rsplit(")", 1)[1].split()
    cpu = (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")
    rss = int((root / "statm").read_text().split()[1]) * os.sysconf("SC_PAGE_SIZE")
    return time.monotonic(), cpu, rss / 1_000_000


def measure(process, log):
    for _ in range(150):
        if process.poll() is not None:
            break
        if b"IWD_FRAME_READY" in log.read_bytes().splitlines():
            break
        time.sleep(0.2)
    if b"IWD_FRAME_READY" not in log.read_bytes().splitlines():
        print(log.read_text(errors="replace")[-2000:])
        raise RuntimeError("No counter frame within 30 seconds")
    time.sleep(5)
    initial = log.read_bytes().splitlines().count(b"IWD_FRAME_READY")
    start, baseline, _ = sample(process)
    memory = []
    for _ in range(30):
        time.sleep(1)
        end, cpu, rss = sample(process)
        memory.append(rss)
    usage = 100 * (cpu - baseline) / (end - start)
    frames = log.read_bytes().splitlines().count(b"IWD_FRAME_READY") - initial
    rollup = (Path("/proc") / str(process.pid) / "smaps_rollup").read_text()
    private = sum(int(line.split()[1]) for line in rollup.splitlines()
                  if line.startswith(("Private_Clean:", "Private_Dirty:"))) * 1024 / 1e6
    result = (f"Linux Xvfb / Mesa software, no capture, {end-start:.1f} s | "
              f"CPU (one core) {usage:.3f}% | RSS mean {sum(memory)/len(memory):.2f} MB "
              f"| RSS max {max(memory):.2f} MB "
              f"| private at end {private:.2f} MB | UI updates {frames}")
    print(result)
    if not 0 < frames <= 150:
        raise RuntimeError(f"Unexpected idle update count: {frames} in 30 seconds")
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
            print(result, file=summary)


def check_drag(process):
    """Use only the disposable Xvfb display created by this CI job."""
    def mouse(*args):
        return subprocess.check_output(["xdotool", *map(str, args)], text=True).strip()

    def fields(command, *args):
        return dict(line.split("=", 1) for line in mouse(command, "--shell", *args).splitlines())

    windows = mouse("search", "--onlyvisible", "--pid", process.pid).splitlines()
    window = max(windows, key=lambda w: int(fields("getwindowgeometry", w)["WIDTH"]))
    geometry = fields("getwindowgeometry", window)
    x = int(geometry["X"]) + int(geometry["WIDTH"]) // 2
    y = int(geometry["Y"]) + int(geometry["HEIGHT"]) - 64 - 202 + 22
    mouse("mousemove", x, y)
    time.sleep(0.3)
    print("Starting drag", geometry, fields("getmouselocation"), flush=True)
    assert fields("getmouselocation")["WINDOW"] == window
    mouse("mousedown", 1)
    try:
        time.sleep(0.25)
        for target in [y - 12, y - 45, 490, 250, 85]:
            mouse("mousemove", x, target)
            time.sleep(0.35)
    finally:
        mouse("mouseup", 1)
    time.sleep(0.4)
    mouse("mousemove", x, y)
    assert fields("getmouselocation")["WINDOW"] != window, "old position still active"
    mouse("mousemove", x, 85)
    assert fields("getmouselocation")["WINDOW"] == window, "counter did not follow drag"
    print("Drag to y=85 verified on Xvfb", fields("getwindowgeometry", window))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        log = Path(temp) / "stderr.log"
        with log.open("wb") as stream:
            app = subprocess.Popen(
                ["target/release/iwd-clicker-counter", "--no-capture",
                 "--window-backend", "x11", "--data-dir", temp],
                env=dict(os.environ, IWD_MEASURE_IDLE="1", LIBGL_ALWAYS_SOFTWARE="1"),
                stderr=stream,
            )
            try:
                measure(app, log)
                if os.getenv('IWD_XVFB_DRAG') == '1':
                    check_drag(app)
            finally:
                app.terminate()
                try:
                    app.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait()
