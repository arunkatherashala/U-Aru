import { sample, setKey, removeKey } from "./timeline.js";

/** Manual posing: pick a part, move it, store keyframes. */
export function createEditor({ parts, read, write, getTracks, pause, play }) {
  const $ = (id) => document.getElementById(id);
  const names = ["Move X", "Move Y", "Move Z"];
  let frame = 0;

  const fillParts = () =>
    $("part").replaceChildren(...Object.keys(parts).map((n) => new Option(n, n)));
  fillParts();
  const inputs = names.map((name, i) => {
    const label = document.createElement("label");
    const input = document.createElement("input");
    Object.assign(input, { type: "range", min: -5, max: 5, step: 0.05 });
    input.oninput = () => {
      pause();
      parts[$("part").value].position.setComponent(i, Number(input.value));
    };
    label.append(name, input);
    $("sliders").append(label);
    return input;
  });

  const refresh = () => inputs.forEach((s, i) => (s.value = read(parts[$("part").value])[i]));
  const show = (f) => {
    frame = Math.round(f);
    $("frame").value = frame;
    $("num").textContent = frame;
  };

  $("part").onchange = refresh;
  $("frame").oninput = () => {
    pause();
    show(Number($("frame").value));
    for (const [name, track] of Object.entries(getTracks()))
      if (track.length) write(parts[name], sample(track, frame));
    refresh();
  };
  $("key").onclick = () => {
    const name = $("part").value;
    getTracks()[name] = setKey(getTracks()[name], frame, read(parts[name]));
    $("note").textContent = `Keyframe set: ${name}, frame ${frame}`;
  };
  $("unkey").onclick = () => {
    const name = $("part").value;
    getTracks()[name] = removeKey(getTracks()[name], frame);
    $("note").textContent = `Keyframe removed: ${name}, frame ${frame}`;
  };
  $("play").onclick = () => {
    play(frame);
    refresh();
  };
  refresh();
  // After a character switch the parts change: rebuild the part menu.
  const refreshParts = () => {
    fillParts();
    refresh();
  };
  return { show, refreshParts };
}
