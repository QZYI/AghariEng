use anyhow::{Context, Result, bail};
use std::{collections::HashMap, path::Path};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshVertexData {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshData {
    pub vertices: Vec<MeshVertexData>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn validate(&self) -> Result<()> {
        if self.vertices.is_empty()
            || self.indices.is_empty()
            || !self.indices.len().is_multiple_of(3)
        {
            bail!("mesh must contain vertices and triangle indices");
        }
        // MeshVertexData is a packed stream of f32 attributes. Check it in one pass.
        if bytemuck::cast_slice::<MeshVertexData, f32>(&self.vertices)
            .iter()
            .any(|v| !v.is_finite())
        {
            bail!("mesh vertices must contain only finite values");
        }
        if self
            .indices
            .iter()
            .any(|index| *index as usize >= self.vertices.len())
        {
            bail!("mesh index references a missing vertex");
        }
        if self.vertices.len() > u32::MAX as usize {
            bail!("mesh has more vertices than the engine supports");
        }
        Ok(())
    }

    /// Uniform refinement keeps shared edges identical and UV seams independent.
    pub fn refined(&self, texels: u32) -> Option<Self> {
        let span = self
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| {
                let [a, b, c] = tri.map(|k| self.vertices[k as usize].uv);
                [(a, b), (b, c), (c, a)]
                    .into_iter()
                    .map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()))
                    .fold(0., f32::max)
            })
            .fold(0., f32::max);
        let mut footprint = span * texels as f32;
        let mut result = None;
        while footprint > 2. {
            let src = result.as_ref().unwrap_or(self);
            if src.indices.len() / 3 > 32768 {
                break;
            }
            let mut vertices = src.vertices.clone();
            let mut indices = Vec::with_capacity(src.indices.len() * 4);
            let mut edges = HashMap::new();
            let mut midpoint = |a: u32, b: u32| {
                *edges.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let [a, b] = [a, b].map(|i| src.vertices[i as usize]);
                    let mid =
                        |p: [f32; 3], q: [f32; 3]| std::array::from_fn(|i| (p[i] + q[i]) * 0.5);
                    vertices.push(MeshVertexData {
                        position: mid(a.position, b.position),
                        normal: normalize(mid(a.normal, b.normal)),
                        color: mid(a.color, b.color),
                        uv: std::array::from_fn(|i| (a.uv[i] + b.uv[i]) * 0.5),
                    });
                    (vertices.len() - 1) as u32
                })
            };
            for &[a, b, c] in src.indices.as_chunks::<3>().0 {
                let (u, v, w) = (midpoint(a, b), midpoint(b, c), midpoint(c, a));
                indices.extend([a, u, w, u, b, v, w, v, c, u, v, w]);
            }
            result = Some(Self { vertices, indices });
            footprint *= 0.5;
        }
        result
    }
    pub fn recalculate_normals(&mut self) {
        for vertex in &mut self.vertices {
            vertex.normal = [0.0; 3];
        }
        for triangle in self.indices.as_chunks::<3>().0 {
            let a = self.vertices[triangle[0] as usize].position;
            let b = self.vertices[triangle[1] as usize].position;
            let c = self.vertices[triangle[2] as usize].position;
            let normal = cross(subtract(b, a), subtract(c, a));
            for index in triangle {
                for (axis, component) in normal.iter().enumerate() {
                    self.vertices[*index as usize].normal[axis] += component;
                }
            }
        }
        for vertex in &mut self.vertices {
            vertex.normal = normalize(vertex.normal);
        }
    }
}

pub fn primitive_geometry(primitive: &str) -> Result<MeshData> {
    let mesh = match primitive {
        "cube" => cube(),
        "plane" => plane(),
        "cylinder" => cylinder(),
        "sphere" => sphere(),
        "torus" => torus(),
        _ => bail!("unsupported primitive `{primitive}`"),
    };
    Ok(mesh)
}

pub fn load_mesh(path: &Path) -> Result<MeshData> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut mesh = match extension.as_str() {
        "obj" => load_obj(path)?,
        "gltf" | "glb" => load_gltf(path)?,
        _ => bail!(
            "unsupported mesh file `{}` (expected .obj, .gltf, or .glb)",
            path.display()
        ),
    };
    if mesh.vertices.iter().all(|vertex| vertex.normal == [0.0; 3]) {
        mesh.recalculate_normals();
    }
    mesh.validate()
        .with_context(|| format!("invalid mesh in {}", path.display()))?;
    Ok(mesh)
}

fn load_obj(path: &Path) -> Result<MeshData> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read OBJ mesh {}", path.display()))?;
    parse_obj(&source)
}

pub fn parse_obj(source: &str) -> Result<MeshData> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut vertex_map = HashMap::new();

    for (line_index, line) in source.lines().enumerate() {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("v") => positions.push(read_obj_vec3(fields, line_index, "position")?),
            Some("vt") => {
                let u: f32 = fields.next().context("missing OBJ U")?.parse()?;
                let v: f32 = fields.next().unwrap_or("0").parse()?;
                uvs.push([u, 1.0 - v]);
            }
            Some("vn") => normals.push(read_obj_vec3(fields, line_index, "normal")?),
            Some("f") => {
                let face = fields
                    .map(|field| {
                        obj_vertex(field, positions.len(), uvs.len(), normals.len(), line_index)
                    })
                    .collect::<Result<Vec<_>>>()?;
                if face.len() < 3 {
                    bail!(
                        "OBJ face on line {} has fewer than three vertices",
                        line_index + 1
                    );
                }
                let mut face_indices = Vec::with_capacity(face.len());
                for (position, uv, normal) in face {
                    let key = (position, uv, normal);
                    let index = *vertex_map.entry(key).or_insert_with(|| {
                        let index = vertices.len() as u32;
                        vertices.push(MeshVertexData {
                            position: positions[position],
                            uv: uv.map_or_else(
                                || {
                                    planar_uv(
                                        positions[position],
                                        normal.map_or([0.0, 1.0, 0.0], |i| normals[i]),
                                    )
                                },
                                |i| uvs[i],
                            ),
                            normal: normal.map_or([0.0; 3], |normal| normals[normal]),
                            color: [1.0; 3],
                        });
                        index
                    });
                    face_indices.push(index);
                }
                for triangle in 1..face_indices.len() - 1 {
                    indices.extend_from_slice(&[
                        face_indices[0],
                        face_indices[triangle],
                        face_indices[triangle + 1],
                    ]);
                }
            }
            _ => {}
        }
    }
    Ok(MeshData { vertices, indices })
}

fn read_obj_vec3<'a>(
    mut fields: impl Iterator<Item = &'a str>,
    line_index: usize,
    label: &str,
) -> Result<[f32; 3]> {
    let mut values = [0.0; 3];
    for value in &mut values {
        *value = fields
            .next()
            .with_context(|| format!("OBJ {label} on line {} is incomplete", line_index + 1))?
            .parse()
            .with_context(|| format!("OBJ {label} on line {} is invalid", line_index + 1))?;
    }
    Ok(values)
}

fn obj_vertex(
    field: &str,
    position_count: usize,
    uv_count: usize,
    normal_count: usize,
    line_index: usize,
) -> Result<(usize, Option<usize>, Option<usize>)> {
    let mut components = field.split('/');
    let position = resolve_obj_index(
        components.next().unwrap_or_default(),
        position_count,
        line_index,
    )?;
    let uv = components
        .next()
        .filter(|v| !v.is_empty())
        .map(|v| resolve_obj_index(v, uv_count, line_index))
        .transpose()?;
    let normal = components
        .next()
        .filter(|value| !value.is_empty())
        .map(|value| resolve_obj_index(value, normal_count, line_index))
        .transpose()?;
    Ok((position, uv, normal))
}

fn resolve_obj_index(value: &str, count: usize, line_index: usize) -> Result<usize> {
    let index: i64 = value
        .parse()
        .with_context(|| format!("OBJ index on line {} is invalid", line_index + 1))?;
    let resolved = if index < 0 {
        count as i64 + index
    } else {
        index - 1
    };
    if resolved < 0 || resolved >= count as i64 {
        bail!("OBJ index on line {} is out of range", line_index + 1);
    }
    Ok(resolved as usize)
}

fn load_gltf(path: &Path) -> Result<MeshData> {
    validate_gltf_resources(path)?;
    let (document, buffers, _) = gltf::import(path)
        .with_context(|| format!("failed to import glTF mesh {}", path.display()))?;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    if let Some(scene) = document
        .default_scene()
        .or_else(|| document.scenes().next())
    {
        for node in scene.nodes() {
            append_gltf_node(
                node,
                identity_matrix(),
                &buffers,
                &mut vertices,
                &mut indices,
            )?;
        }
    } else {
        for mesh in document.meshes() {
            append_gltf_mesh(
                mesh,
                identity_matrix(),
                &buffers,
                &mut vertices,
                &mut indices,
            )?;
        }
    }
    Ok(MeshData { vertices, indices })
}

pub(crate) fn validate_gltf_resources(path: &Path) -> Result<()> {
    let gltf = gltf::Gltf::open(path)
        .with_context(|| format!("failed to parse glTF document {}", path.display()))?;
    let root = path
        .parent()
        .context("glTF file has no parent directory")?
        .canonicalize()
        .with_context(|| format!("failed to resolve glTF directory {}", path.display()))?;
    for uri in gltf
        .document
        .buffers()
        .filter_map(|buffer| match buffer.source() {
            gltf::buffer::Source::Uri(uri) => Some(uri),
            gltf::buffer::Source::Bin => None,
        })
        .chain(
            gltf.document
                .images()
                .filter_map(|image| match image.source() {
                    gltf::image::Source::Uri { uri, .. } => Some(uri),
                    gltf::image::Source::View { .. } => None,
                }),
        )
    {
        if uri.starts_with("data:") {
            continue;
        }
        let relative = Path::new(uri);
        if relative.is_absolute() {
            bail!("glTF external resources must use paths relative to the source file");
        }
        let resource = root
            .join(relative)
            .canonicalize()
            .with_context(|| format!("glTF resource `{uri}` does not exist"))?;
        if !resource.starts_with(&root) || !resource.is_file() {
            bail!("glTF resource `{uri}` must remain within the source directory");
        }
    }
    Ok(())
}

fn append_gltf_node(
    node: gltf::Node<'_>,
    parent: [[f32; 4]; 4],
    buffers: &[gltf::buffer::Data],
    vertices: &mut Vec<MeshVertexData>,
    indices: &mut Vec<u32>,
) -> Result<()> {
    let transform = multiply_matrices(parent, node.transform().matrix());
    if let Some(mesh) = node.mesh() {
        append_gltf_mesh(mesh, transform, buffers, vertices, indices)?;
    }
    for child in node.children() {
        append_gltf_node(child, transform, buffers, vertices, indices)?;
    }
    Ok(())
}

fn append_gltf_mesh(
    mesh: gltf::Mesh<'_>,
    transform: [[f32; 4]; 4],
    buffers: &[gltf::buffer::Data],
    vertices: &mut Vec<MeshVertexData>,
    indices: &mut Vec<u32>,
) -> Result<()> {
    for primitive in mesh.primitives() {
        if primitive.mode() != gltf::mesh::Mode::Triangles {
            bail!("glTF mesh must use triangle primitives");
        }
        let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
        let positions = reader
            .read_positions()
            .context("glTF primitive has no vertex positions")?
            .collect::<Vec<_>>();
        let normals = reader
            .read_normals()
            .map(|values| values.collect::<Vec<_>>());
        if normals
            .as_ref()
            .is_some_and(|values| values.len() != positions.len())
        {
            bail!("glTF primitive has a mismatched normal count");
        }
        let uvs = reader
            .read_tex_coords(0)
            .map(|uv| uv.into_f32().collect::<Vec<_>>());
        let colors = reader.read_colors(0).map(|values| {
            values
                .into_rgba_f32()
                .map(|color| [color[0], color[1], color[2]])
                .collect::<Vec<_>>()
        });
        let base = u32::try_from(vertices.len()).context("glTF mesh is too large")?;
        vertices.extend(positions.iter().enumerate().map(|(index, position)| {
            MeshVertexData {
                uv: uvs
                    .as_ref()
                    .and_then(|v| v.get(index))
                    .copied()
                    .unwrap_or([position[0], position[2]]),
                position: transform_position(transform, *position),
                normal: normals.as_ref().map_or([0.0; 3], |values| {
                    transform_normal(transform, values[index])
                }),
                color: colors
                    .as_ref()
                    .and_then(|values| values.get(index))
                    .copied()
                    .unwrap_or([1.0; 3]),
            }
        }));
        let primitive_indices = reader
            .read_indices()
            .map(|values| values.into_u32().collect::<Vec<_>>())
            .unwrap_or_else(|| (0..positions.len() as u32).collect());
        if !primitive_indices.len().is_multiple_of(3) {
            bail!("glTF primitive has an incomplete triangle");
        }
        indices.extend(primitive_indices.into_iter().map(|index| base + index));
    }
    Ok(())
}

pub(crate) fn identity_matrix() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub(crate) fn multiply_matrices(left: [[f32; 4]; 4], right: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    std::array::from_fn(|column| {
        std::array::from_fn(|row| {
            (0..4)
                .map(|inner| left[inner][row] * right[column][inner])
                .sum()
        })
    })
}

pub(crate) fn transform_position(matrix: [[f32; 4]; 4], position: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|row| {
        matrix[0][row] * position[0]
            + matrix[1][row] * position[1]
            + matrix[2][row] * position[2]
            + matrix[3][row]
    })
}

fn transform_normal(matrix: [[f32; 4]; 4], normal: [f32; 3]) -> [f32; 3] {
    let a00 = matrix[0][0];
    let a01 = matrix[1][0];
    let a02 = matrix[2][0];
    let a10 = matrix[0][1];
    let a11 = matrix[1][1];
    let a12 = matrix[2][1];
    let a20 = matrix[0][2];
    let a21 = matrix[1][2];
    let a22 = matrix[2][2];
    let cofactor = [
        [
            a11 * a22 - a12 * a21,
            a12 * a20 - a10 * a22,
            a10 * a21 - a11 * a20,
        ],
        [
            a02 * a21 - a01 * a22,
            a00 * a22 - a02 * a20,
            a01 * a20 - a00 * a21,
        ],
        [
            a01 * a12 - a02 * a11,
            a02 * a10 - a00 * a12,
            a00 * a11 - a01 * a10,
        ],
    ];
    let determinant = a00 * cofactor[0][0] + a01 * cofactor[0][1] + a02 * cofactor[0][2];
    if determinant.abs() <= f32::EPSILON {
        return [0.0, 1.0, 0.0];
    }
    normalize(std::array::from_fn(|row| {
        (cofactor[row][0] * normal[0] + cofactor[row][1] * normal[1] + cofactor[row][2] * normal[2])
            / determinant
    }))
}

fn cube() -> MeshData {
    let positions = [
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
        [-1.0, -1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [1.0, 1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [1.0, 1.0, 1.0],
        [1.0, -1.0, 1.0],
        [-1.0, -1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [-1.0, 1.0, 1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, 1.0, 1.0],
        [1.0, 1.0, 1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, -1.0, 1.0],
        [-1.0, -1.0, 1.0],
    ];
    let normals = [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
    ];
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for face in 0..6 {
        for position in &positions[face * 4..face * 4 + 4] {
            vertices.push(vertex(*position, normals[face]));
        }
        let base = (face * 4) as u32;
        indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
    }
    MeshData { vertices, indices }
}

fn plane() -> MeshData {
    // Enough samples for vertex displacement and waves, even with no imported geometry.
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    const N: u32 = 32;
    for z in 0..=N {
        for x in 0..=N {
            vertices.push(vertex(
                [
                    2.0 * x as f32 / N as f32 - 1.0,
                    0.0,
                    2.0 * z as f32 / N as f32 - 1.0,
                ],
                [0.0, 1.0, 0.0],
            ));
            if x < N && z < N {
                let a = z * (N + 1) + x;
                let b = a + N + 1;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    MeshData { vertices, indices }
}

fn cylinder() -> MeshData {
    let segments = 32_u32;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for index in 0..=segments {
        let angle = std::f32::consts::TAU * index as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        let normal = [cos, 0.0, sin];
        let u = index as f32 / segments as f32;
        for y in [-1., 1.] {
            vertices.push(MeshVertexData {
                uv: [u, 0.5 - y * 0.5],
                ..vertex([cos, y, sin], normal)
            });
        }
    }
    for index in 0..segments {
        let base = index * 2;
        let next = (index + 1) * 2;
        indices.extend_from_slice(&[base, base + 1, next, next, base + 1, next + 1]);
    }
    let top_center = vertices.len() as u32;
    vertices.push(vertex([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]));
    let bottom_center = vertices.len() as u32;
    vertices.push(vertex([0.0, -1.0, 0.0], [0.0, -1.0, 0.0]));
    let top_ring = vertices.len() as u32;
    for index in 0..segments {
        let angle = std::f32::consts::TAU * index as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        vertices.push(vertex([cos, 1.0, sin], [0.0, 1.0, 0.0]));
    }
    let bottom_ring = vertices.len() as u32;
    for index in 0..segments {
        let angle = std::f32::consts::TAU * index as f32 / segments as f32;
        let (sin, cos) = angle.sin_cos();
        vertices.push(vertex([cos, -1.0, sin], [0.0, -1.0, 0.0]));
    }
    for index in 0..segments {
        let next = (index + 1) % segments;
        indices.extend_from_slice(&[
            top_center,
            top_ring + next,
            top_ring + index,
            bottom_center,
            bottom_ring + index,
            bottom_ring + next,
        ]);
    }
    MeshData { vertices, indices }
}

fn sphere() -> MeshData {
    let (rings, segments) = (16_u32, 32_u32);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for ring in 0..=rings {
        let latitude =
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * ring as f32 / rings as f32;
        for segment in 0..=segments {
            let longitude = std::f32::consts::TAU * segment as f32 / segments as f32;
            let position = [
                latitude.cos() * longitude.cos(),
                latitude.sin(),
                latitude.cos() * longitude.sin(),
            ];
            vertices.push(MeshVertexData {
                uv: [
                    segment as f32 / segments as f32,
                    1.0 - ring as f32 / rings as f32,
                ],
                ..vertex(position, normalize(position))
            });
        }
    }
    for ring in 0..rings {
        for segment in 0..segments {
            let a = ring * (segments + 1) + segment;
            let b = a + segments + 1;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    MeshData { vertices, indices }
}

fn torus() -> MeshData {
    let (major_segments, minor_segments, radius) = (32_u32, 12_u32, 0.35_f32);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for major in 0..=major_segments {
        let u = std::f32::consts::TAU * major as f32 / major_segments as f32;
        for minor in 0..=minor_segments {
            let v = std::f32::consts::TAU * minor as f32 / minor_segments as f32;
            let radial = 1.0 + radius * v.cos();
            let position = [radial * u.cos(), radius * v.sin(), radial * u.sin()];
            let normal = normalize([v.cos() * u.cos(), v.sin(), v.cos() * u.sin()]);
            vertices.push(MeshVertexData {
                uv: [
                    major as f32 / major_segments as f32,
                    minor as f32 / minor_segments as f32,
                ],
                ..vertex(position, normal)
            });
        }
    }
    for major in 0..major_segments {
        for minor in 0..minor_segments {
            let a = major * (minor_segments + 1) + minor;
            let b = a + minor_segments + 1;
            indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    MeshData { vertices, indices }
}

fn planar_uv([x, y, z]: [f32; 3], n: [f32; 3]) -> [f32; 2] {
    let a = n.map(f32::abs);
    let [u, v] = if a[1] >= a[0].max(a[2]) {
        [x, z]
    } else if a[0] > a[2] {
        [z, y]
    } else {
        [x, y]
    };
    [u * 0.5 + 0.5, 0.5 - v * 0.5]
}
fn vertex(position: [f32; 3], normal: [f32; 3]) -> MeshVertexData {
    MeshVertexData {
        position,
        uv: planar_uv(position, normal),
        normal,
        color: [1.0; 3],
    }
}

fn subtract(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| left[axis] - right[axis])
}

fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn normalize(vector: [f32; 3]) -> [f32; 3] {
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if length <= f32::EPSILON {
        [0.0, 1.0, 0.0]
    } else {
        vector.map(|component| component / length)
    }
}

#[test]
fn resolution_drives_shared_edge_refinement() {
    let source = plane();
    assert!(source.refined(64).is_none());
    let mid = source.refined(128).unwrap();
    let fine = source.refined(2048).unwrap();
    assert_eq!(mid.vertices.len(), 65 * 65);
    assert_eq!(fine.indices.len(), 131072 * 3);
    assert_eq!(fine.vertices.len(), 257 * 257);
    fine.validate().unwrap();
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitive_meshes_are_valid_triangle_geometry() -> Result<()> {
        for primitive in ["cube", "torus", "cylinder", "sphere", "plane"] {
            let mesh = primitive_geometry(primitive)?;
            mesh.validate()?;
            assert!(!mesh.vertices.is_empty());
            assert!(mesh.indices.len().is_multiple_of(3));
        }
        Ok(())
    }

    #[test]
    fn obj_preserves_uv_seams_and_flips_v() -> Result<()> {
        let path = std::env::temp_dir().join(format!("aghari-uv-{}.obj", std::process::id()));
        std::fs::write(
            &path,
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0.25\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\nf 1/2 2/2 3/3\n",
        )?;
        let mesh = load_mesh(&path)?;
        std::fs::remove_file(path)?;
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.vertices[0].uv, [0., 0.75]);
        assert_eq!(mesh.vertices[3].uv, [1., 1.]);
        Ok(())
    }

    #[test]
    fn obj_loader_triangulates_faces_and_recalculates_normals() -> Result<()> {
        let path =
            std::env::temp_dir().join(format!("aghari-engine-geometry-{}.obj", std::process::id()));
        std::fs::write(&path, "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n")?;
        let result = load_mesh(&path);
        let _ = std::fs::remove_file(path);
        let mesh = result?;
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.indices, [0, 1, 2, 0, 2, 3]);
        assert!(mesh.vertices.iter().all(|vertex| vertex.normal[2] > 0.99));
        Ok(())
    }

    #[test]
    fn gltf_loader_reads_external_position_and_index_buffers() -> Result<()> {
        let directory =
            std::env::temp_dir().join(format!("aghari-engine-gltf-{}", std::process::id()));
        std::fs::create_dir_all(&directory)?;
        let mut bytes = Vec::new();
        for value in [0.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for index in [0_u16, 1, 2] {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        std::fs::write(directory.join("mesh.bin"), bytes)?;
        std::fs::write(
            directory.join("mesh.gltf"),
            r#"{
              "asset":{"version":"2.0"},
              "buffers":[{"uri":"mesh.bin","byteLength":42}],
              "bufferViews":[
                {"buffer":0,"byteOffset":0,"byteLength":36,"target":34962},
                {"buffer":0,"byteOffset":36,"byteLength":6,"target":34963}
              ],
              "accessors":[
                {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
                {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}
              ],
              "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
              "nodes":[{"mesh":0,"translation":[2,0,0]}],
              "scenes":[{"nodes":[0]}],
              "scene":0
            }"#,
        )?;
        let result = load_mesh(&directory.join("mesh.gltf"));
        let _ = std::fs::remove_dir_all(&directory);
        let mesh = result?;
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.indices, [0, 1, 2]);
        assert_eq!(mesh.vertices[0].position, [2.0, 0.0, 0.0]);
        Ok(())
    }
}
