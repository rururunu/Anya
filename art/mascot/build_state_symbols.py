"""Build Anya's twelve solid status symbols with Blender 5.

Run: blender -b --python art/mascot/build_state_symbols.py
The editable file opens as a gallery. The GLB has twelve independently selectable
roots at the origin. The front is Blender -Y (glTF +Z) and every symbol fits in 1 unit.
"""

from math import cos, pi, radians, sin
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


HERE = Path(__file__).resolve().parent
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.preferences.filepaths.save_version = 0
scene = bpy.context.scene
roots = []


def linear(value):
    value = value / 255
    return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4


def color(hex_value):
    return tuple(linear(int(hex_value[i:i + 2], 16)) for i in (0, 2, 4))


def finish(name, hex_value, roughness=0.39, metal=0, alpha=1):
    mat = bpy.data.materials.new(name)
    shade = (*color(hex_value), alpha)
    mat.diffuse_color = shade
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = shade
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Alpha"].default_value = alpha
    return mat


graphite = finish("Warm graphite enamel", "646663", metal=0.12)
pewter = finish("Pewter grey", "999B96", metal=0.14)
paper = finish("Ivory paper", "FAF2DF", 0.73)
paper_edge = finish("Paper edges", "D7BFA1", 0.76)
leather = finish("Saddle leather", "9A7052", 0.61)
ink = finish("Printed ink", "7B7264", 0.85)
green = finish("Jade green enamel", "43BD60", 0.28)
red = finish("Vermilion enamel", "DF403C", 0.29)
porcelain = finish("White porcelain", "F4F2EC", 0.32)
gold = finish("Golden sand", "E4B775", 0.63)
glass = finish("Handblown glass", "CFE0DE", 0.16, alpha=0.27)
metal = finish("Brushed steel", "A4A9AE", 0.32, 0.42)
dark_metal = finish("Dark steel", "717C83", 0.34, 0.43)
blue = finish("Cobalt grip", "477ACB", 0.38)
yellow = finish("Pencil lacquer", "EDB04E", 0.42)
pink = finish("Pink eraser", "D98286", 0.68)
rainbow = finish("Pastel coloured clay", "FFFFFF", 0.43)
tint = rainbow.node_tree.nodes.new("ShaderNodeVertexColor")
tint.layer_name = "Bubble colour"
rainbow.node_tree.links.new(tint.outputs["Color"], rainbow.node_tree.nodes.get("Principled BSDF").inputs["Base Color"])
question_ink = finish("Mulberry lettering", "756880", 0.40)


def symbol(name):
    root = bpy.data.objects.new("Symbol_" + name, None)
    root.empty_display_type = "PLAIN_AXES"
    root.empty_display_size = 0.12
    bpy.context.collection.objects.link(root)
    roots.append(root)


def component(obj, name, material):
    obj.name = name
    obj.data.name = name
    obj.data.materials.append(material)
    obj.parent = roots[-1]
    return obj


def mesh(name, vertices, faces, mat):
    data = bpy.data.meshes.new(name)
    data.from_pydata(vertices, [], faces)
    data.update()
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    return component(obj, name, mat)


def bevel(obj, width, segments=3):
    if width:
        mod = obj.modifiers.new("Soft machined edges", "BEVEL")
        mod.width = width
        mod.segments = segments
        normal = obj.modifiers.new("Weighted surface normals", "WEIGHTED_NORMAL")
        normal.keep_sharp = True
    return obj


def prism(name, outline, depth, mat, y=0, rounding=0.024):
    # Positive outline winding in XZ points towards the viewer.
    area = sum(x * z2 - x2 * z for (x, z), (x2, z2) in zip(outline, outline[1:] + outline[:1]))
    if area < 0:
        outline = list(reversed(outline))
    n = len(outline)
    vertices = [(x, y + side * depth / 2, z) for side in (-1, 1) for x, z in outline]
    faces = [tuple(range(n)), tuple(reversed(range(n, n * 2)))]
    faces += [(j, i, n + i, n + j) for i in range(n) for j in [(i + 1) % n]]
    return bevel(mesh(name, vertices, faces, mat), rounding)


def rect(name, x, z, w, h, depth, mat, y=0, radius=0.02):
    return prism(name, [(x-w/2,z-h/2),(x+w/2,z-h/2),(x+w/2,z+h/2),(x-w/2,z+h/2)],
                 depth, mat, y, radius)


def ellipsoid(name, x, y, z, radii, mat):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=14, location=(x, y, z))
    obj = component(bpy.context.object, name, mat)
    obj.data.transform(Matrix.Diagonal((*radii, 1)))
    for face in obj.data.polygons:
        face.use_smooth = True
    return obj


def rod(name, a, b, r1, r2, mat, sides=20):
    a, b = Vector(a), Vector(b)
    bpy.ops.mesh.primitive_cone_add(vertices=sides, radius1=r1, radius2=r2, depth=(b - a).length,
                                    location=(a + b) / 2)
    obj = component(bpy.context.object, name, mat)
    obj.rotation_euler = (b - a).to_track_quat("Z", "Y").to_euler()
    for face in obj.data.polygons:
        face.use_smooth = len(face.vertices) == 4
    return obj


def stroke(name, points, radius, mat):
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions = "3D"
    curve.resolution_u = 5
    curve.bevel_depth = radius
    curve.bevel_resolution = 3
    curve.use_fill_caps = True
    spline = curve.splines.new("BEZIER")
    spline.bezier_points.add(len(points) - 1)
    for point, location in zip(spline.bezier_points, points):
        point.co = location
        point.handle_left_type = point.handle_right_type = "AUTO"
    obj = bpy.data.objects.new(name, curve)
    bpy.context.collection.objects.link(obj)
    return component(obj, name, mat)


def lettering(name, letter, x, z, size, mat):
    data = bpy.data.curves.new(name, "FONT")
    data.body = letter
    data.align_x = "CENTER"
    data.align_y = "CENTER"
    data.size = size
    data.extrude = size * 0.06
    data.bevel_depth = size * 0.013
    data.bevel_resolution = 3
    data.resolution_u = 5
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.rotation_euler.x = pi / 2
    obj.location = (x, 0, z)
    return component(obj, name, mat)


def lathe(name, profile, mat):
    n = 32
    verts = [(r*cos(2*pi*i/n), r*sin(2*pi*i/n), z) for z,r in profile for i in range(n)]
    faces = [tuple(reversed(range(n))), tuple(range(len(verts)-n,len(verts)))]
    for j in range(len(profile)-1):
        for i in range(n):
            a = j*n + i
            b = j*n + (i+1)%n
            faces.append((a,b,b+n,a+n))
    obj = mesh(name, verts, faces, mat)
    for face in list(obj.data.polygons)[2:]:
        face.use_smooth = True
    return obj


def bubble(mat):
    body = ellipsoid("Rounded bubble", 0, 0, 0.04, (0.49,0.23,0.43), mat)
    tail = prism("Speech tail", [(-0.38,-0.16),(-0.44,-0.43),(-0.10,-0.30)], 0.12, mat, 0, 0.042)
    return body, tail


symbol("idle")
for index,(x,z,size) in enumerate([(-0.32,-0.25,0.34),(-0.04,-0.02,0.49),(0.28,0.23,0.65)]):
    lettering("Sleep letter " + str(index+1), "Z", x, z, size, pewter)

symbol("watching")
bracket = [(-0.45,-0.49),(-0.25,-0.49),(-0.25,-0.39),(-0.34,-0.39),
           (-0.34,0.39),(-0.25,0.39),(-0.25,0.49),(-0.45,0.49)]
prism("Left bracket", bracket, 0.14, graphite)
prism("Right bracket", [(-x,z) for x,z in bracket], 0.14, graphite)
ibeam = [(-0.14,-0.35),(0.14,-0.35),(0.14,-0.26),(0.06,-0.26),(0.06,0.26),
         (0.14,0.26),(0.14,0.35),(-0.14,0.35),(-0.14,0.26),(-0.06,0.26),
         (-0.06,-0.26),(-0.14,-0.26)]
prism("Text caret", ibeam, 0.15, graphite)

symbol("thinking")
for part in bubble(rainbow):
    attribute = part.data.color_attributes.new(name="Bubble colour", type="BYTE_COLOR", domain="POINT")
    for index,v in enumerate(part.data.vertices):
        p = v.co + part.location
        # Four pastel quadrants blend continuously across the sculpted porcelain.
        u = min(1,max(0,p.x+0.5))
        vheight = min(1,max(0,p.z+0.5))
        lower = [a*(1-u)+b*u for a,b in zip(color("BF90CD"),color("E8BEB5"))]
        upper = [a*(1-u)+b*u for a,b in zip(color("FFB5BD"),color("7AD7CC"))]
        attribute.data[index].color = (*[a*(1-vheight)+b*vheight for a,b in zip(lower,upper)],1)
stroke("Raised question", [(-0.145,-0.205,0.145),(-0.10,-0.224,0.245),(0.03,-0.225,0.267),
                           (0.13,-0.224,0.19),(0.11,-0.242,0.094),(0.005,-0.254,0.001),
                           (-0.006,-0.251,-0.051)],0.042,question_ink)
ellipsoid("Question point",-0.006,-0.24,-0.157,(0.049,0.037,0.049),question_ink)

symbol("waiting")
lathe("Lower walnut base",[(-0.49,0.25),(-0.475,0.29),(-0.435,0.30),(-0.40,0.26),(-0.387,0.23)],leather)
lathe("Upper walnut cap",[(0.387,0.23),(0.40,0.27),(0.442,0.30),(0.479,0.29),(0.49,0.25)],leather)
lathe("Blown glass vessel",[(-0.389,0.226),(-0.32,0.235),(-0.24,0.203),(-0.14,0.129),
                            (-0.038,0.036),(0,0.025),(0.038,0.036),(0.14,0.129),(0.24,0.203),
                            (0.32,0.235),(0.389,0.226)],glass)
lathe("Upper sand reservoir",[(0.025,0.015),(0.10,0.08),(0.22,0.174),(0.25,0.194)],gold)
lathe("Lower sand mound",[(-0.386,0.218),(-0.33,0.219),(-0.299,0.195),(-0.16,0.008)],gold)
rod("Sand stream",(0,0,-0.18),(0,0,0.06),0.012,0.013,gold)

symbol("talking")
bubble(porcelain)
for i,x in enumerate((-0.21,0,0.21)):
    ellipsoid("Spoken dot " + str(i+1),x,-0.235+abs(x)*0.12,0.045,(0.058,0.035,0.063),pewter)

symbol("done")
check=[(-0.51,-0.03),(-0.36,0.12),(-0.16,-0.065),(0.35,0.48),(0.51,0.34),(-0.15,-0.39)]
prism("Check mark",check,0.18,green,rounding=0.063)

symbol("editing")
rect("Binder board",0,-0.018,0.74,0.93,0.109,leather,radius=0.038)
rect("Note paper",0,-0.025,0.63,0.82,0.035,paper,-0.068,radius=0.014)
rect("Steel paperclip",0,0.365,0.29,0.109,0.058,metal,-0.105,radius=0.024)
rect("Paperclip thumb",0,0.403,0.13,0.09,0.075,dark_metal,-0.103,radius=0.025)
a,b=Vector((-0.13,-0.11,-0.28)),Vector((0.39,-0.11,0.33))
d=(b-a).normalized()
rod("Sharpened graphite",a,a+d*0.065,0.005,0.031,graphite,8)
rod("Pencil cedar",a+d*0.065,a+d*0.172,0.031,0.064,paper_edge,8)
rod("Hexagonal pencil",a+d*0.172,b,0.064,0.064,yellow,6)
rod("Ferrule",b,b+d*0.05,0.066,0.066,metal)
rod("Eraser",b+d*0.05,b+d*0.12,0.064,0.06,pink)

symbol("executing")
prism("Play button",[(-0.38,-0.5),(0.5,0),(-0.38,0.5)],0.21,green,rounding=0.09)

symbol("reading")
# Three-dimensional page blocks dip into the spine. The cream tops and tan fore-edges
# are solid ribbons, and the four curved print rules stand slightly above the paper.
for direction in (-1,1):
    side="Left" if direction==-1 else "Right"
    for layer,mat in enumerate((leather,paper_edge,paper)):
        extent=(0.50,0.474,0.46)[layer]
        h=(0.364,0.35,0.335)[layer]
        corners=[]
        n=12
        for i in range(n+1):
            u=i/n
            x=direction*extent*u
            arch=sin(u*pi)*0.044+0.105*u
            y=-0.025-layer*0.045 - sin(u*pi)*0.075
            corners.extend([(x,y,-h+arch),(x,y,h+arch),(x,y+0.044,-h+arch),(x,y+0.044,h+arch)])
        faces=[]
        for i in range(n):
            j=4*i
            faces.extend([(j,j+4,j+5,j+1),(j+2,j+3,j+7,j+6),(j,j+2,j+6,j+4),
                          (j+1,j+5,j+7,j+3)])
        faces.extend([(0,1,3,2),(4*n,4*n+2,4*n+3,4*n+1)])
        if direction==-1:
            faces=[tuple(reversed(f)) for f in faces]
        obj=mesh(side+" "+("book cover","page block","open page")[layer],corners,faces,mat)
        bevel(obj,0.009,2)
    for i in range(4):
        points=[]
        for u in (0.18,0.48,0.79):
            points.append((direction*0.46*u,-0.121-sin(u*pi)*0.075,
                           0.195-i*0.123+sin(u*pi)*0.044+0.105*u))
        stroke(side+" text line "+str(i+1),points,0.0105,ink)

symbol("generic")
def tilted(outline, angle):
    return [(x*cos(angle)+z*sin(angle),-x*sin(angle)+z*cos(angle)) for x,z in outline]

# Each open jaw has two real tines and a recessed throat.
wrench=[(-0.072,-0.50),(-0.096,-0.44),(-0.070,0.20),(-0.179,0.29),(-0.197,0.39),
        (-0.139,0.51),(-0.072,0.535),(-0.082,0.397),(0.002,0.335),(0.083,0.399),
        (0.080,0.54),(0.151,0.503),(0.202,0.391),(0.177,0.284),(0.072,0.197),
        (0.095,-0.438),(0.069,-0.50)]
prism("Chrome open-ended wrench",tilted(wrench,radians(-43)),0.10,metal,0.045,0.027)
prism("Carbon steel spanner",tilted(wrench,radians(43)),0.11,dark_metal,-0.058,0.027)
grip=[(-0.096,-0.49),(-0.113,-0.425),(-0.094,-0.052),(0.091,-0.052),(0.109,-0.425),
      (0.078,-0.49)]
prism("Blue rubber handle",tilted(grip,radians(43)),0.14,blue,-0.058,0.034)

symbol("error")
prism("Exclamation stem",[(-0.071,-0.133),(-0.117,0.375),(-0.085,0.47),(0.085,0.47),
                          (0.117,0.375),(0.071,-0.133)],0.16,red,rounding=0.064)
ellipsoid("Exclamation stop",0,-0.005,-0.327,(0.106,0.09,0.109),red)

symbol("cancelled")
cross=[(-0.445,0.285),(-0.285,0.445),(0,0.155),(0.285,0.445),(0.445,0.285),(0.155,0),
       (0.445,-0.285),(0.285,-0.445),(0,-0.155),(-0.285,-0.445),(-0.445,-0.285),(-0.155,0)]
prism("Cancel cross",cross,0.185,red,rounding=0.059)


def normalize(root):
    bpy.context.view_layer.update()
    deps=bpy.context.evaluated_depsgraph_get()
    points=[]
    for child in root.children:
        obj=child.evaluated_get(deps)
        geometry=obj.to_mesh()
        points.extend(obj.matrix_world @ vertex.co for vertex in geometry.vertices)
        obj.to_mesh_clear()
    lo,hi=[Vector([f(p[i] for p in points) for i in range(3)]) for f in (min,max)]
    centre=(lo+hi)/2
    scale=1/max(hi.x-lo.x,hi.z-lo.z)
    for child in root.children:
        child.location=(child.location-centre)*scale
        child.scale*=scale


for i,root in enumerate(roots):
    normalize(root)
    root.location=(((i%6)-2.5)*1.42,0,(0.5-i//6)*1.45)

bpy.ops.object.select_all(action="DESELECT")
for area in bpy.context.screen.areas:
    if area.type=="VIEW_3D":
        space=area.spaces.active
        space.region_3d.view_rotation=Vector((0,1,0)).to_track_quat("-Z","Y")
        space.region_3d.view_distance=8.1
        space.region_3d.view_perspective="ORTHO"
        space.shading.color_type="MATERIAL"
        space.overlay.show_floor=False
        space.overlay.show_axis_x=False
        space.overlay.show_axis_y=False
        space.overlay.show_extras=False

bpy.ops.wm.save_as_mainfile(filepath=str(HERE/"state-symbols.blend"),compress=True)
# The saved Blender file keeps all the source components, layers and modifiers.
for root in roots:
    root.location=(0,0,0)
    bpy.ops.object.select_all(action="DESELECT")
    children=list(root.children)
    for part in children:
        part.select_set(True)
    bpy.context.view_layer.objects.active=children[0]
    bpy.ops.object.convert(target="MESH")
    if len(children)>1:
        bpy.ops.object.join()
    bpy.context.object.name=root.name.removeprefix("Symbol_")+" mesh"

bpy.ops.export_scene.gltf(filepath=str(HERE.parents[1]/"public"/"mascot"/"state-symbols.glb"),
                          export_format="GLB",export_texcoords=False,export_tangents=False,
                          export_animations=False,export_cameras=False,export_lights=False,
                          export_yup=True,export_materials="EXPORT",export_vertex_color="MATERIAL")
