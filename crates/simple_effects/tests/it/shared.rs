//! One buffer for many emitters' batches (spec docs/spec.md SFX-350).

use proptest::prelude::*;
use simple_effects::{
    MIN_SHARED_VEC4S, MergedBlock, MergedPart, PartWrite, RenderBatch, SharedBatches, SharedSlots,
    merged_step, merged_step_depth, shared_vec4s, table_vec4s,
};
use std::collections::BTreeSet;

/// A batch of `count` particles with `custom` channels, every number its own.
fn batch(count: u32, custom: usize, first: f32) -> RenderBatch {
    let mut b = RenderBatch {
        custom,
        capacity: count,
        count,
        ..Default::default()
    };
    let n = count as usize * b.layout().stride_floats();
    b.data = (0..n).map(|i| first + i as f32).collect();
    b
}

proptest! {
    // spec: SFX-350
    #[test]
    fn every_draw_reads_its_own_batch(
        draws in prop::collection::vec((0u32..40, 0usize..4, any::<bool>()), 0..60)
    ) {
        let slots = draws.len() as u32;
        let batches: Vec<_> = draws
            .iter()
            .enumerate()
            .map(|(i, (n, c, _))| batch(*n, *c, 1000.0 * (i + 1) as f32))
            .collect();
        let mut shared = SharedBatches::new(slots, u64::MAX, 0);
        let mut wanted = table_vec4s(slots);
        // Pushed from the last slot down: the order of the blocks is not the slots'.
        for (i, (_, _, awake)) in draws.iter().enumerate().rev() {
            if *awake {
                prop_assert!(shared.push(i as u32 + 1, &batches[i], [i as f32, 1.0, 2.0]));
                wanted += 1 + batches[i].data.len() / 4;
            }
        }
        prop_assert_eq!(shared.vec4s(), wanted, "nothing but the table and the blocks");
        let data = shared.into_data();
        for (i, (n, _, awake)) in draws.iter().enumerate() {
            let stride = batches[i].layout().stride_vec4s();
            let (count, plane, particles) = SharedBatches::read(&data, i as u32 + 1, stride);
            if *awake {
                prop_assert_eq!(count, *n);
                prop_assert_eq!(plane, [i as f32, 1.0, 2.0]);
                prop_assert_eq!(particles, &batches[i].data[..]);
            } else {
                prop_assert_eq!(count, 0, "a slot not written draws nothing");
            }
        }
    }

    // spec: SFX-350
    #[test]
    fn a_slot_has_one_owner_and_the_table_stays_short(
        steps in prop::collection::vec(any::<(bool, prop::sample::Index)>(), 1..200)
    ) {
        let mut slots = SharedSlots::default();
        let mut held: Vec<u32> = Vec::new();
        let mut most = 0;
        for (take, which) in steps {
            if take || held.is_empty() {
                let s = slots.take();
                prop_assert!(s != 0 && !held.contains(&s));
                let lowest = (1..).find(|s| !held.contains(s)).unwrap();
                prop_assert_eq!(s, lowest, "the lowest free one");
                held.push(s);
            } else {
                slots.give_back(held.swap_remove(which.index(held.len())));
            }
            most = most.max(held.len());
            prop_assert_eq!(slots.highest() as usize, most);
        }
        prop_assert_eq!(held.iter().collect::<BTreeSet<_>>().len(), held.len());
    }
}

proptest! {
    // spec: SFX-352
    #[test]
    fn a_merged_block_is_its_parts_one_after_another(
        groups in prop::collection::vec(
            (prop::collection::vec(0u32..9, 1..6), 0usize..3, any::<bool>()),
            0..8,
        ),
        expect in 0usize..4000,
    ) {
        let batches: Vec<Vec<RenderBatch>> = groups
            .iter()
            .enumerate()
            .map(|(g, (counts, custom, _))| {
                let first = |i: usize| (1 + g * 10 + i) as f32 * 1000.0;
                counts.iter().enumerate().map(|(i, n)| batch(*n, *custom, first(i))).collect()
            })
            .collect();
        let blocks: Vec<MergedBlock> = batches
            .iter()
            .zip(&groups)
            .enumerate()
            .map(|(g, (parts, (_, _, plane)))| MergedBlock {
                slot: g as u32 + 1,
                parts: parts
                    .iter()
                    .enumerate()
                    .map(|(i, batch)| MergedPart {
                        batch,
                        plane: plane.then_some([i as f32, 2.0, 3.0]),
                        ribbon: false,
                    })
                    .collect(),
            })
            .collect();
        let mut shared = SharedBatches::new(groups.len() as u32 + 1, u64::MAX, expect);
        let alone = batch(3, 1, 5.0);
        let (writes, all) = shared.lay_out(&blocks);
        prop_assert!(all);
        // In any order: each has its own place.
        writes.into_iter().rev().for_each(PartWrite::write);
        prop_assert!(shared.push(groups.len() as u32 + 1, &alone, [0.0; 3]));
        let data = shared.into_data();
        for (g, (parts, (counts, custom, plane))) in batches.iter().zip(&groups).enumerate() {
            let stride = 4 + custom + usize::from(*plane);
            let (count, _, read) = SharedBatches::read(&data, g as u32 + 1, stride);
            prop_assert_eq!(count, counts.iter().sum::<u32>());
            let mut wanted = Vec::new();
            for (i, p) in parts.iter().enumerate() {
                for k in 0..p.count as usize {
                    wanted.extend_from_slice(p.particle(k));
                    if *plane {
                        wanted.extend_from_slice(&[i as f32, 2.0, 3.0, 0.0]);
                    }
                }
            }
            prop_assert_eq!(read, &wanted[..]);
        }
        let (_, _, read) = SharedBatches::read(&data, groups.len() as u32 + 1, 5);
        prop_assert_eq!(read, &alone.data[..], "a draw of its own after them");
    }

    // spec: SFX-352
    #[test]
    fn a_distance_lies_in_its_step(depth in 1.0f32..1e6) {
        let middle = merged_step_depth(merged_step(depth));
        let half_step = 2f32.powf(0.5 / simple_effects::MERGED_STEPS) * 1.0001;
        prop_assert!(depth <= middle * half_step && depth >= middle / half_step);
    }
}

// spec: SFX-352
#[test]
fn a_merged_band_ends_with_its_last_joint() {
    let mut joints = batch(3, 0, 1.0);
    joints.axis = true;
    joints.data = vec![0.0; 3 * joints.layout().stride_floats()];
    let part = MergedPart {
        batch: &joints,
        plane: None,
        ribbon: true,
    };
    let blocks = [MergedBlock {
        slot: 1,
        parts: vec![part, part],
    }];
    let mut shared = SharedBatches::new(1, u64::MAX, 0);
    shared
        .lay_out(&blocks)
        .0
        .into_iter()
        .for_each(PartWrite::write);
    let data = shared.into_data();
    let (count, _, read) = SharedBatches::read(&data, 1, 5);
    let cuts: Vec<f32> = read.chunks(20).map(|p| p[18]).collect();
    assert_eq!((count, cuts), (6, vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0]));
}

// spec: SFX-352
#[test]
fn a_merged_block_above_the_most_is_left_out_whole() {
    let (small, large) = (batch(1, 0, 1.0), batch(9, 0, 1.0));
    let block = |slot, batch| MergedBlock {
        slot,
        parts: vec![MergedPart {
            batch,
            plane: None,
            ribbon: false,
        }],
    };
    let blocks = [block(1, &small), block(2, &large), block(3, &small)];
    let mut shared = SharedBatches::new(3, 14, 0);
    let (writes, all) = shared.lay_out(&blocks);
    assert!(!all && writes.len() == 2);
    writes.into_iter().for_each(PartWrite::write);
    let data = shared.into_data();
    assert_eq!(SharedBatches::read(&data, 1, 4).2, &small.data[..]);
    assert_eq!(SharedBatches::read(&data, 2, 4).0, 0);
    assert_eq!(SharedBatches::read(&data, 3, 4).2, &small.data[..]);
}

// spec: SFX-350
#[test]
fn a_block_above_the_most_is_left_out_whole() {
    // The table is 1 vec4, the first block 1 + 2 · 4, the second 1 + 1 · 4.
    let mut shared = SharedBatches::new(3, 14, 0);
    assert!(shared.push(1, &batch(2, 0, 1.0), [0.0; 3]));
    assert!(!shared.push(2, &batch(2, 0, 1.0), [0.0; 3]), "one over");
    assert_eq!(shared.vec4s(), 10, "nothing of it written");
    assert_eq!(SharedBatches::read(shared.data(), 2, 4).0, 0);
    let mut exact = SharedBatches::new(3, 15, 0);
    assert!(
        exact.push(1, &batch(2, 0, 1.0), [0.0; 3]) && exact.push(3, &batch(1, 0, 5.0), [0.0; 3])
    );
    assert_eq!(exact.vec4s(), 15, "up to the most");
}

// spec: SFX-350
#[test]
fn the_buffer_grows_by_powers_of_two_and_never_shrinks() {
    let most = 1 << 20;
    assert_eq!(shared_vec4s(0, 1, most), MIN_SHARED_VEC4S);
    let grown = shared_vec4s(MIN_SHARED_VEC4S, MIN_SHARED_VEC4S + 1, most);
    assert_eq!(grown, MIN_SHARED_VEC4S * 2);
    assert_eq!(shared_vec4s(grown, 1, most), grown);
    assert_eq!(shared_vec4s(grown, grown, most), grown);
    assert_eq!(
        shared_vec4s(grown, most * 3, most),
        most,
        "what the device binds"
    );
}

// spec: SFX-351
#[test]
fn a_frame_in_used_memory_reads_as_one_in_new_memory() {
    let batch = |count: u32, fill: f32| RenderBatch {
        count,
        capacity: count,
        data: vec![fill; count as usize * 16],
        ..Default::default()
    };
    let (big, small) = (batch(50, 7.0), batch(3, 2.0));
    let mut first = SharedBatches::new(9, u64::MAX, 0);
    for slot in 1..10 {
        assert!(first.push(slot, &big, [1.0; 3]));
    }
    let (memory, floats) = first.into_memory();
    assert!(memory.len() >= floats);
    let room = (memory.as_ptr(), memory.len());

    let fill = |mut frame: SharedBatches| {
        assert!(frame.push(4, &small, [0.0, 1.0, 0.0]));
        frame
    };
    let used = fill(SharedBatches::reuse(9, u64::MAX, memory));
    assert_eq!(used, fill(SharedBatches::new(9, u64::MAX, 0)));
    // The slots without a batch read as empty, not as what the memory held.
    for slot in [1, 2, 3, 5, 9] {
        assert_eq!(SharedBatches::read(used.data(), slot, 4).0, 0);
    }
    let (memory, _) = used.into_memory();
    assert_eq!((memory.as_ptr(), memory.len()), room, "the same memory");
    // More slots than the memory holds: it grows.
    let more = SharedBatches::reuse(40, u64::MAX, Vec::new());
    assert_eq!(more, SharedBatches::new(40, u64::MAX, 0));
}
