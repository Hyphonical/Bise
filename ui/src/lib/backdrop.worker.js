// @ts-nocheck
const DITHER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map(
  (value) => (value + 0.5) / 16
);

let canvas = null;
let context = null;
let still = false;
let dim = [0, 0, 0];
let bright = [0, 0, 0];
let clock = Math.random() * 1000;
let last = performance.now();

const fract = (value) => value - Math.floor(value);
const hash = (x, y) => fract(Math.sin(x * 127.1 + y * 311.7) * 43758.5453);

function noise(x, y) {
  const xi = Math.floor(x);
  const yi = Math.floor(y);
  const xf = x - xi;
  const yf = y - yi;
  const u = xf * xf * (3 - 2 * xf);
  const v = yf * yf * (3 - 2 * yf);
  const a = hash(xi, yi);
  const b = hash(xi + 1, yi);
  const c = hash(xi, yi + 1);
  const d = hash(xi + 1, yi + 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}

function fbm(x, y) {
  let sum = 0;
  let amplitude = 0.5;
  let frequency = 1;

  for (let octave = 0; octave < 4; octave++) {
    sum += amplitude * noise(x * frequency, y * frequency);
    amplitude *= 0.5;
    frequency *= 2;
  }

  return sum / 0.9375;
}

function warp(x, y, time) {
  const gx = x * 3 * 0.0022;
  const gy = y * 3 * 0.0022;
  const s = fbm(gx, gy + time * 0.025);
  const i = fbm(gx + 5.2 - time * 0.02, gy + 1.3);
  return fbm(gx + 1.7 * s + time * 0.01, gy + 1.7 * i - time * 0.008);
}

function render(time) {
  if (!canvas || !context) {
    return;
  }

  const width = canvas.width;
  const height = canvas.height;
  const gridWidth = Math.ceil(width / 4) + 1;
  const gridHeight = Math.ceil(height / 4) + 1;
  const grid = new Float32Array(gridWidth * gridHeight);

  for (let row = 0; row < gridHeight; row++) {
    for (let col = 0; col < gridWidth; col++) {
      grid[row * gridWidth + col] = warp(col * 4, row * 4, time);
    }
  }

  const image = context.createImageData(width, height);
  const pixels = image.data;

  for (let y = 0; y < height; y++) {
    const gridY = Math.floor(y / 4);
    const fy = (y % 4) / 4;

    for (let x = 0; x < width; x++) {
      const gridX = Math.floor(x / 4);
      const fx = (x % 4) / 4;
      const top = grid[gridY * gridWidth + gridX]
        + (grid[gridY * gridWidth + gridX + 1] - grid[gridY * gridWidth + gridX]) * fx;
      const bottom = grid[(gridY + 1) * gridWidth + gridX]
        + (grid[(gridY + 1) * gridWidth + gridX + 1] - grid[(gridY + 1) * gridWidth + gridX]) * fx;
      const value = top + (bottom - top) * fy;
      const dither = DITHER[(y % 4) * 4 + (x % 4)];
      const highlight = Math.min(
        Math.max(Math.max(1 - Math.abs(value - 0.47) * 22, 1 - Math.abs(value - 0.66) * 30), 0),
        1
      ) * 0.42;
      const shadowT = Math.min(Math.max((value - 0.52) / 0.26, 0), 1);
      const shadow = shadowT * shadowT * (3 - 2 * shadowT) * 0.17;
      const color = highlight > dither ? bright : shadow > dither ? dim : null;

      if (color) {
        const offset = (y * width + x) * 4;
        pixels[offset] = color[0];
        pixels[offset + 1] = color[1];
        pixels[offset + 2] = color[2];
        pixels[offset + 3] = 255;
      }
    }
  }

  context.putImageData(image, 0, 0);
}

function tick() {
  const now = performance.now();
  clock += Math.min(now - last, 200) / 1000;
  last = now;
  render(clock);

  if (!still) {
    setTimeout(tick, 1000 / 15);
  }
}

onmessage = (event) => {
  const data = event.data;

  if (data.canvas) {
    canvas = data.canvas;
    context = canvas.getContext('2d');
    still = data.still;
    clock = Math.random() * 1000;
    last = performance.now();
  }

  if (data.width && canvas) {
    canvas.width = data.width;
    canvas.height = data.height;
  }

  if (data.fg) {
    const mix = (from, to, amount) =>
      from.map((value, index) => Math.round(value + (to[index] - value) * amount));

    dim = mix(data.bg, data.fg, 0.22);
    bright = mix(data.bg, data.fg, 0.45);
  }

  if (data.canvas) {
    tick();
  } else if (canvas) {
    render(clock);
  }
};
