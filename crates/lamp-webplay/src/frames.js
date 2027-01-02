// The music video, small, for the screens lamp draws itself: the one behind the DJ and the pocket player's.
const lampFrames = (send, box) => {
  let W = 256, H = 144;
  let every = 0, last = -1, cv = null, ctx = null, blind = false, at = 0;
  setInterval(() => {
    if (!every || blind) return;
    const now = performance.now(); if (now - at < every - 4) return;
    const v = document.querySelector("#movie_player video, video");
    if (!v || v.paused || v.readyState < 2 || !v.videoWidth || v.currentTime === last) return;
    at = now; last = v.currentTime;
    try {
      if (!cv) { cv = document.createElement("canvas"); cv.width = W; cv.height = H; ctx = cv.getContext("2d", { willReadFrequently: true, alpha: false }); }
      // without its black bars, and filling the picture whatever its shape
      const b = box ? box() : [0, 0, 1, 1], w = v.videoWidth * (b[2] - b[0]), h = v.videoHeight * (b[3] - b[1]), k = Math.min(w / W, h / H);
      ctx.drawImage(v, v.videoWidth * b[0] + (w - W * k) / 2, v.videoHeight * b[1] + (h - H * k) / 2, W * k, H * k, 0, 0, W, H);
      send({ ev: "frame", j: cv.toDataURL("image/jpeg", 0.7).slice(23) });
    } catch (e) { blind = true; }
  }, 16);
  return { ask(n, sharp) { [W, H] = sharp ? [432, 243] : [256, 144]; cv = null; every = n > 0 ? 1000 / n : 0; blind = false; } };
};
