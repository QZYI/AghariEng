@Script
@RequireComponent("mesh")
class MeshRipple extends Runtime<MeshConstruct> {
  @Property() amplitude = 0.3;
  @Property() speed = 3;
  @Property() frequency = 1;
  override OnUpdate() {
    const mesh = this.Entity.Mesh;
    for (let i = 0; i < mesh.VertexCount; i++) {
      const v = mesh.GetVertex(i);
      mesh.SetVertexPosition(i, v.X, v.Y + this.amplitude * Math.sin(v.X * this.frequency + Scene.Uptime * this.speed), v.Z);
    }
  }
}

@Script
@RequireComponent("canvas")
class PrismControls extends Runtime {}
