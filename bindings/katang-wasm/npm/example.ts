import { KatangTween } from "./index";

const target = document.querySelector<HTMLElement>("#box");

if (!target) {
  throw new Error("Missing #box element");
}

const tween = await KatangTween.create({
  from: 0,
  to: 240,
  durationMs: 700,
  easing: "out-back",
});

tween.play(performance.now());

function animate(nowMs: number): void {
  const value = tween.tick(nowMs);

  if (value !== null) {
    target.style.transform = `translateX(${value}px)`;
  }

  if (tween.state === "running" || tween.state === "scheduled") {
    requestAnimationFrame(animate);
  }
}

requestAnimationFrame(animate);
