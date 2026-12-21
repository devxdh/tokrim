#!/usr/bin/env python3
"""Render an authentic, lightweight Ghostty (Vesper Obsidian) terminal-session demo for tokrim (tkr).

Structure (inspired by rtk's compact terminal demo, customized for tkr 1.9.0):
  1. `tkr init --hook`   — one-command setup across agents + PreToolUse hooks
  2. `claude -p "..."`   — automatic interception of cargo test, git log, gh api
  3. `tkr stats`         — real savings summary card UI with horizontal bars

Produces:
  - assets/demo/tkr-demo.gif         (960x620, variable-delay frames, tiny README size)
  - assets/demo/tkr-demo.mp4         (960x620, H.264 yuv420p, +faststart)
  - assets/demo/tkr-demo-poster.png  (960x620 still frame)
"""

from __future__ import annotations

import subprocess
from pathlib import Path
from typing import Iterable

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = ROOT / "assets" / "demo"

FONT_DIR = Path("/home/dev/.local/share/fonts/jetbrains-mono")
FONT_REG = FONT_DIR / "JetBrainsMono-Regular.ttf"
FONT_MED = FONT_DIR / "JetBrainsMono-Medium.ttf"
FONT_BOLD = FONT_DIR / "JetBrainsMono-Bold.ttf"

# Exact Ghostty Vesper Obsidian palette (~/.config/ghostty/config)
BG = (12, 12, 14)            # #0c0c0e
BG_BAR = (19, 19, 24)        # #131318
BORDER = (46, 44, 56)        # subtle window border
BORDER_SOFT = (34, 34, 42)
FG = (230, 230, 235)         # #e6e6eb
WHITE = (255, 255, 255)      # #ffffff
DIM = (118, 118, 134)
MUTED = (82, 82, 94)         # #52525e (palette 8)
RED = (255, 107, 139)        # #ff6b8b (palette 1)
GREEN = (166, 226, 46)       # #a6e22e (palette 2)
GREEN_B = (184, 242, 77)     # #b8f24d (palette 10)
AMBER = (255, 203, 107)      # #ffcb6b (palette 3)
PEACH = (255, 199, 153)      # #ffc799 (palette 11)
BLUE = (112, 176, 255)       # #70b0ff (palette 4)
BLUE_B = (140, 194, 255)     # #8cc2ff (palette 12)
PERI = (184, 181, 255)       # #b8b5ff (palette 13)
CYAN = (86, 226, 198)        # #56e2c6 (palette 6)
CYAN_B = (100, 216, 203)     # #64d8cb (palette 14)

W, H = 960, 648
BAR_H = 40
PAD_X = 24
PAD_TOP = 16
FONT_SIZE = 15
LINE_H = 24

F_REG = ImageFont.truetype(str(FONT_REG), FONT_SIZE)
F_MED = ImageFont.truetype(str(FONT_MED), FONT_SIZE)
F_BOLD = ImageFont.truetype(str(FONT_BOLD), FONT_SIZE)
F_TITLE = ImageFont.truetype(str(FONT_MED), 13)

# A styled terminal line is a list of (text, color, weight) spans.
Span = tuple[str, tuple[int, int, int], str]
Line = list[Span]


def font_for(weight: str) -> ImageFont.FreeTypeFont:
    if weight == "bold":
        return F_BOLD
    if weight == "med":
        return F_MED
    return F_REG


def build_base() -> Image.Image:
    img = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(img)
    # Minimal Ghostty top bar + subtle 1px border
    d.rectangle((0, 0, W, BAR_H), fill=BG_BAR)
    d.line((0, BAR_H, W, BAR_H), fill=BORDER_SOFT, width=1)
    d.rectangle((0, 0, W - 1, H - 1), outline=BORDER, width=1)

    cy = BAR_H // 2
    for i, col in enumerate((RED, AMBER, GREEN)):
        cx = 20 + i * 18
        d.ellipse((cx - 5, cy - 5, cx + 5, cy + 5), fill=col)

    title = "ghostty · tokrim v1.9.0"
    tw = d.textlength(title, font=F_TITLE)
    d.text(((W - tw) / 2, cy - F_TITLE.size * 0.56), title, font=F_TITLE, fill=DIM)

    right = "~/projects/tokrim"
    rw = d.textlength(right, font=F_TITLE)
    d.text((W - 20 - rw, cy - F_TITLE.size * 0.56), right, font=F_TITLE, fill=MUTED)
    return img


BASE_IMG = build_base()
MAX_ROWS = (H - BAR_H - PAD_TOP - 16) // LINE_H


def render_lines(lines: list[Line], cursor: tuple[int, float] | None = None) -> Image.Image:
    img = BASE_IMG.copy()
    d = ImageDraw.Draw(img)
    visible = lines[-MAX_ROWS:]
    y = BAR_H + PAD_TOP
    for r_idx, spans in enumerate(visible):
        x = PAD_X
        for text, col, weight in spans:
            f = font_for(weight)
            d.text((x, y), text, font=f, fill=col)
            x += d.textlength(text, font=f)
        if cursor is not None and r_idx == cursor[0]:
            cx = cursor[1]
            d.rectangle((cx + 2, y + 2, cx + 11, y + FONT_SIZE + 3), fill=WHITE)
        y += LINE_H
    return img


def measure_line(spans: Line) -> float:
    tmp = ImageDraw.Draw(BASE_IMG)
    return sum(tmp.textlength(t, font=font_for(w)) for t, _, w in spans)


def bar_spans(pct: int, width: int = 10) -> list[Span]:
    filled = round(pct * width / 100)
    col = GREEN_B if pct >= 80 else (CYAN if pct >= 60 else PEACH)
    return [("█" * filled, col, "reg"), ("░" * (width - filled), MUTED, "reg")]


class Timeline:
    """Collects crisp, variable-duration frames (keeps GIF tiny & razor-sharp)."""

    def __init__(self) -> None:
        self.frames: list[tuple[Image.Image, int]] = []  # (image, duration_ms)
        self.lines: list[Line] = []

    def push(self, img: Image.Image, duration_ms: int) -> None:
        self.frames.append((img, duration_ms))

    def type_cmd(self, prompt_prefix: str, cmd: str, char_ms: int = 38, hold_ms: int = 320) -> None:
        prefix: Line = [(prompt_prefix, GREEN, "bold")]
        for i in range(1, len(cmd) + 1):
            cur_line: Line = prefix + [(cmd[:i], WHITE, "med")]
            full = self.lines + [cur_line]
            row_idx = min(len(full), MAX_ROWS) - 1
            cx = PAD_X + measure_line(cur_line)
            self.push(render_lines(full, cursor=(row_idx, cx)), char_ms)
        # Finalize line without cursor flash
        self.lines.append(prefix + [(cmd, WHITE, "med")])
        self.push(render_lines(self.lines), hold_ms)

    def print_lines(self, new_lines: Iterable[Line], step_ms: int = 95, pause_ms: int = 0) -> None:
        for line in new_lines:
            self.lines.append(line)
            self.push(render_lines(self.lines), step_ms)
        if pause_ms:
            self.push(render_lines(self.lines), pause_ms)

    def blank(self, ms: int = 0) -> None:
        self.lines.append([])
        if ms:
            self.push(render_lines(self.lines), ms)

    def blink_idle(self, prompt_prefix: str, blinks: int = 2) -> None:
        cur_line: Line = [(prompt_prefix, GREEN, "bold")]
        full = self.lines + [cur_line]
        row_idx = min(len(full), MAX_ROWS) - 1
        cx = PAD_X + measure_line(cur_line)
        for _ in range(blinks):
            self.push(render_lines(full, cursor=(row_idx, cx)), 380)
            self.push(render_lines(full, cursor=None), 320)

    def clear(self) -> None:
        self.lines = []
        self.push(render_lines([]), 160)


def build_timeline() -> tuple[Timeline, Image.Image]:
    tl = Timeline()
    P = "$ "

    # Initial prompt blink
    tl.blink_idle(P, blinks=1)

    # ── Act 1: tkr init --hook ───────────────────────────────────────────────
    tl.type_cmd(P, "tkr init --hook", char_ms=42, hold_ms=280)
    init_lines: list[Line] = [
        [("[created] ", GREEN_B, "bold"), ("antigravity ", FG, "med"), (" ~/.gemini/config/plugins/tokrim/rules/AGENTS.md", DIM, "reg")],
        [("[updated] ", CYAN, "bold"), ("claude-code ", FG, "med"), (" ~/.claude/CLAUDE.md", DIM, "reg")],
        [("[updated] ", CYAN, "bold"), ("codex       ", FG, "med"), (" ~/.codex/AGENTS.md", DIM, "reg")],
        [("[updated] ", CYAN, "bold"), ("opencode    ", FG, "med"), (" ~/.config/opencode/AGENTS.md", DIM, "reg")],
        [("[updated] ", CYAN, "bold"), ("cursor      ", FG, "med"), (" ~/.cursor/rules/tokrim.mdc", DIM, "reg")],
        [("[updated] ", CYAN, "bold"), ("windsurf    ", FG, "med"), (" ~/.codeium/windsurf/memories/global_rules.md", DIM, "reg")],
        [("[hook]    ", PEACH, "bold"), ("antigravity ", FG, "med"), (" ~/.gemini/config/plugins/tokrim/hooks.json", DIM, "reg")],
        [("[hook]    ", PEACH, "bold"), ("claude-code ", FG, "med"), (" ~/.claude/settings.json", DIM, "reg")],
        [],
        [("✓ Ready — PreToolUse hooks active · 100% local · no proxy", GREEN_B, "bold")],
    ]
    tl.print_lines(init_lines, step_ms=110, pause_ms=1150)

    # ── Act 2: Real Claude Code prompt using tkr automatically ───────────────
    tl.blank()
    tl.type_cmd(P, 'claude -p "Run cargo test, check git log, and summarize PR #82"', char_ms=30, hold_ms=380)

    agent_lines: list[Line] = [
        [],
        [("  ▸ ", BLUE_B, "bold"), ("Bash(cargo test --locked)        ", DIM, "reg"), ("→ tkr ", CYAN, "bold"), (" 8.5 KB → 227 B   ", FG, "reg"), ("-97%", GREEN_B, "bold")],
        [("  ▸ ", BLUE_B, "bold"), ("Bash(git log -n 15)              ", DIM, "reg"), ("→ tkr ", CYAN, "bold"), (" 3.9 KB → 1.5 KB  ", FG, "reg"), ("-62%", GREEN_B, "bold")],
        [("  ▸ ", BLUE_B, "bold"), ("Bash(gh api repos/.../pulls/82)  ", DIM, "reg"), ("→ tkr ", CYAN, "bold"), ("14.6 KB → 3.3 KB  ", FG, "reg"), ("-77%", GREEN_B, "bold")],
        [("    raw saved locally · valid JSON preserved on stdout", MUTED, "reg")],
        [],
        [("• ", CYAN, "bold"), ("Tests: ", WHITE, "bold"), ("104 passed, 6 ignored (0 failed).", FG, "reg")],
        [("• ", CYAN, "bold"), ("Commits: ", WHITE, "bold"), ("#84 CI fix · v1.9.0 release · #82 Android/Termux.", FG, "reg")],
        [("• ", CYAN, "bold"), ("PR #82: ", WHITE, "bold"), ("MERGED — adds aarch64-linux-android release build", FG, "reg")],
        [("  and Termux detection in install.sh (+75 / -4).", FG, "reg")],
    ]
    tl.print_lines(agent_lines, step_ms=170, pause_ms=2200)

    # ── Act 3: Real tkr stats card UI ────────────────────────────────────────
    tl.clear()
    tl.type_cmd(P, "tkr stats", char_ms=48, hold_ms=260)

    rule = "─" * 66
    stats_lines: list[Line] = [
        [("tokrim v1.9.0", CYAN_B, "bold"), (" · savings summary", DIM, "reg")],
        [(rule, MUTED, "reg")],
        [("  Runs      ", DIM, "reg"), ("    1,995", WHITE, "bold"), ("      Raw      ", DIM, "reg"), ("  85.7 MB", FG, "med")],
        [("  Spills    ", DIM, "reg"), ("       38", WHITE, "bold"), ("      Out      ", DIM, "reg"), ("   7.7 MB", FG, "med")],
        [("  Tokens    ", DIM, "reg"), ("   ~20.4M", CYAN_B, "bold"), ("      Saved    ", DIM, "reg"), ("  78.0 MB", GREEN_B, "bold")],
        [("  Est. $    ", DIM, "reg"), ("   $20.45", PEACH, "bold"), ("      Cut    ", DIM, "reg"), *bar_spans(91), ("  91%", GREEN_B, "bold")],
        [(rule, MUTED, "reg")],
        [("  Tool          Runs  Spill      Raw      Out    Saved  Cut", DIM, "bold")],
        [("  pipe            38     12  937.1 K  232.9 K  704.3 K  ", FG, "reg"), *bar_spans(75), ("  75%", CYAN, "med")],
        [("  kubectl         13      0  222.3 K   60.6 K  161.7 K  ", FG, "reg"), *bar_spans(72), ("  72%", CYAN, "med")],
        [("  git             20      5  217.9 K   59.3 K  158.6 K  ", FG, "reg"), *bar_spans(72), ("  72%", CYAN, "med")],
        [("  cargo           18      6  137.8 K    8.6 K  129.2 K  ", FG, "reg"), *bar_spans(93), ("  93%", GREEN_B, "bold")],
        [("  curl             5      4   93.8 K   33.3 K   60.5 K  ", FG, "reg"), *bar_spans(64), ("  64%", CYAN, "med")],
        [("  pytest           8      2   41.8 K    2.8 K   38.9 K  ", FG, "reg"), *bar_spans(93), ("  93%", GREEN_B, "bold")],
        [("  gh              27      5   80.5 K   44.3 K   36.3 K  ", FG, "reg"), *bar_spans(45), ("  45%", PEACH, "med")],
        [("  docker           9      2   25.8 K   10.0 K   15.8 K  ", FG, "reg"), *bar_spans(61), ("  61%", CYAN, "med")],
        [("  ruff             8      0    8.5 K    1.1 K    7.5 K  ", FG, "reg"), *bar_spans(87), ("  87%", GREEN_B, "bold")],
        [("  go              20      0    8.5 K    1.6 K    6.9 K  ", FG, "reg"), *bar_spans(80), ("  80%", GREEN_B, "bold")],
        [(rule, MUTED, "reg")],
        [("Est. tokens = saved bytes / 4 · Est. $ = @$1/1M input tokens", MUTED, "reg")],
    ]
    tl.print_lines(stats_lines, step_ms=65, pause_ms=3400)
    poster = render_lines(tl.lines)
    return tl, poster


def save_gif(tl: Timeline, out_path: Path) -> None:
    # Build a single global 64-color adaptive palette for super sharp text & tiny file size
    sample_sheet = Image.new("RGB", (W, H * 2), BG)
    sample_sheet.paste(tl.frames[len(tl.frames) // 2][0], (0, 0))
    sample_sheet.paste(tl.frames[-1][0], (0, H))
    pal = sample_sheet.quantize(colors=64, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)

    quant_frames = [
        img.quantize(palette=pal, dither=Image.Dither.NONE) for img, _ in tl.frames
    ]
    durations = [ms for _, ms in tl.frames]
    quant_frames[0].save(
        out_path,
        save_all=True,
        append_images=quant_frames[1:],
        duration=durations,
        loop=0,
        optimize=True,
        disposal=1,
    )
    total_s = sum(durations) / 1000.0
    print(f"wrote {out_path} ({out_path.stat().st_size / 1024:.0f} KB, {len(quant_frames)} frames, {total_s:.1f}s)")


def save_mp4(tl: Timeline, out_path: Path, fps: int = 30) -> None:
    cmd = [
        "ffmpeg",
        "-y",
        "-f", "rawvideo",
        "-vcodec", "rawvideo",
        "-s", f"{W}x{H}",
        "-pix_fmt", "rgb24",
        "-r", str(fps),
        "-i", "-",
        "-an",
        "-c:v", "libx264",
        "-preset", "medium",
        "-crf", "18",
        "-pix_fmt", "yuv420p",
        "-movflags", "+faststart",
        str(out_path),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
    assert proc.stdin is not None
    acc_ms = 0.0
    frame_step_ms = 1000.0 / fps
    for img, dur_ms in tl.frames:
        raw = img.tobytes()
        acc_ms += dur_ms
        while acc_ms >= frame_step_ms:
            proc.stdin.write(raw)
            acc_ms -= frame_step_ms
    proc.stdin.close()
    err = proc.stderr.read().decode("utf-8", errors="replace") if proc.stderr else ""
    rc = proc.wait()
    if rc != 0:
        raise RuntimeError(f"ffmpeg failed ({rc}):\n{err}")
    print(f"wrote {out_path} ({out_path.stat().st_size / 1024:.0f} KB)")


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    tl, poster = build_timeline()

    gif_path = OUT_DIR / "tkr-demo.gif"
    mp4_path = OUT_DIR / "tkr-demo.mp4"
    poster_path = OUT_DIR / "tkr-demo-poster.png"

    save_gif(tl, gif_path)
    save_mp4(tl, mp4_path)
    poster.save(poster_path, optimize=True)
    print(f"wrote {poster_path} ({poster_path.stat().st_size / 1024:.0f} KB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
