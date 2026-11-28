import test from "node:test";
import assert from "node:assert/strict";
import {
  applyPointerLockDelta,
  clientPointToNormalized,
  computeContainedVideoRect,
} from "./coordinateTransform.ts";

test("computeContainedVideoRect fits landscape video inside portrait player without stretching", () => {
  // 540x1098 player viewport displaying 1280x576 landscape Android stream
  const rect = computeContainedVideoRect(540, 1098, 1280, 576);
  assert.equal(rect.width, 540);
  assert.equal(rect.height, 243);
  assert.equal(rect.left, 0);
  assert.ok(Math.abs(rect.top - 427.5) < 0.01);
});

test("computeContainedVideoRect fits portrait video inside wide dashboard viewport", () => {
  // 1000x800 viewport displaying 576x1280 portrait Android stream
  const rect = computeContainedVideoRect(1000, 800, 576, 1280);
  assert.equal(rect.height, 800);
  assert.equal(rect.width, 360);
  assert.equal(rect.top, 0);
  assert.equal(rect.left, 320);
});

test("clientPointToNormalized maps clicks accurately even if container has letterbox bars", () => {
  // Container box at (100, 50) of size 540x1098 with 1280x576 landscape video
  // Rendered video is 540x243 starting at top = 50 + 427.5 = 477.5
  const box = { left: 100, top: 50, width: 540, height: 1098 };

  // Center of video: x = 100 + 270 = 370, y = 477.5 + 121.5 = 599
  const center = clientPointToNormalized(370, 599, box, 1280, 576);
  assert.ok(center);
  assert.ok(Math.abs(center.normX - 0.5) < 1e-6);
  assert.ok(Math.abs(center.normY - 0.5) < 1e-6);

  // Top-left corner of rendered video (not top-left of letterbox!)
  const topLeft = clientPointToNormalized(100, 477.5, box, 1280, 576);
  assert.ok(topLeft);
  assert.ok(Math.abs(topLeft.normX - 0) < 1e-6);
  assert.ok(Math.abs(topLeft.normY - 0) < 1e-6);

  // Bottom-right corner of rendered video
  const bottomRight = clientPointToNormalized(640, 477.5 + 243, box, 1280, 576);
  assert.ok(bottomRight);
  assert.ok(Math.abs(bottomRight.normX - 1) < 1e-6);
  assert.ok(Math.abs(bottomRight.normY - 1) < 1e-6);

  // Click in top letterbox bar clamps cleanly to y=0
  const above = clientPointToNormalized(370, 100, box, 1280, 576);
  assert.ok(above);
  assert.equal(above.normY, 0);
});

test("clientPointToNormalized is invariant across Windows DPI scales (100%-200%)", () => {
  // Physical 1920x1080 window scaled at 100%, 125%, 150%, 175%, 200% reports CSS pixels = physical / dpr
  const scales = [1.0, 1.25, 1.5, 1.75, 2.0];
  for (const dpr of scales) {
    const box = {
      left: 200 / dpr,
      top: 100 / dpr,
      width: 540 / dpr,
      height: 1200 / dpr,
    };
    // Target physical click at 75% width, 25% height inside box
    const clientX = box.left + box.width * 0.75;
    const clientY = box.top + box.height * 0.25;
    const pt = clientPointToNormalized(clientX, clientY, box, 540, 1200);
    assert.ok(pt);
    assert.ok(Math.abs(pt.normX - 0.75) < 1e-6, `DPR ${dpr} normX mismatch`);
    assert.ok(Math.abs(pt.normY - 0.25) < 1e-6, `DPR ${dpr} normY mismatch`);
  }
});

test("applyPointerLockDelta moves and clamps normalized coordinates", () => {
  const moved = applyPointerLockDelta(0.5, 0.5, 100, -50, 500, 1000, 1.0);
  assert.ok(Math.abs(moved.normX - 0.7) < 1e-6);
  assert.ok(Math.abs(moved.normY - 0.45) < 1e-6);

  const clamped = applyPointerLockDelta(0.95, 0.05, 200, -200, 500, 1000, 1.0);
  assert.equal(clamped.normX, 1);
  assert.equal(clamped.normY, 0);
});
