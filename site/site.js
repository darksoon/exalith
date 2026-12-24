const buttons = document.querySelectorAll(".loot button");
const answers = document.querySelectorAll(".answer");
for (const b of buttons) {
  b.addEventListener("click", () => {
    for (const x of buttons) x.setAttribute("aria-pressed", String(x === b));
    for (const a of answers) a.hidden = a.dataset.i !== b.dataset.i;
  });
}

// Funken über der Schmiede. Nur solange das Titelbild zu sehen ist und Bewegung erwünscht ist.
const canvas = document.getElementById("sparks");
if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
  const ctx = canvas.getContext("2d");
  let width, height, frame, last;
  const birth = (anywhere) => ({
    x: width * (0.45 + Math.random() * 0.55), y: anywhere ? Math.random() * height : height * 0.9,
    up: 18 + Math.random() * 46, sway: Math.random() * 6.3, size: 0.6 + Math.random() * 1.6,
  });
  let sparks = [];
  const fit = () => {
    const scale = Math.min(devicePixelRatio, 2);
    ({ width, height } = canvas.getBoundingClientRect());
    canvas.width = width * scale;
    canvas.height = height * scale;
    ctx.scale(scale, scale);
    sparks = Array.from({ length: Math.min(60, width / 22) }, () => birth(true));
  };
  const draw = (now) => {
    const step = Math.min(0.05, (now - (last ?? now)) / 1000);
    last = now;
    ctx.clearRect(0, 0, width, height);
    sparks.forEach((s, i) => {
      s.y -= s.up * step;
      s.sway += step;
      if (s.y < 0) sparks[i] = birth(false);
      ctx.globalAlpha = Math.max(0, Math.min(1, s.y / (height * 0.6))) * 0.85;
      ctx.fillStyle = s.size > 1.4 ? "#ffc27a" : "#ff7d2e";
      ctx.beginPath();
      ctx.arc(s.x + Math.sin(s.sway) * 9, s.y, s.size, 0, 7);
      ctx.fill();
    });
    frame = requestAnimationFrame(draw);
  };
  fit();
  addEventListener("resize", fit);
  new IntersectionObserver(([e]) => {
    cancelAnimationFrame(frame);
    last = undefined;
    if (e.isIntersecting) frame = requestAnimationFrame(draw);
  }).observe(canvas);
}
