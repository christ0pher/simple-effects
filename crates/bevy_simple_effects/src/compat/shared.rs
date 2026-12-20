//! The way of the shared buffer's data to the GPU (spec docs/spec.md SFX-351): the main world
//! fills one block of memory while the render world uploads the other, and each frame's
//! extraction swaps the two. So a frame of many particles neither asks for memory nor clears
//! any, and the [`ShaderBuffer`] asset changes only when the buffer grows.

use super::ShaderBuffer;
use bevy::platform::collections::AlignedVec;
use bevy::prelude::*;
use bevy::render::render_asset::{RenderAssets, prepare_assets};
use bevy::render::renderer::RenderQueue;
use bevy::render::storage::GpuShaderBuffer;
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};

/// A frame's shared buffer on its way to the render world (SFX-351).
#[derive(Resource, Debug, Default)]
pub struct SharedUpload {
    /// The memory, kept from frame to frame; what it holds past `floats` says nothing.
    memory: Vec<f32>,
    /// How many `f32`s of it are the frame's.
    floats: usize,
    /// The buffer to write, until it is.
    to: Option<AssetId<ShaderBuffer>>,
    /// The frames filled so far.
    frames: u64,
}

impl SharedUpload {
    /// The memory to fill, to be given back with [`SharedUpload::fill`].
    pub(crate) fn take(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.memory)
    }

    /// A frame's data: the first `floats` of `memory`, for the buffer `to`.
    pub(crate) fn fill(&mut self, memory: Vec<f32>, floats: usize, to: AssetId<ShaderBuffer>) {
        (self.memory, self.floats, self.to) = (memory, floats, Some(to));
        self.frames += 1;
    }

    /// How many frames have written the shared buffer.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// The last frame filled, until the render world takes it.
    pub fn data(&self) -> &[f32] {
        self.memory.get(..self.floats).unwrap_or_default()
    }
}

/// The render world's half of the swap.
#[derive(Resource, Default)]
struct SharedWrite(SharedUpload);

fn swap(mut main: ResMut<MainWorld>, mut mine: ResMut<SharedWrite>) {
    let Some(mut filled) = main.get_resource_mut::<SharedUpload>() else {
        return;
    };
    if filled.to.is_none() {
        return;
    }
    let (filled, mine) = (&mut *filled, &mut mine.0);
    std::mem::swap(&mut filled.memory, &mut mine.memory);
    mine.floats = std::mem::take(&mut filled.floats);
    mine.to = filled.to.take();
}

/// Writes the frame into the GPU buffer, once that is there and large enough.
fn write(
    mut mine: ResMut<SharedWrite>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    queue: Res<RenderQueue>,
) {
    let mine = &mut mine.0;
    let bytes = mine.floats * size_of::<f32>();
    let Some(gpu) = mine.to.and_then(|id| buffers.get(id)) else {
        return;
    };
    if gpu.buffer.size() < bytes as u64 {
        return;
    }
    mine.to = None;
    // The memory seen as bytes, and back: neither copies.
    let memory = AlignedVec::from(std::mem::take(&mut mine.memory));
    queue.write_buffer(&gpu.buffer, 0, &memory[..bytes]);
    mine.memory = memory.into_vec();
}

pub(crate) fn build(app: &mut App) {
    app.init_resource::<SharedUpload>();
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render
        .init_resource::<SharedWrite>()
        .add_systems(ExtractSchedule, swap)
        .add_systems(
            Render,
            write
                .in_set(RenderSystems::PrepareResources)
                .after(prepare_assets::<GpuShaderBuffer>),
        );
}
