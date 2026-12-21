"""Generate a small animated skin for the Blender import test in background mode."""
from pathlib import Path

import bpy

dest = Path(__file__).resolve().parents[2] / "target" / "RigFixture.blend"
dest.parent.mkdir(exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_cube_add()
obj = bpy.context.object
bpy.ops.object.armature_add()
arm = bpy.context.object
obj.parent = arm
obj.modifiers.new("Skin", "ARMATURE").object = arm
obj.vertex_groups.new(name="Bone").add(list(range(8)), 1.0, "REPLACE")
bpy.context.scene.frame_end = 25
bone = arm.pose.bones[0]
bone.keyframe_insert(data_path="location", frame=1)
bone.location.x = 3
bone.keyframe_insert(data_path="location", frame=25)
bpy.context.scene.frame_set(1)
bpy.ops.wm.save_as_mainfile(filepath=str(dest))
