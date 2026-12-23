/** One day at the lake: the weather of every picture in media/sky. */
const DAY = [
  "Clear night",
  "Clear night",
  "Mainly clear",
  "Mainly clear",
  "Partly cloudy",
  "Partly cloudy",
  "First light",
  "Sunrise",
  "Clear sky",
  "Mainly clear",
  "Mainly clear",
  "Partly cloudy",
  "Partly cloudy",
  "Overcast",
  "Slight rain",
  "Moderate rain",
  "Thunderstorm",
  "Last light",
  "Mainly clear",
  "Clear night",
  "Clear night",
  "Overcast",
  "Slight snowfall",
  "Moderate snowfall",
];

const STEPS = new Map([
  ["ArrowLeft", -1],
  ["ArrowRight", 1],
]);

/** The light of an hour gives the page its colours. */
function light(hour) {
  if (hour >= 13 && hour <= 16) {
    return "gray";
  }
  if (hour >= 8 && hour <= 12) {
    return "day";
  }
  return [6, 7, 17].includes(hour) ? "twilight" : "night";
}

function setUpSky(sky) {
  const line = sky.querySelector("input");
  const label = sky.querySelector("output");
  const play = sky.querySelector("button[data-play]");
  const picture = (hour) =>
    `${sky.dataset.pictures}/${String(hour).padStart(2, "0")}.webp`;
  let playing;

  const show = async (hour) => {
    line.value = hour;
    const text = `${String(hour).padStart(2, "0")}:00  ${DAY.at(hour)}`;
    label.textContent = text;
    line.setAttribute("aria-valuetext", text);
    document.documentElement.dataset.light = light(hour);
    const next = new Image();
    next.alt = "";
    next.src = picture(hour);
    try {
      await next.decode();
    } catch {
      return; // the picture before stays
    }
    if (Number(line.value) !== hour) {
      return; // another hour was picked meanwhile
    }
    for (const old of sky.querySelectorAll("img")) {
      old.classList.add("leaving");
      setTimeout(() => old.remove(), 600);
    }
    sky.prepend(next);
  };
  const stop = () => {
    clearInterval(playing);
    playing = undefined;
    play.textContent = "Play";
  };
  const go = (step) => show((Number(line.value) + step + DAY.length) % DAY.length);

  line.addEventListener("input", () => {
    stop();
    show(Number(line.value));
  });
  play.addEventListener("click", () => {
    if (playing) {
      stop();
      return;
    }
    go(1);
    playing = setInterval(() => go(1), 1100);
    play.textContent = "Stop";
  });
  document.addEventListener("keydown", (event) => {
    const step = STEPS.get(event.key);
    const isElsewhere = event.target.closest("input, video, pre, code");
    const isOnScreen = sky.getBoundingClientRect().bottom > 0;
    const isPlain = !(event.altKey || event.ctrlKey || event.metaKey || event.shiftKey);
    if (step && isPlain && isOnScreen && !isElsewhere) {
      stop();
      go(step);
    }
  });
  show(new Date().getHours());
}

function setUpCopying(button) {
  button.addEventListener("click", async () => {
    const text = button.parentElement.querySelector("code").textContent;
    try {
      await navigator.clipboard.writeText(text.trim());
      button.textContent = "Copied";
    } catch {
      button.textContent = "Select it";
    }
    setTimeout(() => {
      button.textContent = "Copy";
    }, 2000);
  });
}

function setUpSounds(buttons) {
  const player = new Audio();
  player.loop = true;
  const silence = () => {
    player.pause();
    for (const button of buttons) {
      button.setAttribute("aria-pressed", "false");
    }
  };
  for (const button of buttons) {
    button.addEventListener("click", () => {
      const wasPlaying = button.getAttribute("aria-pressed") === "true";
      silence();
      if (!wasPlaying) {
        player.src = button.dataset.sound;
        player.play().catch(silence);
        button.setAttribute("aria-pressed", "true");
      }
    });
  }
}

/**
 * The guide is Markdown, so its blocks of code get their buttons here. Lists of
 * commands get none, because all of them would run when pasted.
 */
function addCopying(block) {
  const isList = block.querySelector("code").textContent.trim().includes("\n");
  if (isList && !block.matches(".language-text")) {
    return;
  }
  const button = document.createElement("button");
  button.type = "button";
  button.dataset.copy = "";
  button.textContent = "Copy";
  block.append(button);
}

function setUpContents(list) {
  for (const heading of document.querySelectorAll("main h2[id]")) {
    const link = document.createElement("a");
    link.href = `#${heading.id}`;
    link.textContent = heading.textContent;
    const item = document.createElement("li");
    item.append(link);
    list.append(item);
  }
}

document.querySelectorAll("[data-pictures]").forEach(setUpSky);
document.querySelectorAll(".text div.highlighter-rouge").forEach(addCopying);
document.querySelectorAll("button[data-copy]").forEach(setUpCopying);
setUpSounds(document.querySelectorAll("button[data-sound]"));
document.querySelectorAll("#contents").forEach(setUpContents);
