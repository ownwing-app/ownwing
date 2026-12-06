// The editor's preview renderer: the base image (one request when the editor opens) drawn through the
// edit's geometry, then the per-pixel step of the server's renderer. WebGL2 does it per frame (the
// tone LUT as a 256×1 texture, everything else as uniforms); without WebGL2 a 2D canvas does the
// same on the CPU, at a smaller size. The shader is `shadePixel` in editMath.ts, line for line.
import { invert, shadeImage, type Mat, type Shade, type View } from "./editMath";

export type Source = { image: ImageBitmap | HTMLCanvasElement; w: number; h: number };

export interface Preview {
  readonly kind: "webgl2" | "cpu";
  /** Draw `src` through `v` with `s` into the canvas (which takes the view's size). */
  draw(src: Source, v: View, s: Shade): void;
  dispose(): void;
}

const VERT = `#version 300 es
in vec2 aPos;
uniform vec2 uOutSize;
out vec2 vOut;
void main() {
  // output pixel coordinates, y down (row 0 at the top), like the server's xcol / yrow
  vOut = vec2(aPos.x * 0.5 + 0.5, 0.5 - aPos.y * 0.5) * uOutSize;
  gl_Position = vec4(aPos, 0.0, 1.0);
}`;

const FRAG = `#version 300 es
precision highp float;
uniform sampler2D uImg;
uniform sampler2D uLut;
uniform mat3 uToBase;     // output pixels -> base image pixels
uniform vec2 uBaseSize;
uniform bool uAdjust;
uniform float uSat, uVib, uWarm, uTint, uVig, uMono;
uniform vec2 uVigC, uVigK;  // vignette centre (output px) and per-axis 1/half-diagonal
in vec2 vOut;
out vec4 color;
float lut(float c) {
  float v = texelFetch(uLut, ivec2(int(floor(c * 255.0 + 0.5)), 0), 0).r;
  return floor(v * 255.0 + 0.5);
}
void main() {
  vec2 p = (uToBase * vec3(vOut, 1.0)).xy;
  vec3 t = texture(uImg, p / uBaseSize).rgb;
  if (!uAdjust) { color = vec4(t, 1.0); return; }
  float r = lut(t.r) + uWarm + uTint * 0.5;
  float g = lut(t.g) + uWarm * 0.25 - uTint;
  float b = lut(t.b) - uWarm + uTint * 0.5;
  float y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  float s = uSat;
  if (abs(uVib) > 1e-3) {
    float mx = max(r, max(g, b));
    float mn = min(r, min(g, b));
    float cur = mx > 0.0 ? (mx - mn) / mx : 0.0;
    s *= 1.0 + uVib * (1.0 - cur) * 0.9;
  }
  s *= 1.0 - uMono;
  vec3 c = vec3(y) + (vec3(r, g, b) - vec3(y)) * s;
  if (abs(uVig) > 1e-3) {
    vec2 d2 = (floor(vOut) - uVigC) * uVigK;
    float tt = clamp((length(d2) - 0.35) / 0.65, 0.0, 1.0);
    tt = tt * tt * (3.0 - 2.0 * tt);
    if (uVig > 0.0) c *= 1.0 - uVig * 0.65 * tt;
    else c += (vec3(255.0) - c) * (-uVig * 0.6 * tt);
  }
  color = vec4(floor(clamp(c, 0.0, 255.0)) / 255.0, 1.0);
}`;

const asMat3 = ([a, b, c, d, e, f]: Mat) => new Float32Array([a, b, 0, c, d, 0, e, f, 1]);

/** Draw `src` through the view's geometry into a 2D canvas of the view's size (no shading); `smooth`
 * false samples single pixels (for histograms). */
export function drawGeometry(cv: HTMLCanvasElement | OffscreenCanvas, src: Source, v: View, smooth = true) {
  cv.width = v.outW;
  cv.height = v.outH;
  const ctx = cv.getContext("2d", { willReadFrequently: true }) as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, v.outW, v.outH);
  ctx.imageSmoothingEnabled = smooth;
  ctx.imageSmoothingQuality = "high";
  // the source may be a smaller copy of the base: scale its pixels up to base pixels first
  const k = v.baseW / src.w;
  const [a, b, c, d, e, f] = v.toOut;
  ctx.setTransform(a * k, b * k, c * k, d * k, e, f);
  ctx.drawImage(src.image, 0, 0);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  return ctx;
}

function cpuPreview(canvas: HTMLCanvasElement): Preview {
  return {
    kind: "cpu",
    draw(src, v, s) {
      const ctx = drawGeometry(canvas, src, v) as CanvasRenderingContext2D;
      if (!s.adjusting) return;
      const img = ctx.getImageData(0, 0, v.outW, v.outH);
      shadeImage(s, img.data, v.outW, v.vig);
      ctx.putImageData(img, 0, 0);
    },
    dispose() {},
  };
}

function glPreview(canvas: HTMLCanvasElement, gl: WebGL2RenderingContext): Preview | null {
  const shader = (type: number, text: string) => {
    const sh = gl.createShader(type)!;
    gl.shaderSource(sh, text);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh) ?? "shader");
    return sh;
  };
  let prog: WebGLProgram;
  try {
    prog = gl.createProgram()!;
    gl.attachShader(prog, shader(gl.VERTEX_SHADER, VERT));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, FRAG));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog) ?? "link");
  } catch (err) {
    console.warn("editor preview: WebGL2 shader failed, using the CPU", err);
    return null;
  }
  gl.useProgram(prog);
  const u = (n: string) => gl.getUniformLocation(prog, n);
  const U = {
    img: u("uImg"), lut: u("uLut"), toBase: u("uToBase"), baseSize: u("uBaseSize"), outSize: u("uOutSize"), adjust: u("uAdjust"),
    sat: u("uSat"), vib: u("uVib"), warm: u("uWarm"), tint: u("uTint"), vig: u("uVig"), mono: u("uMono"), vigC: u("uVigC"), vigK: u("uVigK"),
  };
  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(prog, "aPos");
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

  const imgTex = gl.createTexture();
  const lutTex = gl.createTexture();
  gl.activeTexture(gl.TEXTURE1);
  gl.bindTexture(gl.TEXTURE_2D, lutTex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D, imgTex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.uniform1i(U.img, 0);
  gl.uniform1i(U.lut, 1);

  let uploaded: Source["image"] | null = null;
  let lastLut: Uint8Array | null = null;
  return {
    kind: "webgl2",
    draw(src, v, s) {
      if (gl.isContextLost()) return;
      if (uploaded !== src.image) {
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, imgTex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, src.image);
        uploaded = src.image;
      }
      if (lastLut !== s.lut) {
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, lutTex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 256, 1, 0, gl.RED, gl.UNSIGNED_BYTE, s.lut);
        gl.activeTexture(gl.TEXTURE0);
        lastLut = s.lut;
      }
      if (canvas.width !== v.outW) canvas.width = v.outW;
      if (canvas.height !== v.outH) canvas.height = v.outH;
      gl.viewport(0, 0, v.outW, v.outH);
      // output px -> base px, then into this source's pixels (it may be a smaller copy)
      const k = src.w / v.baseW;
      const [a, b, c, d, e, f] = invert(v.toOut);
      gl.uniformMatrix3fv(U.toBase, false, asMat3([a * k, b * k, c * k, d * k, e * k, f * k]));
      gl.uniform2f(U.baseSize, src.w, src.h);
      gl.uniform2f(U.outSize, v.outW, v.outH);
      gl.uniform1i(U.adjust, s.adjusting ? 1 : 0);
      gl.uniform1f(U.sat, s.sat);
      gl.uniform1f(U.vib, s.vib);
      gl.uniform1f(U.warm, s.warm);
      gl.uniform1f(U.tint, s.tint);
      gl.uniform1f(U.vig, s.vig);
      gl.uniform1f(U.mono, s.mono);
      gl.uniform2f(U.vigC, v.vig.cx, v.vig.cy);
      gl.uniform2f(U.vigK, v.vig.kx, v.vig.ky);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    dispose() {
      gl.deleteTexture(imgTex);
      gl.deleteTexture(lutTex);
      gl.deleteBuffer(buf);
      gl.deleteProgram(prog);
    },
  };
}

const GL_OPTIONS: WebGLContextAttributes = { alpha: false, antialias: false, depth: false, stencil: false, premultipliedAlpha: false, preserveDrawingBuffer: true };
let glWorks: boolean | null = null;
/** WebGL2 with this shader, tried once on a spare canvas (a canvas that got a WebGL context can't fall back to 2D). */
function webgl2Works() {
  if (glWorks === null) {
    const gl = document.createElement("canvas").getContext("webgl2", GL_OPTIONS);
    const p = gl ? glPreview(document.createElement("canvas"), gl) : null;
    p?.dispose();
    gl?.getExtension("WEBGL_lose_context")?.loseContext();
    glWorks = !!p;
  }
  return glWorks;
}

/** A renderer on `canvas`: WebGL2 when the browser has it, the CPU otherwise (also with `?cpu-preview`). */
export function createPreview(canvas: HTMLCanvasElement): Preview {
  const forceCpu = new URLSearchParams(location.search).has("cpu-preview");
  const gl = !forceCpu && webgl2Works() ? canvas.getContext("webgl2", GL_OPTIONS) : null;
  let inner = gl && glPreview(canvas, gl);
  if (!gl || !inner) return cpuPreview(canvas);
  // a lost context (a backgrounded tab, a GPU reset) comes back empty: build it again, draw the last frame
  let last: Parameters<Preview["draw"]> | null = null;
  const lost = (ev: Event) => ev.preventDefault();
  const restored = () => {
    inner = glPreview(canvas, gl);
    if (inner && last) inner.draw(...last);
  };
  canvas.addEventListener("webglcontextlost", lost);
  canvas.addEventListener("webglcontextrestored", restored);
  return {
    kind: "webgl2",
    draw(...args) {
      last = args;
      inner?.draw(...args);
    },
    dispose() {
      canvas.removeEventListener("webglcontextlost", lost);
      canvas.removeEventListener("webglcontextrestored", restored);
      inner?.dispose();
      last = null;
    },
  };
}
