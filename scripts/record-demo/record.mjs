// Records `terminal-weather --demo` in a pseudo terminal, paints it in Chromium,
// and encodes the frames as a video and as an animated image.
//
// Usage: node record.mjs PROGRAM VIDEO.mp4 IMAGE.webp
// Run it through ../record-demo.sh, which installs what it needs.

import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { once } from "node:events";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const COLUMNS = 130;
const ROWS = 42;
const FRAMES_PER_SECOND = 12;
/** The cells are twice as high as wide, so that the pixels in them are square. */
const LOOK = {
  width: 11,
  height: 22,
  fontSize: 18,
  fontFamily: '"JetBrains Mono", "DejaVu Sans Mono", Menlo, monospace',
};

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
  const waiting = [...output];
  let pending = "";
  const last = output.at(-1).second;
  for (let second = 0; second < last; second += 1 / FRAMES_PER_SECOND) {
    while (waiting.length > 0 && waiting.at(0).second <= second) {
      pending += waiting.shift().data;
    }
    const end = pending.lastIndexOf(FRAME_ENDS) + FRAME_ENDS.length;
    const isComplete = end >= FRAME_ENDS.length;
    yield isComplete ? pending.slice(0, end) : "";
    pending = isComplete ? pending.slice(end) : pending;
  }
}

async function openTerminal(browser) {
  const page = await browser.newPage();
  await page.addScriptTag({ path: packageFile("@xterm/xterm", "lib/xterm.js") });
  const painter = fileURLToPath(new URL("painter.js", import.meta.url));
  await page.addScriptTag({ path: painter });
  const terminal = { cols: COLUMNS, rows: ROWS, ...LOOK };
  await page.evaluate((options) => globalThis.openTerminal(options), terminal);
  return page;
}

function encoder() {
  const input = ["-f", "image2pipe", "-framerate", `${FRAMES_PER_SECOND}`, "-i", "-"];
  const h264 = ["-c:v", "libx264", "-preset", "slow", "-crf", "28"];
  const forWeb = ["-pix_fmt", "yuv420p", "-movflags", "+faststart"];
  const webp = ["-c:v", "libwebp_anim", "-quality", "35", "-compression_level", "6"];
  return spawn(
    "ffmpeg",
    [
      ...["-y", "-loglevel", "error", ...input],
      ...[...h264, ...forWeb, video],
      ...["-vf", "fps=10,scale=880:-2:flags=lanczos", ...webp, "-loop", "0", image],
    ],
    { stdio: ["pipe", "inherit", "inherit"] },
  );
}

const output = await record();
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || undefined,
});
const page = await openTerminal(browser);
const ffmpeg = encoder();
for (const text of frames(output)) {
  const picture = await page.evaluate((data) => globalThis.show(data), text);
  if (!ffmpeg.stdin.write(Buffer.from(picture, "base64"))) {
    await once(ffmpeg.stdin, "drain");
  }
}
ffmpeg.stdin.end();
const [status] = await once(ffmpeg, "close");
await browser.close();
process.exitCode = status;
