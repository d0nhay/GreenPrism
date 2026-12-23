  // ---------------- v7.2 True Hardware WebGL 3D Minecraft Skin Engine ----------------
  let skinRafId = null;
  let skinYaw = -0.48;
  let skinPitch = 0.16;
  let skinZoom = 1.0;
  let skinAnimMode = 'walk';
  let skinShowCape = true;
  let skinHasRealCape = false;
  let skinAutoRotate = (function() {
    try { return localStorage.getItem('gp_skin_autorotate') !== '0'; } catch (_e) { return true; }
  })();
  let skinSlim = false;
  let skinDragging = false;
  let skinDragX = 0, skinDragY = 0;
  let skinGL = null;
  let skinTex = null;
  let capeTex = null;
  let skinTexW = 64, skinTexH = 64;
  let skinLastCanvas = null;
  let skinEventsBound = false;

  function m4Identity() {
    return new Float32Array([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]);
  }
  function m4Mul(a, b) {
    const out = new Float32Array(16);
    for (let c = 0; c < 4; c++) {
      const b0 = b[c*4], b1 = b[c*4+1], b2 = b[c*4+2], b3 = b[c*4+3];
      out[c*4]   = a[0]*b0 + a[4]*b1 + a[8]*b2  + a[12]*b3;
      out[c*4+1] = a[1]*b0 + a[5]*b1 + a[9]*b2  + a[13]*b3;
      out[c*4+2] = a[2]*b0 + a[6]*b1 + a[10]*b2 + a[14]*b3;
      out[c*4+3] = a[3]*b0 + a[7]*b1 + a[11]*b2 + a[15]*b3;
    }
    return out;
  }
  function m4Perspective(fovRad, aspect, near, far) {
    const f = 1.0 / Math.tan(fovRad / 2);
    const nf = 1 / (near - far);
    return new Float32Array([
      f / aspect, 0, 0, 0,
      0, f, 0, 0,
      0, 0, (far + near) * nf, -1,
      0, 0, 2 * far * near * nf, 0,
    ]);
  }
  function m4Translate(x, y, z) {
    const m = m4Identity();
    m[12] = x; m[13] = y; m[14] = z;
    return m;
  }
  function m4RotX(r) {
    const c = Math.cos(r), s = Math.sin(r);
    return new Float32Array([1,0,0,0, 0,c,s,0, 0,-s,c,0, 0,0,0,1]);
  }
  function m4RotY(r) {
    const c = Math.cos(r), s = Math.sin(r);
    return new Float32Array([c,0,-s,0, 0,1,0,0, s,0,c,0, 0,0,0,1]);
  }
  function m4RotZ(r) {
    const c = Math.cos(r), s = Math.sin(r);
    return new Float32Array([c,s,0,0, -s,c,0,0, 0,0,1,0, 0,0,0,1]);
  }

  function buildFallbackSkinCanvas() {
    const c = document.createElement('canvas');
    c.width = 64; c.height = 64;
    const ctx = c.getContext('2d');
    ctx.fillStyle = '#c89b7b'; ctx.fillRect(0, 0, 32, 16);
    ctx.fillStyle = '#2a1f1b'; ctx.fillRect(0, 0, 32, 10);
    ctx.fillStyle = '#c89b7b'; ctx.fillRect(8, 10, 8, 6);
    ctx.fillStyle = '#2a1f1b'; ctx.fillRect(8, 8, 8, 2);
    ctx.fillStyle = '#ffffff'; ctx.fillRect(9, 11, 2, 1); ctx.fillRect(13, 11, 2, 1);
    ctx.fillStyle = '#1bd96a'; ctx.fillRect(10, 11, 1, 1); ctx.fillRect(13, 11, 1, 1);
    ctx.fillStyle = '#9e6f52'; ctx.fillRect(11, 13, 2, 1);
    ctx.fillStyle = '#734a35'; ctx.fillRect(10, 14, 4, 1);

    ctx.fillStyle = '#1f2631'; ctx.fillRect(16, 16, 24, 16);
    ctx.fillStyle = '#1bd96a'; ctx.fillRect(22, 22, 4, 4);
    ctx.fillStyle = '#a7f3d0'; ctx.fillRect(23, 23, 2, 2);

    ctx.fillStyle = '#1f2631'; ctx.fillRect(40, 16, 16, 12);
    ctx.fillStyle = '#c89b7b'; ctx.fillRect(40, 28, 16, 4);
    ctx.fillStyle = '#1f2631'; ctx.fillRect(32, 48, 16, 12);
    ctx.fillStyle = '#c89b7b'; ctx.fillRect(32, 60, 16, 4);

    ctx.fillStyle = '#2b3648'; ctx.fillRect(0, 16, 16, 14);
    ctx.fillStyle = '#14171f'; ctx.fillRect(0, 30, 16, 2);
    ctx.fillStyle = '#2b3648'; ctx.fillRect(16, 48, 16, 14);
    ctx.fillStyle = '#14171f'; ctx.fillRect(16, 62, 16, 2);
    return c;
  }

  function buildEmeraldCapeCanvas() {
    const c = document.createElement('canvas');
    c.width = 64; c.height = 32;
    const ctx = c.getContext('2d');
    ctx.fillStyle = '#121720'; ctx.fillRect(0, 0, 64, 32);
    const drawEmblem = (ox, oy) => {
      ctx.fillStyle = '#151c26'; ctx.fillRect(ox, oy, 10, 16);
      ctx.fillStyle = '#1bd96a'; ctx.fillRect(ox, oy, 10, 1); ctx.fillRect(ox, oy + 15, 10, 1);
      ctx.fillStyle = '#0e8f44'; ctx.fillRect(ox + 2, oy + 4, 6, 7);
      ctx.fillStyle = '#1bd96a'; ctx.fillRect(ox + 3, oy + 5, 4, 5);
      ctx.fillStyle = '#a7f3d0'; ctx.fillRect(ox + 4, oy + 6, 2, 3);
    };
    drawEmblem(1, 1);
    drawEmblem(12, 1);
    return c;
  }

  function pushMcBox(verts, cx, cy, cz, w, h, d, u, v, tw, th, inflate = 0, mirrorX = false) {
    const hw = w / 2 + inflate;
    const hh = h / 2 + inflate;
    const hd = d / 2 + inflate;
    const x0 = cx - hw, x1 = cx + hw;
    const y0 = cy - hh, y1 = cy + hh;
    const z0 = cz - hd, z1 = cz + hd;

    const addQuad = (p0, p1, p2, p3, nx, ny, nz, rx, ry, rw, rh, flipU = false) => {
      let u0 = rx / tw, u1 = (rx + rw) / tw;
      const v0 = ry / th, v1 = (ry + rh) / th;
      if (flipU) { const t = u0; u0 = u1; u1 = t; }
      verts.push(
        p0[0], p0[1], p0[2], nx, ny, nz, u0, v0,
        p2[0], p2[1], p2[2], nx, ny, nz, u1, v1,
        p1[0], p1[1], p1[2], nx, ny, nz, u1, v0,
        p0[0], p0[1], p0[2], nx, ny, nz, u0, v0,
        p3[0], p3[1], p3[2], nx, ny, nz, u0, v1,
        p2[0], p2[1], p2[2], nx, ny, nz, u1, v1,
      );
    };

    // Front (+Z)
    addQuad([x0,y1,z1], [x1,y1,z1], [x1,y0,z1], [x0,y0,z1], 0, 0, 1,  u + d, v + d, w, h, mirrorX);
    // Back (-Z)
    addQuad([x1,y1,z0], [x0,y1,z0], [x0,y0,z0], [x1,y0,z0], 0, 0, -1, u + 2*d + w, v + d, w, h, mirrorX);
    // Right (-X)
    addQuad([x0,y1,z0], [x0,y1,z1], [x0,y0,z1], [x0,y0,z0], -1, 0, 0, mirrorX ? (u + d + w) : u, v + d, d, h, mirrorX);
    // Left (+X)
    addQuad([x1,y1,z1], [x1,y1,z0], [x1,y0,z0], [x1,y0,z1], 1, 0, 0,  mirrorX ? u : (u + d + w), v + d, d, h, mirrorX);
    // Top (+Y)
    addQuad([x0,y1,z0], [x1,y1,z0], [x1,y1,z1], [x0,y1,z1], 0, 1, 0,  u + d, v, w, d, mirrorX);
    // Bottom (-Y)
    addQuad([x0,y0,z1], [x1,y0,z1], [x1,y0,z0], [x0,y0,z0], 0, -1, 0, u + d + w, v, w, d, mirrorX);
  }

  // Real Minecraft cape UV mapping (64x32): outer back face (-Z) is (1,1,10,16), inner front face (+Z) is (12,1,10,16)
  function pushCapeBox(verts, cx, cy, cz, w, h, d) {
    const hw = w / 2, hh = h / 2, hd = d / 2;
    const x0 = cx - hw, x1 = cx + hw;
    const y0 = cy - hh, y1 = cy + hh;
    const z0 = cz - hd, z1 = cz + hd;
    const tw = 64, th = 32;
    const addQuad = (p0, p1, p2, p3, nx, ny, nz, rx, ry, rw, rh) => {
      const u0 = rx / tw, u1 = (rx + rw) / tw;
      const v0 = ry / th, v1 = (ry + rh) / th;
      verts.push(
        p0[0], p0[1], p0[2], nx, ny, nz, u0, v0,
        p2[0], p2[1], p2[2], nx, ny, nz, u1, v1,
        p1[0], p1[1], p1[2], nx, ny, nz, u1, v0,
        p0[0], p0[1], p0[2], nx, ny, nz, u0, v0,
        p3[0], p3[1], p3[2], nx, ny, nz, u0, v1,
        p2[0], p2[1], p2[2], nx, ny, nz, u1, v1,
      );
    };
    // Outer back (-Z) faces viewer when looking at player's back
    addQuad([x1,y1,z0], [x0,y1,z0], [x0,y0,z0], [x1,y0,z0], 0, 0, -1, 1, 1, 10, 16);
    // Inner face (+Z) touches player's back
    addQuad([x0,y1,z1], [x1,y1,z1], [x1,y0,z1], [x0,y0,z1], 0, 0, 1, 12, 1, 10, 16);
    // Right edge (-X)
    addQuad([x0,y1,z0], [x0,y1,z1], [x0,y0,z1], [x0,y0,z0], -1, 0, 0, 0, 1, 1, 16);
    // Left edge (+X)
    addQuad([x1,y1,z1], [x1,y1,z0], [x1,y0,z0], [x1,y0,z1], 1, 0, 0, 11, 1, 1, 16);
    // Top (+Y)
    addQuad([x0,y1,z0], [x1,y1,z0], [x1,y1,z1], [x0,y1,z1], 0, 1, 0, 1, 0, 10, 1);
    // Bottom (-Y)
    addQuad([x0,y0,z1], [x1,y0,z1], [x1,y0,z0], [x0,y0,z0], 0, -1, 0, 11, 0, 10, 1);
  }

  function makeGlBuffer(gl, arr) {
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(arr), gl.STATIC_DRAW);
    return { buf, count: arr.length / 8 };
  }

  function initWebGLSkinEngine() {
    const canvas = document.getElementById('skin3dCanvas');
    if (!canvas) return false;

    if (!skinEventsBound) {
      skinEventsBound = true;
      const stage = document.getElementById('skin3dStage');
      stage.addEventListener('mousedown', (e) => {
        if (e.target.closest('.skin3d-controls') || e.target.closest('.skin3d-top-right')) return;
        skinDragging = true;
        skinDragX = e.clientX;
        skinDragY = e.clientY;
      });
      stage.addEventListener('wheel', (e) => {
        e.preventDefault();
        skinZoom = Math.max(0.68, Math.min(1.55, skinZoom - e.deltaY * 0.001));
      }, { passive: false });
      window.addEventListener('mousemove', (e) => {
        if (!skinDragging) return;
        skinYaw += (e.clientX - skinDragX) * 0.012;
        skinPitch = Math.max(-0.85, Math.min(0.85, skinPitch + (e.clientY - skinDragY) * 0.01));
        skinDragX = e.clientX;
        skinDragY = e.clientY;
      });
      window.addEventListener('mouseup', () => { skinDragging = false; });
    }

    if (skinGL) return true;

    const gl = canvas.getContext('webgl', { alpha: true, antialias: true, depth: true, premultipliedAlpha: false });
    if (!gl) return false;

    const vsSrc = `
      attribute vec3 aPos;
      attribute vec3 aNorm;
      attribute vec2 aUv;
      uniform mat4 uMVP;
      uniform mat4 uModel;
      varying vec2 vUv;
      varying float vLight;
      void main() {
        gl_Position = uMVP * vec4(aPos, 1.0);
        vec3 n = normalize(mat3(uModel) * aNorm);
        vec3 l1 = normalize(vec3(0.45, 0.72, 0.85));
        vec3 l2 = normalize(vec3(-0.6, 0.2, -0.5));
        float d1 = max(dot(n, l1), 0.0);
        float d2 = max(dot(n, l2), 0.0);
        vLight = 0.62 + d1 * 0.42 + d2 * 0.14;
        vUv = aUv;
      }
    `;
    const fsSrc = `
      precision mediump float;
      uniform sampler2D uTex;
      varying vec2 vUv;
      varying float vLight;
      void main() {
        vec4 col = texture2D(uTex, vUv);
        if (col.a < 0.1) discard;
        gl_FragColor = vec4(col.rgb * vLight, col.a);
      }
    `;

    const compile = (type, src) => {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      return sh;
    };
    const prog = gl.createProgram();
    gl.attachShader(prog, compile(gl.VERTEX_SHADER, vsSrc));
    gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fsSrc));
    gl.linkProgram(prog);
    gl.useProgram(prog);

    skinGL = {
      gl,
      prog,
      aPos: gl.getAttribLocation(prog, 'aPos'),
      aNorm: gl.getAttribLocation(prog, 'aNorm'),
      aUv: gl.getAttribLocation(prog, 'aUv'),
      uMVP: gl.getUniformLocation(prog, 'uMVP'),
      uModel: gl.getUniformLocation(prog, 'uModel'),
      uTex: gl.getUniformLocation(prog, 'uTex'),
      meshes: {},
    };

    const makeTex = () => {
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return t;
    };

    skinTex = makeTex();
    capeTex = makeTex();
    gl.bindTexture(gl.TEXTURE_2D, capeTex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, buildEmeraldCapeCanvas());

    uploadSkinCanvasToGL(buildFallbackSkinCanvas());
    return true;
  }

  function rebuildSkinMeshes() {
    if (!skinGL) return;
    const gl = skinGL.gl;
    const tw = skinTexW, th = skinTexH;
    const isLegacy = th <= 32;
    const aw = skinSlim ? 3 : 4;

    const buildPart = (fn) => {
      const v = [];
      fn(v);
      return makeGlBuffer(gl, v);
    };

    Object.values(skinGL.meshes).forEach(m => { if (m && m.buf) gl.deleteBuffer(m.buf); });

    skinGL.meshes = {
      headBase: buildPart(v => pushMcBox(v, 0, 4, 0, 8, 8, 8, 0, 0, tw, th, 0)),
      headOver: buildPart(v => pushMcBox(v, 0, 4, 0, 8, 8, 8, 32, 0, tw, th, 0.5)),

      bodyBase: buildPart(v => pushMcBox(v, 0, 0, 0, 8, 12, 4, 16, 16, tw, th, 0)),
      bodyOver: isLegacy ? null : buildPart(v => pushMcBox(v, 0, 0, 0, 8, 12, 4, 16, 32, tw, th, 0.3)),

      rArmBase: buildPart(v => pushMcBox(v, 0, -4, 0, aw, 12, 4, 40, 16, tw, th, 0)),
      rArmOver: isLegacy ? null : buildPart(v => pushMcBox(v, 0, -4, 0, aw, 12, 4, 40, 32, tw, th, 0.3)),

      lArmBase: buildPart(v => pushMcBox(v, 0, -4, 0, aw, 12, 4, isLegacy ? 40 : 32, isLegacy ? 16 : 48, tw, th, 0, isLegacy)),
      lArmOver: isLegacy ? null : buildPart(v => pushMcBox(v, 0, -4, 0, aw, 12, 4, 48, 48, tw, th, 0.3)),

      rLegBase: buildPart(v => pushMcBox(v, 0, -6, 0, 4, 12, 4, 0, 16, tw, th, 0)),
      rLegOver: isLegacy ? null : buildPart(v => pushMcBox(v, 0, -6, 0, 4, 12, 4, 0, 32, tw, th, 0.3)),

      lLegBase: buildPart(v => pushMcBox(v, 0, -6, 0, 4, 12, 4, isLegacy ? 0 : 16, isLegacy ? 16 : 48, tw, th, 0, isLegacy)),
      lLegOver: isLegacy ? null : buildPart(v => pushMcBox(v, 0, -6, 0, 4, 12, 4, 0, 48, tw, th, 0.3)),

      cape: buildPart(v => pushCapeBox(v, 0, -8, -0.5, 10, 16, 1)),
    };
  }

  function uploadSkinCanvasToGL(srcCanvas) {
    skinLastCanvas = srcCanvas;
    if (!initWebGLSkinEngine()) return;
    const gl = skinGL.gl;
    skinTexW = srcCanvas.width || 64;
    skinTexH = srcCanvas.height || 64;
    gl.bindTexture(gl.TEXTURE_2D, skinTex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, srcCanvas);
    rebuildSkinMeshes();
  }

  function applySkinDataUri(uri) {
    if (!uri) { uploadSkinCanvasToGL(buildFallbackSkinCanvas()); return; }
    const img = new Image();
    img.onload = () => {
      const c = document.createElement('canvas');
      c.width = img.width || 64;
      c.height = img.height || 64;
      const ctx = c.getContext('2d');
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(img, 0, 0);
      uploadSkinCanvasToGL(c);
    };
    img.onerror = () => uploadSkinCanvasToGL(buildFallbackSkinCanvas());
    img.src = uri;
  }

  async function loadSkin3DForUser(username, accountType = null) {
    initWebGLSkinEngine();
    if (!window.pywebview) return;
    const atype = accountType || (state && state.active_account_type) || 'offline';
    const res = await window.pywebview.api.get_skin_texture(username, atype);
    if (res && res.ok && res.uri) {
      if (typeof res.slim === 'boolean' && res.slim !== skinSlim) {
        setSkinModelUI(res.slim);
      }
      applySkinDataUri(res.uri);
    } else {
      uploadSkinCanvasToGL(buildFallbackSkinCanvas());
    }
  }

  async function pickLocalSkin() {
    if (!window.pywebview) return;
    const res = await window.pywebview.api.pick_local_skin_file();
    if (res && res.ok && res.uri) {
      applySkinDataUri(res.uri);
      showToast('Скин загружен');
    } else if (res && res.error) {
      showToast(res.error, 'warn');
    }
  }

  function applyCapeDataUri(uri) {
    if (!initWebGLSkinEngine()) return;
    const gl = skinGL.gl;
    const capeBtn = document.getElementById('sCapeBtn');
    if (!uri) {
      skinHasRealCape = false;
      skinShowCape = false;
      if (capeBtn) capeBtn.classList.remove('active');
      gl.bindTexture(gl.TEXTURE_2D, capeTex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, buildEmeraldCapeCanvas());
      return;
    }
    const img = new Image();
    img.onload = () => {
      const c = document.createElement('canvas');
      c.width = img.width || 64;
      c.height = img.height || 32;
      const ctx = c.getContext('2d');
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(img, 0, 0);
      gl.bindTexture(gl.TEXTURE_2D, capeTex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c);
      skinHasRealCape = true;
      skinShowCape = true;
      if (capeBtn) capeBtn.classList.add('active');
    };
    img.onerror = () => {
      skinHasRealCape = false;
      skinShowCape = false;
      if (capeBtn) capeBtn.classList.remove('active');
    };
    img.src = uri;
  }

  function setSkinModelUI(slim) {
    skinSlim = Boolean(slim);
    const btn = document.getElementById('sModelBtn');
    if (btn) {
      btn.textContent = skinSlim ? 'Alex' : 'Steve';
      btn.classList.toggle('active', skinSlim);
    }
    const cBtn = document.getElementById('cosModelClassic');
    const sBtn = document.getElementById('cosModelSlim');
    if (cBtn) cBtn.classList.toggle('active', !skinSlim);
    if (sBtn) sBtn.classList.toggle('active', skinSlim);
    rebuildSkinMeshes();
  }

  function syncSkinAutoRotateBtn() {
    const btn = document.getElementById('sRotBtn');
    if (!btn) return;
    btn.classList.toggle('active', skinAutoRotate);
    btn.title = skinAutoRotate ? 'Автовращение включено (нажми, чтобы остановить)' : 'Автовращение выключено (нажми, чтобы включить)';
  }

  function toggleSkinAutoRotate() {
    skinAutoRotate = !skinAutoRotate;
    try { localStorage.setItem('gp_skin_autorotate', skinAutoRotate ? '1' : '0'); } catch (_e) {}
    syncSkinAutoRotateBtn();
  }

  function toggleSkinModel() {
    if (typeof changeMcSkinVariant === 'function' && state && state.active_account_type === 'msa') {
      changeMcSkinVariant(skinSlim ? 'classic' : 'slim');
      return;
    }
    setSkinModelUI(!skinSlim);
  }

  function setSkinAnim(mode) {
    skinAnimMode = mode;
    document.getElementById('sAnimWalk').classList.toggle('active', mode === 'walk');
    document.getElementById('sAnimRun').classList.toggle('active', mode === 'run');
    document.getElementById('sAnimIdle').classList.toggle('active', mode === 'idle');
    document.getElementById('sAnimWave').classList.toggle('active', mode === 'wave');
  }

  function toggleSkinCape() {
    skinShowCape = !skinShowCape;
    document.getElementById('sCapeBtn').classList.toggle('active', skinShowCape);
  }

  function drawGlMesh(mesh, modelMat, vpMat, texture, cullBack) {
    if (!mesh || !skinGL) return;
    const { gl, aPos, aNorm, aUv, uMVP, uModel, uTex } = skinGL;
    if (cullBack) gl.enable(gl.CULL_FACE);
    else gl.disable(gl.CULL_FACE);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.uniform1i(uTex, 0);

    const mvp = m4Mul(vpMat, modelMat);
    gl.uniformMatrix4fv(uMVP, false, mvp);
    gl.uniformMatrix4fv(uModel, false, modelMat);

    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buf);
    const stride = 8 * 4;
    gl.enableVertexAttribArray(aPos);
    gl.vertexAttribPointer(aPos, 3, gl.FLOAT, false, stride, 0);
    gl.enableVertexAttribArray(aNorm);
    gl.vertexAttribPointer(aNorm, 3, gl.FLOAT, false, stride, 3 * 4);
    gl.enableVertexAttribArray(aUv);
    gl.vertexAttribPointer(aUv, 2, gl.FLOAT, false, stride, 6 * 4);

    gl.drawArrays(gl.TRIANGLES, 0, mesh.count);
  }

  function startSkin3D(username, accountType = null) {
    if (!initWebGLSkinEngine()) return;
    syncSkinAutoRotateBtn();
    loadSkin3DForUser(username, accountType);
    if (skinRafId) cancelAnimationFrame(skinRafId);
    const tStart = performance.now();

    function tick(now) {
      const canvas = document.getElementById('skin3dCanvas');
      if (!canvas || !skinGL) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const cw = Math.max(10, Math.round(canvas.clientWidth * dpr));
      const ch = Math.max(10, Math.round(canvas.clientHeight * dpr));
      if (canvas.width !== cw || canvas.height !== ch) {
        canvas.width = cw;
        canvas.height = ch;
      }

      const gl = skinGL.gl;
      gl.viewport(0, 0, cw, ch);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

      const t = (now - tStart) * 0.001;
      if (!skinDragging && skinAutoRotate) skinYaw += 0.0065;

      let bob = 0, armR = 0, armL = 0, armRz = -0.05, armLz = 0.05, legR = 0, legL = 0, headY = 0, headX = 0, capeX = 0.16;

      if (skinAnimMode === 'walk') {
        const w = Math.sin(t * 5.0);
        bob = Math.abs(Math.cos(t * 5.0)) * 0.55;
        armR = w * 0.55;
        armL = -w * 0.55;
        legR = -w * 0.55;
        legL = w * 0.55;
        headY = Math.sin(t * 1.4) * 0.18;
        capeX = 0.24 + Math.abs(w) * 0.2;
      } else if (skinAnimMode === 'run') {
        const w = Math.sin(t * 9.5);
        bob = Math.abs(Math.cos(t * 9.5)) * 1.1;
        armR = w * 1.05;
        armL = -w * 1.05;
        legR = -w * 1.0;
        legL = w * 1.0;
        headY = Math.sin(t * 2.2) * 0.14;
        headX = 0.08;
        capeX = 0.52 + Math.abs(w) * 0.34;
      } else if (skinAnimMode === 'wave') {
        bob = Math.sin(t * 2.4) * 0.25;
        armR = -2.75 + Math.sin(t * 7.5) * 0.08;
        armRz = 0.48 + Math.sin(t * 7.5) * 0.24;
        armL = Math.sin(t * 2.2) * 0.08;
        headY = Math.sin(t * 2.0) * 0.20;
        capeX = 0.18 + Math.sin(t * 2.2) * 0.04;
      } else {
        bob = Math.sin(t * 2.2) * 0.22;
        armR = Math.sin(t * 2.2) * 0.06;
        armL = -Math.sin(t * 2.2) * 0.06;
        armRz = -0.06 - Math.sin(t * 2.2) * 0.03;
        armLz = 0.06 + Math.sin(t * 2.2) * 0.03;
        headY = Math.sin(t * 1.1) * 0.14;
        capeX = 0.14 + Math.sin(t * 2.0) * 0.04;
      }

      const proj = m4Perspective(0.68, cw / ch, 1.0, 200.0);
      const view = m4Translate(0, 1.8, -52.0 / skinZoom);
      const vp = m4Mul(proj, view);

      const root = m4Mul(
        m4Translate(0, bob, 0),
        m4Mul(m4RotX(skinPitch), m4RotY(skinYaw))
      );

      const armX = skinSlim ? 5.5 : 6.0;
      const m = skinGL.meshes;

      const mHead = m4Mul(root, m4Mul(m4Translate(0, 6, 0), m4Mul(m4RotY(headY), m4RotX(headX))));
      const mBody = root;
      const mRArm = m4Mul(root, m4Mul(m4Translate(-armX, 4, 0), m4Mul(m4RotZ(armRz), m4RotX(armR))));
      const mLArm = m4Mul(root, m4Mul(m4Translate(armX, 4, 0), m4Mul(m4RotZ(armLz), m4RotX(armL))));
      const mRLeg = m4Mul(root, m4Mul(m4Translate(-2, -6, 0), m4RotX(legR)));
      const mLLeg = m4Mul(root, m4Mul(m4Translate(2, -6, 0), m4RotX(legL)));
      const mCape = m4Mul(root, m4Mul(m4Translate(0, 5.6, -2.5), m4RotX(capeX)));

      drawGlMesh(m.headBase, mHead, vp, skinTex, true);
      drawGlMesh(m.bodyBase, mBody, vp, skinTex, true);
      drawGlMesh(m.rArmBase, mRArm, vp, skinTex, true);
      drawGlMesh(m.lArmBase, mLArm, vp, skinTex, true);
      drawGlMesh(m.rLegBase, mRLeg, vp, skinTex, true);
      drawGlMesh(m.lLegBase, mLLeg, vp, skinTex, true);
      if (skinShowCape) drawGlMesh(m.cape, mCape, vp, capeTex, false);

      drawGlMesh(m.headOver, mHead, vp, skinTex, false);
      drawGlMesh(m.bodyOver, mBody, vp, skinTex, false);
      drawGlMesh(m.rArmOver, mRArm, vp, skinTex, false);
      drawGlMesh(m.lArmOver, mLArm, vp, skinTex, false);
      drawGlMesh(m.rLegOver, mRLeg, vp, skinTex, false);
      drawGlMesh(m.lLegOver, mLLeg, vp, skinTex, false);

      skinRafId = requestAnimationFrame(tick);
    }
    skinRafId = requestAnimationFrame(tick);
  }

  function stopSkin3D() {
    if (skinRafId) { cancelAnimationFrame(skinRafId); skinRafId = null; }
  }

