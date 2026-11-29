# Six-way lit smoke

The `six_way` look draws smoke (or any volume: dust, steam, clouds) from **two lightmaps** and
lights it with the scene's own lights, from wherever they are. A light moving around the smoke
brightens the side that faces it and leaves the far side dark; a light behind it makes the
edges glow. This is the technique Unity's VFX Graph and Unreal use for their best realtime
smoke ("six-way lighting"); spec SFX-132..SFX-135.

## The two textures

Each texel stores how bright the smoke there is when lit from six directions, as the camera sees
it:

| Image | Red | Green | Blue | Alpha |
|---|---|---|---|---|
| `texture` (the "positive" map) | lit from the **right** | lit from the **top** | lit from the **back** (behind the smoke) | the smoke's opacity |
| `texture2` (the "negative" map) | lit from the **left** | lit from the **bottom** | lit from the **front** (the camera's side) | glow mask (fire inside the smoke) |

Both may be flipbook atlases: the look plays them exactly like `sprite` (`columns`, `rows`,
`frames`, `fps`, `cycles`, `random_start`, `blend`). `emissive` (default 1) scales the glow mask,
which adds the particle's colour by itself (tint it with the colour curve, a `palette` or a
`blackbody` for fire).

```ron
(
    name: "smoke",
    appearance: (
        look: "six_way",
        params: { "columns": 8.0, "rows": 8.0 },
        facing: Camera,
        blend: Premultiplied,
        texture: "textures/smoke_pos.png",
        texture2: "textures/smoke_neg.png",
    ),
    // …
)
```

Leave `lit` at 0 on a `six_way` emitter: the look already lights itself, `lit` would light it a
second time. The particle's colour multiplies the result, so grey or tinted smoke is a colour
curve away. It needs lights in the scene; with none (and no ambient or environment light) it is
black, apart from its glow.

Cost: each pixel evaluates Bevy's lighting seven times (six directions plus the ambient), so use
it for a few large particles, not for thousands of sparks.

## Route 1: bake your own with the editor (no outside tools)

```sh
simple_effects_editor bake smoke.effect.ron smoke_pos.png --six-way smoke_neg.png \
    --frames 64 --tile 128 --duration 4 --camera 0,0,6
```

This plays any effect file offscreen and, for each frame, renders it once unlit (for the
opacity) and six times lit by one white light from each side of the camera, with every emitter
lit as soft balls (`lit` 1, `rounded` 1). It needs no outside files and is deterministic (the
same file and options write the same bytes), so the result can live next to the effect in git.

What to expect: our particles are camera-facing quads lit as balls, without self-shadowing, so a
bake reads as soft, puffy smoke. Good for stylised smoke, dust and distant plumes; a
fluid-simulated volume looks deeper.

Tips:

- Bake an effect that looks like a cloud of many medium, alpha-blended, white `soft_glow` or
  `wisp` particles; colour comes later, from the `six_way` emitter's colour.
- Light near the rim of each ball saturates to 1 when lit from the side; keep particles dense
  enough that they overlap.
- `--warmup` skips the effect's start; `--duration` and `--frames` set the flipbook's length.

## Route 2: fancy smoke from EmberGen (or another volume tool)

For film-quality smoke and explosions, simulate the volume in a fluid tool and export six-way
maps. [EmberGen](https://jangafx.com/software/embergen/) (JangaFX) renders them directly: in
its **Render** node pick the **six point** lighting output, then export the image sequence as
flipbook atlases. Other routes that produce the same maps: Houdini's six-way render setups and
Unity's six-way Blender exporter, both mentioned in Unity's
[six-way lighting article](https://unity.com/blog/engine-platform/realistic-smoke-with-6-way-lighting-in-vfx-graph).

Checklist:

1. **Channel layout.** Our look reads the layout in the table above: right / top / back + alpha
   in the first image, left / bottom / front + glow in the second (as Unity's VFX Graph names
   them, "positive" and "negative" axes). Tools pack the six directions differently (some
   write right / left / top in one image and bottom / back / front in the other). Check your
   export with the tool's own preview of each channel; if the layout differs, swizzle the
   channels in an image editor or a small script before using the files. A quick test: light
   the smoke from the right in the editor; if the left side lights up, red and the second map's
   red are swapped.
2. **Back and front.** "Back" means light from behind the smoke (shining toward the camera);
   "front" light from the camera's side.
3. **Colour space.** Bevy loads PNGs as sRGB colour by default, and our own bake writes its
   maps for that. If your tool says its lightmaps are linear data, load them with
   `ImageLoaderSettings { is_srgb: false, .. }` and hand them to the effect through
   `EffectTextures` (paths there win over the asset server's own load).
4. **Atlas layout.** Frames left to right, top to bottom, as `sprite`'s flipbooks; set `columns`
   and `rows` to the export's grid.
5. **Licensing.** Keep third-party or purchased textures out of this repository: put them under
   `local/` (ignored by git) or in your own game's assets. Effects in this repository ship only
   with textures we bake ourselves.

## How the light is computed

For each pixel the shader takes the quad's axes (the camera's right and up turned by the
particle's rotation, and toward the camera) and asks Bevy's PBR lighting how much direct light
reaches a surface facing each of the six directions, then weights each by its map value:
`light = Σ mapᵢ · directᵢ + mean(map) · ambient`. The result times the particle's colour, plus
the glow, is the pixel's colour; the first map's alpha its opacity. The arithmetic is the core's
`look::six_way_light` and `look::six_way_color`, tested without a GPU; the GPU tests check that
each channel lights only from its own side.
