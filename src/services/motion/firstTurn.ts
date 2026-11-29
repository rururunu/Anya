/** Animate the mounted controls from their previous viewport positions. */
export function animateFirstTurn(
  capsule: HTMLElement,
  composer: HTMLElement,
  portraitStart: DOMRect,
  composerStart: DOMRect,
): Animation[] {
  const portrait = capsule.querySelector<HTMLElement>(".titlebar-mascot");
  if (!portrait) return [];
  const end = portrait.getBoundingClientRect();
  if (!end.width || !end.height) return [];

  // The workbench scales its entire subtree. Translate in its local CSS pixels.
  const zoom = end.height / parseFloat(getComputedStyle(portrait).height);
  const dx = (portraitStart.left - end.left) / zoom;
  const dy = (portraitStart.top - end.top) / zoom;
  const scale = portraitStart.width / end.width;
  const composerDy = (composerStart.top - composer.getBoundingClientRect().top) / zoom;
  const easing = "cubic-bezier(0.22, 0.78, 0.22, 1)";
  return [
    portrait.animate(
      [
        { transformOrigin: "top left", transform: `translate(${dx}px, ${dy}px) scale(${scale})` },
        { transformOrigin: "top left", transform: "none" },
      ],
      { duration: 520, easing },
    ),
    composer.animate([{ translate: `0 ${composerDy}px` }, { translate: "0 0" }], {
      duration: 420,
      easing,
    }),
  ];
}
