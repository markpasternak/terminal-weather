// Records `terminal-weather --demo` in a pseudo terminal, draws it with xterm.js
// in Chromium, and encodes the frames as a video and as an animated image.
//
// Usage: node record-demo.mjs PROGRAM VIDEO.mp4 IMAGE.webp
// Run it through record-demo.sh, which installs what it needs.

import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { once } from "node:events";
import { dirname, join } from "node:path";

const COLUMNS = 130;
const ROWS = 42;
const FONT_SIZE = 18;
const FRAMES_PER_SECOND = 12;
const FONTS = '"JetBrains Mono", "DejaVu Sans Mono", Menlo, monospace';

/** The app draws every frame between these marks. */
const FRAME_ENDS = "\u001b[?2026l";

const [program, video, image] = process.argv.slice(2);
const installed = createRequire(join(process.cwd(), "node_modules", "/"));
const { chromium } = installed("playwright");
const pty = installed("node-pty");

const packageFile = (name, file) =>
  join(dirname(installed.resolve(`${name}/package.json`)), file);

/** Everything that the app writes, with the second at which it does. */
async function record() {
  const env = {
    ...process.env,
    TERM: "xterm-256color",
    COLORTERM: "truecolor",
  };
  const app = pty.spawn(program, ["--demo"], { cols: COLUMNS, rows: ROWS, env });
  const output = [];
  const start = performance.now();
  app.onData((data) =>
    output.push({ second: (performance.now() - start) / 1000, data }),
  );
  await new Promise((resolve) => app.onExit(resolve));
  return output;
}

/** The text up to each frame of the recording, cut where a picture is complete. */
function* frames(output) {
  let pending = "";
  let next = 0;
  const last = output.at(-1).second;
  for (let second = 0; second < last; second += 1 / FRAMES_PER_SECOND) {
    for (; next < output.length && output[next].second <= second; next += 1) {
      pending += output[next].data;
    }
    const end = pending.lastIndexOf(FRAME_ENDS) + FRAME_ENDS.length;
    const isComplete = end >= FRAME_ENDS.length;
    yield isComplete ? pending.slice(0, end) : "";
    pending = isComplete ? pending.slice(end) : pending;
  }
}

async function openTerminal(browser) {
  const page = await browser.newPage({
    viewport: { width: 2400, height: 1600 },
  });
  await page.setContent(
    '<body style="margin:0;background:#000"><div id="terminal" style="display:inline-block"></div>',
  );
  await page.addStyleTag({ path: packageFile("@xterm/xterm", "css/xterm.css") });
  await page.addScriptTag({ path: packageFile("@xterm/xterm", "lib/xterm.js") });
  await page.addScriptTag({
    path: packageFile("@xterm/addon-webgl", "lib/addon-webgl.js"),
  });
  await page.evaluate(
    ([cols, rows, fontSize, fontFamily]) => {
      const { Terminal, WebglAddon } = globalThis;
      globalThis.terminal = new Terminal({
        cols,
        rows,
        fontSize,
        fontFamily,
        allowProposedApi: true,
      });
      globalThis.terminal.open(document.getElementById("terminal"));
      globalThis.terminal.loadAddon(new WebglAddon.WebglAddon(true));
    },
    [COLUMNS, ROWS, FONT_SIZE, FONTS],
  );
  return page;
}

/** Writes to the terminal and waits until that is on screen. */
const show = (page, text) =>
  page.evaluate(
    (data) =>
      new Promise((resolve) => {
        const drawn = () =>
          requestAnimationFrame(() => requestAnimationFrame(resolve));
        globalThis.terminal.write(data, drawn);
      }),
    text,
  );

function encoder() {
  const input = ["-f", "image2pipe", "-framerate", `${FRAMES_PER_SECOND}`, "-i", "-"];
  const even = "crop=trunc(iw/2)*2:trunc(ih/2)*2";
  const h264 = ["-c:v", "libx264", "-preset", "slow", "-crf", "23"];
  const forWeb = ["-pix_fmt", "yuv420p", "-movflags", "+faststart"];
  const webp = ["-c:v", "libwebp_anim", "-quality", "55", "-compression_level", "6"];
  return spawn(
    "ffmpeg",
    [
      ...["-y", "-loglevel", "error", ...input],
      ...["-vf", even, ...h264, ...forWeb, video],
      ...["-vf", "scale=960:-2:flags=lanczos", ...webp, "-loop", "0", image],
    ],
    { stdio: ["pipe", "inherit", "inherit"] },
  );
}

const output = await record();
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || undefined,
  args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await openTerminal(browser);
const screen = page.locator(".xterm-screen");
const ffmpeg = encoder();
let shown = 0;
for (const text of frames(output)) {
  // The cache of drawn symbols fills up quickly, and then symbols go wrong.
  if (shown % FRAMES_PER_SECOND === 0) {
    await page.evaluate(() => globalThis.terminal.clearTextureAtlas());
  }
  shown += 1;
  await show(page, text);
  const picture = await screen.screenshot();
  if (!ffmpeg.stdin.write(picture)) {
    await once(ffmpeg.stdin, "drain");
  }
}
ffmpeg.stdin.end();
const [status] = await once(ffmpeg, "close");
await browser.close();
process.exitCode = status;
