import * as Schedule from "@engine/builtin/scheduler";
import * as Input from "@engine/builtin/input";
import { Compress, Decompress } from "@engine/builtin/compression";
import * as Physics from "@engine/physics";

@Script
@Global
class Probe extends Runtime {
  override OnInit() {
    const curve = Construct.BezierCurve("path", undefined, [-5,5]);
    const hud = Construct.BillboardCanvas();
    const decal = Construct.Decal();
    const bytes = new Uint8Array(1000).map((_,i) => i < 500 ? 255 : i);
    const packed = Compress(bytes);
    const unpacked = Decompress(packed);
    if (packed.length >= bytes.length || unpacked.length !== bytes.length ||
        bytes.some((v,i) => unpacked[i] !== v)) throw Error("roundtrip");
    for (const bad of [new Uint8Array([128]), new Uint8Array([3,1]), packed]) {
      let failed = false;
      try { Decompress(bad, 999); } catch { failed = true; }
      if (!failed) throw Error("bad packet accepted");
    }
    curve.Transform = new Transform(new Vector3(0, 4, 0));
    if (curve.Sample(0).Y !== 5.5) throw Error("world sample");
    curve.Name = String(curve.Curve.Sample(0).Y);
    const a = Construct.BoxCollider();
    const b = Construct.BoxCollider();
    const camera = Construct.Camera();
    camera.Parent = b;
    Scene.UsedCamera = camera;
    camera.OnRemoval(() => hud.Name = "child");
    b.OnRemoval(() => { hud.Name += " parent"; b.Remove(); });
    Physics.OnContact(a, () => decal.Name += " hit");
    a.OnCollision((other, phase) => {
      if (phase === "enter") other.Remove();
      else a.Remove();
    });
    Schedule.Defer(() => curve.Name += " canceled")();
    Schedule.Defer(() => curve.Name += " deferred");
    Schedule.Sleep(0.03).then(() => curve.Name += " slept");
    Schedule.Await(() => Input.WasReleased("jump")).then(() => curve.Name += " released");
    Input.Bind("jump", "Key.Space", "Pad.7.South");
    Input.OnEvent(e => { if (e.kind === "Down") decal.Name += " down"; });
  }
  OnUpdate() {
    const d = Scene.Entities.find(e => e.IsDecal)!;
    if (Input.WasPressed("jump") && Input.IsDown("jump") && Input.Axis("Pad.7.LeftX") === 0.5 && Input.Touches.length === 1)
      d.Name += " pressed";
    if (Input.WasReleased("jump") && !Input.IsDown("jump") && !Input.Axis("Pad.7.LeftX") && Input.Touches.length === 0)
      d.Name += " clear";
  }
}
