#!/usr/bin/env bash
# The site's pictures, clips and data (spec docs/spec.md SFX-203, SFX-252), rendered by the
# editor offscreen (needs a GPU):
#
#   site/gallery/<name>.webp   a still of each preset, 960 x 540, lossless WebP
#   site/thumbs/<name>.webp    the still at 480 x 270 as a lossy WebP, for the front page
#   site/clips/<name>.mp4      a looping clip of each featured preset (H.264, 960 x 540, 30 fps)
#   site/clips/<name>.webp     the same clip as an animated WebP (640 x 360), for the README
#   site/presets.json          each preset's description, duration, controls and cost, as the
#                              editor's control server reports them (its `effects`, `get`,
#                              `quick` and `status` replies): the library's own reading of
#                              the effect files, no parsing here
#
# and then the pages from that file (scripts/gallery-page.py). GitHub's runners have no GPU,
# so all of it is committed; run this (`just gallery`) after changing a preset.
#
#   scripts/gallery.sh            every preset
#   scripts/gallery.sh campfire   only these (the others' pictures and data stay)
#   scripts/gallery.sh --thumbs   every thumbnail again from its still (no GPU, no editor)
#
# Everything is made in a work directory and moved into site/ together at the end, so a run
# that fails leaves site/ as it was.
set -euo pipefail
cd "$(dirname "$0")/.."

out=site/gallery
thumbs=site/thumbs
clips=site/clips
presets=crates/bevy_simple_effects/assets/effects

# What is asked for, looked at before anything is built: `--thumbs` alone, or presets' names
# (none: every preset).
only_thumbs=
names=()
for arg in "$@"; do
    case "$arg" in
        --thumbs) only_thumbs=1 ;;
        -*) echo "gallery: an unknown flag $arg (--thumbs, or presets' names)" >&2; exit 2 ;;
        *)
            [ -f "$presets/$arg.effect.ron" ] ||
                { echo "gallery: no preset $arg in $presets" >&2; exit 2; }
            names+=("$arg")
            ;;
    esac
done
if [ -n "$only_thumbs" ] && [ ${#names[@]} -gt 0 ]; then
    echo "gallery: --thumbs makes every thumbnail and takes no names" >&2
    exit 2
fi
if [ ${#names[@]} -eq 0 ]; then
    for f in "$presets"/*.effect.ron; do
        n=$(basename "$f")
        names+=("${n%.effect.ron}")
    done
fi
encoders=$(ffmpeg -hide_banner -encoders 2>/dev/null)
for encoder in libwebp libwebp_anim libx264; do
    grep -q " $encoder " <<<"$encoders" ||
        { echo "gallery: this ffmpeg has no $encoder (devenv's has)" >&2; exit 1; }
done

# The work directory; in it `site/`, what this run makes for the folder of that name.
work=$(mktemp -d)
stage=$work/site
mkdir -p "$work/data" "$stage/gallery" "$stage/thumbs" "$stage/clips"
trap 'rm -rf "$work"' EXIT

# A still (a screenshot, a name): the screenshot's pixels exactly (lossless WebP). The
# pictures are dark gradients that the renderer dithers; a lossy WebP of any quality drops
# the dither and shows bands.
still() {
    ffmpeg -hide_banner -loglevel error -y -i "$1" -c:v libwebp -lossless 1 \
        -compression_level 6 -quality 100 -pix_fmt bgra "$stage/gallery/$2.webp"
}
# A still's thumbnail for the front page's card (a still, a name): half its size, lossy (at
# a card's size the bands do not show at this quality; at 80 the wall behind `campfire`
# shows blocks).
thumb() {
    ffmpeg -hide_banner -loglevel error -y -i "$1" -vf scale=480:270:flags=lanczos \
        -c:v libwebp -lossless 0 -quality 95 -compression_level 6 -pix_fmt yuv420p \
        "$stage/thumbs/$2.webp"
}
# What the run made, moved into site/ in one go: the stills, thumbnails and clips, and the
# data file when there is one.
publish() {
    local dir f n=0
    mkdir -p "$out" "$thumbs" "$clips"
    for dir in gallery thumbs clips; do
        for f in "$stage/$dir"/*; do
            [ -e "$f" ] || continue
            mv "$f" "site/$dir/"
            n=$((n + 1))
        done
    done
    [ ! -f "$stage/presets.json" ] || mv "$stage/presets.json" site/presets.json
    echo "site/: $n pictures and clips moved in"
}
if [ -n "$only_thumbs" ]; then
    for f in "$out"/*.webp; do
        thumb "$f" "$(basename "$f" .webp)"
    done
    publish
    exit 0
fi

cargo build -p simple_effects_editor
bin=target/debug/simple_effects_editor

# The presets with a clip (the front page's three), and each clip: `loop` (a running effect:
# COUNT frames from START seconds after the effect's start, the last FADE of them faded into
# the FADE frames before START, so the last frame leads into the first; START is the still's
# moment, so the poster shows the first frame) or `once` (a one-shot from its start: COUNT
# frames, the last FADE of them faded into the empty scene, which is then held for FADE
# frames before the clip starts again). 30 frames a second: every second step of the
# editor's fixed 1/60 s (offscreen its clock is manual, and a seek plays the effect again from
# its definition and seed, so the same command gives the same frames; now and then the GPU
# rounds one pixel of a frame one step differently).
#   campfire          from 8 s: its smoke lives up to 7.5 s, so the column is full; 6 s
#   wind_gust_debris  it starts prewarmed; one gust, 5 s
#   vacuum_explosion  3 s: the flash, the ring, the gas and the debris flying off; the last
#                     specks (they live up to 4.5 s) fade out with the clip's last half second
clip_fps=30
clip_fade=15
# H.264's constant rate factor and the animated WebP's quality: below these the dark smoke
# and the gradients behind the effects show blocks (WebP at 95) or lose their fine grain.
mp4_crf=12
webp_quality=97
clip() {
    case "$1" in
        campfire)         echo "loop 8   180" ;;
        vacuum_explosion) echo "once 0   90" ;;
        wind_gust_debris) echo "loop 1.4 150" ;;
    esac
}

# Per preset: the moment (seconds after its start), the camera's place and target, how the
# node moves (`still` or `line`, for trails) and the exposure (EV100; 12 keeps the matte scene
# dark behind glowing effects, lit smoke takes more light). The editor points an effect's -Z
# along the world's -X. A preset not listed takes the defaults.
# Changes for the picture only, never saved: an effect whose origin is an item in the air is
# lifted off the point scene's floor (`water_spray`: its nozzle a unit up, its ground on the
# floor); the electric effects' ends are points in the air (the coil's three unseen stems run from
# 1.2 below its origin to 1.2 above). The sci-fi pack (EP15) is made for space: `warp_tunnel` is
# lifted 10 units and moved 8 from the wall and seen from its origin, down the tunnel;
# `vacuum_explosion` is lifted 6; `tractor_beam`'s projector is lifted 1.5 and its far end is
# target 0, up to the right, with the scene's lamp off (its bulb would hang over the beam); `shield_hit` is lifted 1.6, the shield's centre with it;
# `cloak_shimmer` bends the picture behind it and shows nothing over a plain wall, so its
# picture is taken in the metal scene, in front of the sphere. The status effects pack (EP10)
# sits on a character: its six pictures have a stand-in body, one grey ellipsoid 1.8 units
# tall and 0.7 across (a mesh particle, an emitter added for the picture). The ambience pack
# (EP11) glows in the dark: its pictures but the lit steam's are taken with the scene's lamp
# off; `torch_candle`'s origin is a torch's head, so it is lifted 1.4 units onto a stand-in
# stick (one dark box, a mesh particle, an emitter added for the picture) and moved to 0.4
# units in front of the scene's wall, which its light then shows (the effect's +X: the editor
# turns an effect a quarter turn).
# The movement and hits pack (EP12): `dash_blink`'s and `crit_hit`'s origins are a body's
# middle, so they are lifted a unit (the dash's arrival, its bands' ends and the centre its
# motes gather to with it); the dash runs along the effect's +Z, the world's +X.
# The disc weapons pack (EP18): `disc_projectile` and `disc_split` are in the air, so they are
# lifted a unit; the disc flies on the line with its trail three times as long (the editor's
# node is far slower than a thrown disc), followed as `magic_projectile` is; the ricochet's fan
# and the grinder's spray run along the effect's +Z, the world's +X, seen from the side;
# `orbit_discs` (SE24) circles the status effects' stand-in body.
# The elements pack (EP19): `fire_line` burns along the effect's +Z, the world's +X, seen from
# the front; `void_singularity` happens in the air, so it is lifted 3.4 units (its fields'
# centres and its light with it); the lit `toxic_cloud` and `steam_screen` take more light.
# The arena pack (EP20): `area_telegraph` is shown at a countdown's progress of 0.6 (its
# intensity; every other preset at 1) with its rim dashed (SE23: `dashes` 16; solid by default),
# `kill_zone_wall` at a radius of 6 so the scene holds it.
stand_in=$work/stand_in.ron
stick=$work/stick.ron
cat >"$stick" <<'RON'
EmitterDef(
    name: "stand_in",
    description: "A stand-in torch for the gallery's picture: one dark stick.",
    offset: Vec3(5.6, 0.69, 0.0),
    space: Local,
    shape: Point,
    rate: Const(0.0),
    bursts: [
        Burst(
            time: 0.0,
            count: 1,
            repeat: None,
        ),
    ],
    capacity: 2,
    lod_scale: Some(Const(1.0)),
    lifetime: Const(100000.0),
    lifetime_jitter: 0.0,
    speed: Const(0.0),
    speed_jitter: 0.0,
    inherit_velocity: 0.0,
    size: Const(1.0),
    color: Const(Vec4(0.3, 0.2, 0.12, 1.0)),
    rotation: (0.0, 0.0),
    spin: (0.0, 0.0),
    fields: [],
    custom: [],
    appearance: Appearance(
        look: "soft_glow",
        facing: Camera,
        blend: Alpha,
        mesh: Some(ParticleMesh(
            shape: Cube,
            scale: Vec3(0.07, 1.38, 0.07),
            orient: Upright,
            roughness: 0.9,
            metallic: 0.0,
            emissive: 0.0,
            opaque: true,
        )),
    ),
)
RON
cat >"$stand_in" <<'RON'
EmitterDef(
    name: "stand_in",
    description: "A stand-in body for the gallery's picture: one grey ellipsoid.",
    offset: Vec3(0.0, 0.9, 0.0),
    space: Local,
    shape: Point,
    rate: Const(0.0),
    bursts: [
        Burst(
            time: 0.0,
            count: 1,
            repeat: None,
        ),
    ],
    capacity: 2,
    lod_scale: Some(Const(1.0)),
    lifetime: Const(100000.0),
    lifetime_jitter: 0.0,
    speed: Const(0.0),
    speed_jitter: 0.0,
    inherit_velocity: 0.0,
    size: Const(1.0),
    color: Const(Vec4(0.13, 0.13, 0.15, 1.0)),
    rotation: (0.0, 0.0),
    spin: (0.0, 0.0),
    fields: [],
    custom: [],
    appearance: Appearance(
        look: "soft_glow",
        facing: Camera,
        blend: Alpha,
        mesh: Some(ParticleMesh(
            shape: Sphere,
            scale: Vec3(0.7, 1.8, 0.7),
            orient: Upright,
            roughness: 0.8,
            metallic: 0.0,
            emissive: 0.0,
            opaque: true,
        )),
    ),
)
RON
lift() {
    case "$1" in
        burning|poisoned|frozen|stunned|buff_aura|debuff_aura|orbit_discs)
            sfx apply "$stand_in" --emitter stand_in ;;
        torch_candle) sfx set flame.offset.y=1.42 core.offset.y=1.43 glow.offset.y=1.56 \
            embers.offset.y=1.5 flame.offset.x=5.6 core.offset.x=5.6 glow.offset.x=5.6 \
            embers.offset.x=5.6
            sfx apply "$stick" --emitter stand_in
            sfx view lamp=0 ;;
        fireflies|lava_embers|marker_column|underwater_bubbles) sfx view lamp=0 ;;
        area_telegraph) sfx intensity 0.6
            sfx set control.dashes=16 ;;
        kill_zone_wall) sfx set control.radius=6 ;;
        dash_blink) sfx set depart_flash.offset.y=1 depart_puff.offset.y=1 \
            depart_motes.offset.y=1 trail_glow.offset.y=1 trail_glow.strip.to.y=1 \
            trail_core.offset.y=1 trail_core.strip.to.y=1 arrive_motes.offset.y=1 \
            'arrive_motes.fields[0].center.y=1' arrive_flash.offset.y=1 arrive_ring.offset.y=1 \
            arrive_sparks.offset.y=1 ;;
        crit_hit) sfx set flash.offset.y=1 star.offset.y=1 streaks.offset.y=1 ring.offset.y=1 \
            glints.offset.y=1 'lights[0].offset.y=1' ;;
        pickup_sparkle) sfx set pop.offset.y=1 ring.offset.y=1 glints.offset.y=1 \
            sparks.offset.y=1 shimmer.offset.y=1 ;;
        disc_projectile) sfx set halo.offset.y=1 core.offset.y=1 rim.offset.y=1 \
            blades.offset.y=1 sparks.offset.y=1 trail.offset.y=1 trail_glow.offset.y=1 \
            motes.offset.y=1 control.trail_length=3 ;;
        disc_split) sfx set flash.offset.y=1 streaks.offset.y=1 ring.offset.y=1 \
            glints.offset.y=1 'lights[0].offset.y=1' ;;
        void_singularity) sfx set core.offset.y=3.4 rim.offset.y=3.4 motes.offset.y=3.4 \
            streaks.offset.y=3.4 rings.offset.y=3.4 flash.offset.y=3.4 burst.offset.y=3.4 \
            shock.offset.y=3.4 lens.offset.y=3.4 'motes.fields[0].center.y=3.4' \
            'motes.fields[1].center.y=3.4' 'streaks.fields[0].center.y=3.4' \
            'streaks.fields[1].center.y=3.4' 'lights[0].offset.y=3.4' ;;
        magic_projectile) sfx set halo.offset.y=1 core.offset.y=1 glint.offset.y=1 \
            trail.offset.y=1 trail_glow.offset.y=1 motes.offset.y=1 'lights[0].offset.y=1' ;;
        magic_impact) sfx set flash.offset.y=1 glint.offset.y=1 ring.offset.y=1 \
            streaks.offset.y=1 motes.offset.y=1 wisps.offset.y=1 'lights[0].offset.y=1' ;;
        spell_charge) sfx set motes.offset.y=1.2 streaks.offset.y=1.2 ring.offset.y=1.2 \
            halo.offset.y=1.2 core.offset.y=1.2 glint.offset.y=1.2 'lights[0].offset.y=1.2' \
            'motes.fields[0].center.y=1.2' 'motes.fields[1].center.y=1.2' \
            'motes.fields[2].bounds.center.y=1.2' 'streaks.fields[0].center.y=1.2' \
            'streaks.fields[1].center.y=1.2' 'streaks.fields[2].bounds.center.y=1.2' ;;
        shield_bubble) sfx set shell.offset.y=1.3 film.offset.y=1.3 outline.offset.y=1.3 \
            ripple.offset.y=1.3 'lights[0].offset.y=1.3' shell.wave.center.y=1.3 \
            'shell.fields[0].center.y=1.3' 'shell.fields[1].center.y=1.3' \
            'film.fields[0].center.y=1.3' 'film.fields[1].center.y=1.3' \
            'ripple.fields[0].center.y=1.3' ;;
        water_spray) sfx set core.offset.y=1 jet.offset.y=1 spray.offset.y=1 drops.offset.y=1 \
            glints.offset.y=1 mist.offset.y=1 control.ground=0 ;;
        lightning_arc) sfx set glow.offset.y=1 glow.strip.to.y=1 core.offset.y=1 \
            core.strip.to.y=1 flare_a.offset.y=1 flare_b.offset.y=1 sparks_a.offset.y=1 \
            sparks_b.offset.y=1 ;;
        tesla_coil) sfx set crown.offset.y=0.1 crown.strip.to.y=2.5 arcs.offset.y=0.1 \
            arcs.strip.to.y=2.5 tendrils.offset.y=0.1 tendrils.strip.to.y=2.5 ball.offset.y=1.3 \
            sparks.offset.y=1.3 ;;
        energy_tether) sfx set haze.offset.y=1 haze.strip.to.y=1 strand_a.offset.y=1 \
            strand_a.strip.to.y=1 strand_b.offset.y=1 strand_b.strip.to.y=1 pulses.offset.y=1 \
            motes.offset.y=1 anchor_a.offset.y=1 anchor_b.offset.y=1 ;;
        warp_tunnel) sfx set streaks.offset.y=10 fine.offset.y=10 rings.offset.y=10 \
            glow.offset.y=10 core.offset.y=10 streaks.offset.x=-8 fine.offset.x=-8 \
            rings.offset.x=-8 glow.offset.x=-8 core.offset.x=-8 ;;
        vacuum_explosion) sfx set flash.offset.y=6 glint.offset.y=6 ring.offset.y=6 \
            ring_sparks.offset.y=6 core.offset.y=6 gas.offset.y=6 debris.offset.y=6 \
            sparks.offset.y=6 glitter.offset.y=6 'lights[0].offset.y=6' ;;
        tractor_beam) sfx set haze.offset.y=1.5 core.offset.y=1.5 source.offset.y=1.5 \
            'rings.fields[0].center.y=1.5' 'stream.fields[0].center.y=1.5' \
            'lights[0].offset.y=1.5'
            sfx view target0=5.5,3,0 lamp=0 ;;
        shield_hit) sfx set flash.offset.y=1.6 glint.offset.y=1.6 film.offset.y=1.6 \
            ripple.offset.y=1.6 sparks.offset.y=1.6 cap.offset.y=0.4 cap.wave.center.y=1.6 \
            'lights[0].offset.y=1.75' ;;
        cloak_shimmer) sfx set sheen.offset.x=-1.25 rings.offset.x=-1.25 glints.offset.x=-1.25 \
            bend.offset.x=-1.25 sheen.offset.z=-0.9 rings.offset.z=-0.9 glints.offset.z=-0.9 \
            bend.offset.z=-0.9 sheen.offset.y=0.2 rings.offset.y=-0.7 glints.offset.y=0.2 \
            bend.offset.y=0.2 sheen.wave.center.y=-29.8
            sfx view scene=pbr ;;
    esac
}

# A node moving on the line is wherever the editor's clock had it when the preset opened, so a
# picture at a fixed moment catches it anywhere on the line, also while it turns round. A preset
# that names an emitter here (one whose particles ride on the node) is shown at the first
# moment from its own, a quarter second at a time, at which the node flies toward +X at more
# than 4 units a second, and its camera and target are moved along X by the node's place.
follow() {
    case "$1" in
        magic_projectile|disc_projectile) echo core ;;
    esac
}

shot() {
    case "$1" in
        area_telegraph)    echo "2    0,5,10      0,0,0       still 12" ;;
        aurora)            echo "6    0,1.6,24    0,8.5,0     still 12" ;;
        buff_aura)         echo "1    0,2.6,4.2   0,0.85,0    still 11" ;;
        bullet_impact)     echo "0.04 0,0.55,1.9  0,0.3,0     still 12" ;;
        burning)           echo "2.5  0,1.5,4.8   0,1.15,0    still 11" ;;
        campfire)          echo "8    0,1.6,3.9   0,1.4,0     still 11" ;;
        crit_hit)          echo "0.05 0,1.3,3     0,1,0       still 12" ;;
        cloak_shimmer)     echo "3    0.6,0.6,4.2 -2,0.1,-1.2 still 11" ;;
        dash_blink)        echo "0.12 2,1.6,5.5   2,1,0       still 12" ;;
        debuff_aura)       echo "1    0,2.6,4.2   0,0.85,0    still 10" ;;
        death_poof)        echo "0.1  0,1.6,5     0,1,0       still 11" ;;
        disc_projectile)   echo "1.5  -1.6,1.5,4.2 -1.6,1,0   line  12" ;;
        disc_ricochet)     echo "0.06 1.2,1.1,3.2 0.8,0.2,0   still 12" ;;
        disc_split)        echo "0.05 0.3,1.6,2.8 0.6,1,0     still 12" ;;
        dust_motes)        echo "3    0,1.4,3.5   0,1,0       still 12" ;;
        dust_puff)         echo "0.3  0,1.1,3     0,0.3,0     still 10.5" ;;
        emp_dome)          echo "0.4  0,3,11      0,1.5,0     still 12" ;;
        energy_tether)     echo "4.2  2.5,1.5,5.4 2.5,1,0     still 12" ;;
        explosion)         echo "0.4  0,2.2,10    0,1.8,0     still 11" ;;
        falling_leaves)    echo "9    3.2,1,2.2   0,1,0       still 10.5" ;;
        fire_impact)       echo "0.3  0,1.4,4.2   0,0.6,0     still 12" ;;
        fire_line)         echo "2    2,2.2,6.5   2,0.8,0     still 12" ;;
        fireflies)         echo "4    0,1.5,7.5   0,1.1,0     still 12" ;;
        fl_particle_burst) echo "0.6  0,1.2,5     0,1,0       still 12" ;;
        fountain)          echo "5    0,1.4,4.6   0,1.15,0    still 10.5" ;;
        frost_impact)      echo "0.35 0,1.3,3.5   0,0.4,0     still 12" ;;
        frozen)            echo "3    0,1.4,3.6   0,0.95,0    still 11" ;;
        galaxy_vortex)     echo "4    11,6,8      0,0.8,0     still 12" ;;
        ground_slam)       echo "0.12 0,2.6,7     0,0.4,0     still 11" ;;
        grinding_sparks)   echo "2    1.3,1.2,3.4 1,0.3,0     still 12" ;;
        hail)              echo "3    2.6,0.9,3.8 0,0.45,0    still 10.5" ;;
        heal_levelup)      echo "1.4  0,1.8,6     0,1.3,0     still 11" ;;
        ice_shatter)       echo "0.5  0,1.6,5.5   0,0.8,0     still 12" ;;
        laser_beam)        echo "1.05 -1,1.6,4    -2.5,1,0    still 12" ;;
        item_pedestal)     echo "3    0,1.6,5     0,1.1,0     still 12" ;;
        jump_pad)          echo "2    0,2.6,8     0,1.9,0     still 12" ;;
        kill_zone_wall)    echo "4    0,6,17      0,2,0       still 12" ;;
        launch_burst)      echo "0.1  0,2.4,8     0,1.6,0     still 12" ;;
        lava_embers)       echo "2    0,2.2,9     0,1.6,0     still 11" ;;
        lightning_arc)     echo "2.3  2,1.5,4.6   2,1,0       still 12" ;;
        lightning_strike)  echo "0.125 0,3,21     0,6.6,0     still 12" ;;
        magic_impact)      echo "0.12 0,1.5,4.4   0,1,0       still 12" ;;
        magic_projectile)  echo "1.5  -1.7,1.6,5  -1.7,1,0    line  12" ;;
        marker_column)     echo "3    0,1.5,5.2   0,1.55,0    still 12" ;;
        marker_ping)       echo "3    0,1.7,5     0,0.9,0     still 11" ;;
        meteor)            echo "2.5  3,2,6       0,1,0       line  12" ;;
        missile_trail)     echo "2.5  3,2,6       0,1,0       line  12" ;;
        muzzle_flash)      echo "0.04 0,1.3,3     -0.4,1,0    still 12" ;;
        proximity_mine)    echo "2    0,4,6.5     0,0,0       still 12" ;;
        orbit_discs)       echo "1.3  0,2.6,4.2   0,0.9,0     still 12" ;;
        pickup_sparkle)    echo "0.22 0,1.6,2.6   0,1.45,0    still 12" ;;
        poisoned)          echo "3.2  0,1.4,3.8   0,0.9,0     still 11" ;;
        portal)            echo "3    6,1.8,2.5   0,1.2,0     still 12" ;;
        rain)              echo "3    5.5,1.1,4   0,0.8,0     still 12" ;;
        rock_impact)       echo "0.5  0,1.6,4     0,0.6,0     still 10.5" ;;
        sandstorm_dust_devil) echo "4  0,2.6,9.5   0,2.9,0     still 10.5" ;;
        shield_bubble)     echo "3.75 0,1.6,5.5   0,1.3,0     still 12" ;;
        shield_hit)        echo "0.16 0,2,3.4     0,1.35,0    still 12" ;;
        shock_impact)      echo "0.15 0,1.3,3.2   0,0.3,0     still 12" ;;
        smoke_plume)       echo "6    0,3,9       0,2.5,0     still 10.5" ;;
        smoke_trail)       echo "3    3,2,6       0,1,0       line  10.5" ;;
        snow)              echo "12   4,1.5,7     0,1.4,0     still 11.5" ;;
        sparks)            echo "1.65 0,1.5,4.5   -0.8,0.8,0  still 12" ;;
        stunned)           echo "1    0,3.5,2.4   0,1.65,0    still 11" ;;
        spell_charge)      echo "3.2  0,1.5,4.4   0,1.2,0     still 12" ;;
        splash)            echo "0.22 0,1,3.4     0,0.6,0     still 10.5" ;;
        spirit_ribbons)    echo "3    0,1.6,3.5   0,1.2,0     still 12" ;;
        spawn_in)          echo "0.72 0,1.6,5     0,1,0       still 11" ;;
        steam_screen)      echo "1.5  0,1.8,9     0,1.2,0     still 10.5" ;;
        steam_vent)        echo "0    1.8,1.5,5   0,1.6,0     still 10" ;;
        storm_cloud)       echo "5    0,4,12      0,3,0       still 10.5" ;;
        tesla_coil)        echo "3.1  0,2,4.6     0,2,0       still 12" ;;
        teleporter_pad)    echo "3    0,2,6.5     0,1.1,0     still 12" ;;
        thruster_flame)    echo "2    0,1.5,4     -1,1,0      still 12" ;;
        torch_candle)      echo "1    1.5,1.7,-2.4 0,1.35,-5.6 still 11" ;;
        toxic_cloud)       echo "3    0,2.5,8     0,0.8,0     still 11" ;;
        tractor_beam)      echo "4    2.7,2.4,7.5 2.7,2.2,0   still 12" ;;
        underwater_bubbles) echo "2   0,1.7,4.2   0,1.6,0     still 12" ;;
        vacuum_explosion)  echo "0.3  0,9.5,17    0,6,0       still 12" ;;
        void_singularity)  echo "1.2  0,3.4,9.5   0,3.4,0     still 12" ;;
        vortex)            echo "3    5,1.6,2     0,1,0       still 12" ;;
        warp_tunnel)       echo "2    0,10,8      -44,10,8    still 12" ;;
        water_spray)       echo "5    2.4,1.5,6.2 2.4,0.7,0   still 10.5" ;;
        wind_gust_debris)  echo "1.4  5.5,1,3     0,0.45,0    still 10.5" ;;
        *)                 echo "2    0,1.5,4.5   0,0.9,0     still 12" ;;
    esac
}

log=$work/editor.log
"$bin" --scene point --aa smaa --no-ui --offscreen --size 960x540 --control 127.0.0.1:0 \
    >"$log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true; rm -rf "$work"' EXIT
addr=
for _ in $(seq 1 120); do
    addr=$(grep -o '"addr":"[^"]*"' "$log" | head -1 | cut -d'"' -f4 || true)
    [ -n "$addr" ] && break
    kill -0 "$pid" 2>/dev/null || break
    sleep 1
done
[ -n "$addr" ] || { cat "$log"; echo "gallery: the editor did not start" >&2; exit 1; }
sfx() { "$bin" ctl --addr "$addr" "$@" >/dev/null; }
# A reply kept (one JSON line).
ask() { "$bin" ctl --addr "$addr" "$@"; }
# `status` of the effect as a seek left it. A reply's particle counts are those of the frame
# drawn before it (a GPU emitter's of one frame earlier still), so right after a seek they
# are the old ones: this waits until six frames have been drawn since (frames are drawn
# while the effect is paused, too).
# An editor that stops answering ends it (after 200 tries: where this is called errexit may
# be off).
settled() {
    local first reply frame tries=0
    first=$(ask status | jq .frame) || first=
    case "$first" in
        '' | *[!0-9]*) echo "gallery: the editor does not answer (status)" >&2; return 1 ;;
    esac
    while :; do
        reply=$(ask status) || reply=
        frame=$(jq .frame <<<"$reply" 2>/dev/null) || frame=
        case "$frame" in
            '' | *[!0-9]*) ;;
            *) [ "$frame" -lt $((first + 6)) ] || break ;;
        esac
        tries=$((tries + 1))
        [ "$tries" -lt 200 ] ||
            { echo "gallery: the editor does not answer (status, $tries tries)" >&2; return 1; }
    done
    echo "$reply"
}
# The world X of an emitter's oldest particle.
node_x() {
    "$bin" ctl --addr "$addr" particles "$1" --limit 1 |
        python3 -c '
import json, sys
try:
    print(json.load(sys.stdin)["emitters"][0]["particles"][0]["position"][0])
except (KeyError, IndexError, ValueError):
    print(0)  # no particle yet: the search goes on from the next moment
'
}
# The server listens before the directory's files are loaded: wait until the first preset opens
# (the loop below reports one that never does).
for _ in $(seq 1 60); do
    sfx open "${names[0]}" && break
    sleep 1
done

# A clip's frames: the effect as the still shows it (its lift, camera and exposure are set),
# one screenshot every second step.
frames() {
    local name=$1 kind=$2 start=$3 count=$4 dir=$work/frames/$1 total i
    mkdir -p "$dir"
    if [ "$kind" = loop ]; then
        # The frames before START come first: 0..FADE-1; the loop's are FADE..FADE+COUNT-1.
        start=$(awk -v t="$start" -v n="$clip_fade" -v f="$clip_fps" 'BEGIN { print t - n / f }')
        total=$((count + clip_fade))
    else
        total=$count
    fi
    sfx seek "$start"
    for i in $(seq 0 $((total - 1))); do
        sfx screenshot "$dir/$(printf %04d "$i").png" --viewport
        sfx step $((60 / clip_fps))
    done
    if [ "$kind" = once ]; then
        # The empty scene the clip fades into: the effect 3 s after the last frame, when it
        # must be over. And the fade may hide little: the last frame before it is the empty
        # scene but for specks (the mean of the grey values' differences, in steps of 255).
        local last off
        sfx seek "$(awk -v t="$start" -v c="$count" -v f="$clip_fps" 'BEGIN { print t + c / f + 3 }')"
        settled | jq -e '.particles.live == 0' >/dev/null ||
            { echo "gallery: $name is not over 3 s after its clip" >&2; exit 1; }
        sfx screenshot "$dir/empty.png" --viewport
        last=$dir/$(printf %04d $((count - clip_fade - 1))).png
        off=$(ffmpeg -hide_banner -loglevel error -i "$last" -i "$dir/empty.png" -filter_complex \
            "[0][1]blend=all_mode=difference,format=gray,signalstats,metadata=mode=print:key=lavfi.signalstats.YAVG:file=-" \
            -f null - | awk -F= '/YAVG/ { print $2 }')
        awk -v d="$off" 'BEGIN { exit !(d != "" && d <= 0.5) }' ||
            { echo "gallery: $name is cut too early: $off off the empty scene before the fade" >&2; exit 1; }
    fi
}

# The frames as the clips NAME.mp4 (H.264, yuv420p, no sound, the index in front) and
# NAME.webp (640 x 360, looping for ever), both at the frames' rate. The H.264 is BT.709 and
# says so (an untagged clip of this size is read as BT.601 by some players, and its colours
# would differ from the still's). The MP4 names its encoder and carries x264's version and
# settings line; no date, no path and no name of this machine is in either file
# (`-map_metadata -1`, and the bitexact flags keep the muxer's version out).
encode() {
    local name=$1 kind=$2 count=$3 dir=$work/frames/$1 inputs graph
    local fade_s offset_s
    fade_s=$(awk -v n="$clip_fade" -v f="$clip_fps" 'BEGIN { print n / f }')
    if [ "$kind" = loop ]; then
        offset_s=$(awk -v c="$count" -v n="$clip_fade" -v f="$clip_fps" 'BEGIN { print (c - n) / f }')
        inputs=(-framerate "$clip_fps" -start_number "$clip_fade" -i "$dir/%04d.png"
            -framerate "$clip_fps" -i "$dir/%04d.png")
        graph="[1:v]trim=end_frame=$clip_fade,setpts=PTS-STARTPTS[pre];"
        graph+="[0:v][pre]xfade=transition=fade:duration=$fade_s:offset=$offset_s"
    else
        # The empty scene for the fade and the hold after it: 2 FADE frames of one picture.
        offset_s=$(awk -v c="$count" -v n="$clip_fade" -v f="$clip_fps" 'BEGIN { print (c - n) / f }')
        inputs=(-framerate "$clip_fps" -i "$dir/%04d.png"
            -loop 1 -framerate "$clip_fps" -i "$dir/empty.png")
        graph="[1:v]trim=end_frame=$((2 * clip_fade)),setpts=PTS-STARTPTS[empty];"
        graph+="[0:v][empty]xfade=transition=fade:duration=$fade_s:offset=$offset_s"
    fi
    graph+=",split[film][picture];"
    graph+="[film]scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,"
    graph+="format=yuv420p,"
    graph+="setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709[mp4];"
    graph+="[picture]scale=640:360:flags=lanczos,format=yuv420p[webp]"
    ffmpeg -hide_banner -loglevel error -y "${inputs[@]}" -filter_complex "$graph" \
        -map '[mp4]' -an -c:v libx264 -preset veryslow -crf "$mp4_crf" -profile:v high \
        -pix_fmt yuv420p -movflags +faststart -map_metadata -1 -fflags +bitexact \
        -flags:v +bitexact "$stage/clips/$name.mp4" \
        -map '[webp]' -an -c:v libwebp_anim -lossless 0 -quality "$webp_quality" \
        -loop 0 -map_metadata -1 "$stage/clips/$name.webp"
}

ask effects >"$work/data/effects.json"
for name in "${names[@]}"; do
    read -r at pos look motion exposure <<<"$(shot "$name")"
    sfx open "$name"
    # What a lift may have set for the preset before: the scene, a target's preview point and
    # the intensity (`open` keeps the intensity); the authored look, not a variant of its
    # spreads (SFX-277).
    sfx view scene=point target0=off lamp=1 variance=off
    sfx intensity 1
    # The data, before anything is changed for the picture: the effect as its file has it, at
    # the picture's moment and with the picture's motion, intensity 1 (set above), every
    # control at its default (what `open` gives).
    sfx view "motion=$motion"
    sfx seek "$at"
    settled >"$work/data/$name.status.json"
    ask quick >"$work/data/$name.quick.json"
    ask get effect.duration effect.prewarm >"$work/data/$name.get.json"
    echo "$at $motion" >"$work/data/$name.shot"
    lift "$name"
    sfx view "motion=$motion" "exposure=$exposure"
    sfx camera --pos "$pos" --look-at "$look" --fov 45
    sfx seek "$at"
    track=$(follow "$name")
    if [ -n "$track" ]; then
        x=$(node_x "$track")
        for _ in $(seq 1 40); do
            before=$x
            at=$(awk -v t="$at" 'BEGIN { print t + 0.25 }')
            sfx seek "$at"
            x=$(node_x "$track")
            awk -v a="$before" -v b="$x" 'BEGIN { exit !((b - a) / 0.25 > 4) }' && break
        done
        shift_x() { awk -v x="$x" -F, '{ printf "%.3f,%s,%s", $1 + x, $2, $3 }' <<<"$1"; }
        sfx camera --pos "$(shift_x "$pos")" --look-at "$(shift_x "$look")" --fov 45
        sfx seek "$at"
    fi
    sfx screenshot "$work/$name.png" --viewport
    still "$work/$name.png" "$name"
    thumb "$stage/gallery/$name.webp" "$name"
    echo "$name: its still and thumbnail"
    if [ -n "$(clip "$name")" ]; then
        read -r kind start count <<<"$(clip "$name")"
        frames "$name" "$kind" "$start" "$count"
        encode "$name" "$kind" "$count"
        echo "$kind $start $count $clip_fps $clip_fade" >"$work/data/$name.clip"
        echo "$name: its clip"
        # GALLERY_KEEP=DIR keeps a clip's frames, and the screenshots and replies below, for
        # a look at them.
        if [ -n "${GALLERY_KEEP:-}" ]; then
            mkdir -p "$GALLERY_KEEP/frames"
            rm -rf "${GALLERY_KEEP:?}/frames/$name"
            mv "$work/frames/$name" "$GALLERY_KEEP/frames/$name"
        else
            rm -rf "$work/frames/$name"
        fi
    fi
done
sfx quit || true
if [ -n "${GALLERY_KEEP:-}" ]; then
    mkdir -p "$GALLERY_KEEP"
    rm -rf "${GALLERY_KEEP:?}/data" "${GALLERY_KEEP:?}/stills"
    cp -r "$work/data" "$GALLERY_KEEP/data"
    mkdir "$GALLERY_KEEP/stills"
    cp "$work"/*.png "$GALLERY_KEEP/stills/"
fi
# The data file beside the pictures, then all of it into site/ together, then the pages.
python3 scripts/gallery-page.py data "$work/data" "$stage/presets.json"
publish
python3 scripts/gallery-page.py
