// Runs in the browser: paints the cells of an xterm.js terminal on a canvas.
// The graphics renderer of xterm.js keeps every symbol in every pair of colours
// and loses some of them in a long recording. This one keeps nothing.

/** The parts of a cell that a quadrant symbol fills: [left, top] in halves. */
const UPPER_LEFT = [0, 0];
const UPPER_RIGHT = [1, 0];
const LOWER_LEFT = [0, 1];
const LOWER_RIGHT = [1, 1];
const QUADRANTS = new Map([
  ["▖", [LOWER_LEFT]],
  ["▗", [LOWER_RIGHT]],
  ["▘", [UPPER_LEFT]],
  ["▙", [UPPER_LEFT, LOWER_LEFT, LOWER_RIGHT]],
  ["▚", [UPPER_LEFT, LOWER_RIGHT]],
  ["▛", [UPPER_LEFT, UPPER_RIGHT, LOWER_LEFT]],
  ["▜", [UPPER_LEFT, UPPER_RIGHT, LOWER_RIGHT]],
  ["▝", [UPPER_RIGHT]],
  ["▞", [UPPER_RIGHT, LOWER_LEFT]],
  ["▟", [UPPER_RIGHT, LOWER_LEFT, LOWER_RIGHT]],
]);
const FROM_BELOW = "▁▂▃▄▅▆▇█";
const FROM_LEFT = "▏▎▍▌▋▊▉█";

/** The rectangles of a block symbol as [x, y, width, height] in parts of a cell. */
function blocks(symbol) {
  const below = (FROM_BELOW.indexOf(symbol) + 1) / 8;
  if (below > 0) {
    return [[0, 1 - below, 1, below]];
  }
  const left = (FROM_LEFT.indexOf(symbol) + 1) / 8;
  if (left > 0) {
    return [[0, 0, left, 1]];
  }
  if (symbol === "▀") {
    return [[0, 0, 1, 0.5]];
  }
  if (symbol === "▐") {
    return [[0.5, 0, 0.5, 1]];
  }
  const quadrants = QUADRANTS.get(symbol);
  return quadrants?.map(([x, y]) => [x / 2, y / 2, 0.5, 0.5]);
}

const css = (color) => `#${color.toString(16).padStart(6, "0")}`;

/** The colours of a cell. The app names all of them, so there is no palette. */
function colors(cell) {
  const text = cell.isFgRGB() ? css(cell.getFgColor()) : "#d0d0d0";
  const ground = cell.isBgRGB() ? css(cell.getBgColor()) : "#000000";
  return cell.isInverse() ? [ground, text] : [text, ground];
}

class Painter {
  constructor(terminal, { width, height, fontSize, fontFamily }) {
    this.terminal = terminal;
    this.width = width;
    this.height = height;
    this.fontSize = fontSize;
    this.fontFamily = fontFamily;
    this.canvas = document.createElement("canvas");
    this.canvas.width = terminal.cols * width;
    this.canvas.height = terminal.rows * height;
    this.context = this.canvas.getContext("2d", { alpha: false });
    this.context.textBaseline = "middle";
  }

  paint() {
    const screen = this.terminal.buffer.active;
    for (let row = 0; row < this.terminal.rows; row += 1) {
      const line = screen.getLine(screen.viewportY + row);
      // From the right, because some emoji are wider than their cell.
      for (let column = this.terminal.cols - 1; column >= 0; column -= 1) {
        this.paintCell(line.getCell(column), column, row);
      }
    }
  }

  paintCell(cell, column, row) {
    const columns = cell.getWidth();
    if (columns === 0) {
      return; // the second half of a wide symbol
    }
    const { context, width, height } = this;
    const [x, y] = [column * width, row * height];
    const [text, ground] = colors(cell);
    context.fillStyle = ground;
    context.fillRect(x, y, columns * width, height);
    const symbol = cell.getChars();
    if (symbol.trim() === "") {
      return;
    }
    context.fillStyle = text;
    const filled = blocks(symbol);
    if (filled) {
      for (const [left, top, wide, high] of filled) {
        this.fill(x + left * width, y + top * height, wide * width, high * height);
      }
    } else {
      const weight = cell.isBold() ? "bold " : "";
      context.font = `${weight}${this.fontSize}px ${this.fontFamily}`;
      context.fillText(symbol, x, y + height / 2);
    }
  }

  /** Fills whole pixels only, so that neighbours meet without a seam. */
  fill(x, y, width, height) {
    const [left, top] = [Math.round(x), Math.round(y)];
    const [right, bottom] = [Math.round(x + width), Math.round(y + height)];
    this.context.fillRect(left, top, right - left, bottom - top);
  }
}

/** Writes to the terminal and returns the picture that follows, as a PNG. */
globalThis.show = (text) =>
  new Promise((resolve) => {
    globalThis.painter.terminal.write(text, () => {
      globalThis.painter.paint();
      resolve(globalThis.painter.canvas.toDataURL("image/png").split(",")[1]);
    });
  });

globalThis.openTerminal = async ({ cols, rows, ...look }) => {
  const terminal = new globalThis.Terminal({ cols, rows, allowProposedApi: true });
  await document.fonts.ready;
  globalThis.painter = new Painter(terminal, look);
};
