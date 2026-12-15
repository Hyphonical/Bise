struct Uniforms {
    background: vec4f,
    foreground: vec4f,
}

fn hash(point: vec2f) -> f32 {
    return fract(sin(dot(point, vec2f(127.1, 311.7))) * 43758.5453);
}

fn noise(point: vec2f) -> f32 {
    let cell = floor(point);
    let fraction = fract(point);
    let blend = fraction * fraction * (3.0 - 2.0 * fraction);
    let a = hash(cell);
    let b = hash(cell + vec2f(1.0, 0.0));
    let c = hash(cell + vec2f(0.0, 1.0));
    let d = hash(cell + vec2f(1.0, 1.0));
    return a + (b - a) * blend.x + (c - a) * blend.y
        + (a - b - c + d) * blend.x * blend.y;
}

fn fbm(point: vec2f) -> f32 {
    var sum = 0.0;
    var amplitude = 0.5;
    var frequency = 1.0;
    for (var octave = 0; octave < 4; octave += 1) {
        sum += amplitude * noise(point * frequency);
        amplitude *= 0.5;
        frequency *= 2.0;
    }
    return sum / 0.9375;
}

fn warp(point: vec2f, time: f32) -> f32 {
    let grid = point * 3.0 * 0.0022;
    let s = fbm(grid + vec2f(0.0, time * 0.025));
    let i = fbm(grid + vec2f(5.2 - time * 0.02, 1.3));
    return fbm(grid + vec2f(1.7 * s + time * 0.01, 1.7 * i - time * 0.008));
}

fn shade(uv: vec2f) -> vec4f {
    let pixel = floor(uv * nsh.size / 4.0);
    let cell = floor(pixel / 4.0);
    let blend = fract(pixel / 4.0);
    let time = nsh.time;
    let top = mix(warp(cell * 4.0, time), warp((cell + vec2f(1.0, 0.0)) * 4.0, time), blend.x);
    let bottom = mix(warp((cell + vec2f(0.0, 1.0)) * 4.0, time), warp((cell + vec2f(1.0, 1.0)) * 4.0, time), blend.x);
    let value = mix(top, bottom, blend.y);
    let matrix = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    let index = u32(pixel.y) % 4u * 4u + u32(pixel.x) % 4u;
    let threshold = (matrix[index] + 0.5) / 16.0;
    let highlight = clamp(max(1.0 - abs(value - 0.47) * 22.0, 1.0 - abs(value - 0.66) * 30.0), 0.0, 1.0) * 0.42;
    let shadow = smoothstep(0.52, 0.78, value) * 0.17;
    var amount = 0.0;
    if (highlight > threshold) {
        amount = 0.45;
    } else if (shadow > threshold) {
        amount = 0.22;
    }
    return vec4f(mix(uniforms.background.rgb, uniforms.foreground.rgb, amount), 1.0);
}
