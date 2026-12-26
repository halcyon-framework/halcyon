use super::{FrostedGlassCompileRefusal as Refusal, FrostedGlassParams, Occurrence};
use crate::renderer::{
    bloom::{BloomPlan, BloomStage, HDR_FORMAT},
    compiled_draw_plan::SurfaceDrawCommand,
    render_graph::{
        AttachmentDesc, AttachmentHandle, AttachmentSize, BufferDesc, BufferHandle, GraphError, PassContext, PassDrawScope, PassExecutionError, PassExecutor,
        RenderGraphBuilder, RenderGraphTopology, RenderPassNode, ResourceRef,
    },
};
use std::{collections::HashMap, ops::Range};

const SEGMENTS: [&str; 19] = [
    "frost_segment_0",
    "frost_segment_1",
    "frost_segment_2",
    "frost_segment_3",
    "frost_segment_4",
    "frost_segment_5",
    "frost_segment_6",
    "frost_segment_7",
    "frost_segment_8",
    "frost_segment_9",
    "frost_segment_10",
    "frost_segment_11",
    "frost_segment_12",
    "frost_segment_13",
    "frost_segment_14",
    "frost_segment_15",
    "frost_segment_16",
    "frost_segment_17",
    "frost_segment_18",
];
const COPIES: [&str; 16] = [
    "frost_copy_0",
    "frost_copy_1",
    "frost_copy_2",
    "frost_copy_3",
    "frost_copy_4",
    "frost_copy_5",
    "frost_copy_6",
    "frost_copy_7",
    "frost_copy_8",
    "frost_copy_9",
    "frost_copy_10",
    "frost_copy_11",
    "frost_copy_12",
    "frost_copy_13",
    "frost_copy_14",
    "frost_copy_15",
];
const HORIZONTAL: [&str; 16] = [
    "frost_horizontal_0",
    "frost_horizontal_1",
    "frost_horizontal_2",
    "frost_horizontal_3",
    "frost_horizontal_4",
    "frost_horizontal_5",
    "frost_horizontal_6",
    "frost_horizontal_7",
    "frost_horizontal_8",
    "frost_horizontal_9",
    "frost_horizontal_10",
    "frost_horizontal_11",
    "frost_horizontal_12",
    "frost_horizontal_13",
    "frost_horizontal_14",
    "frost_horizontal_15",
];
const VERTICAL: [&str; 16] = [
    "frost_vertical_0",
    "frost_vertical_1",
    "frost_vertical_2",
    "frost_vertical_3",
    "frost_vertical_4",
    "frost_vertical_5",
    "frost_vertical_6",
    "frost_vertical_7",
    "frost_vertical_8",
    "frost_vertical_9",
    "frost_vertical_10",
    "frost_vertical_11",
    "frost_vertical_12",
    "frost_vertical_13",
    "frost_vertical_14",
    "frost_vertical_15",
];
const REPLACE: [&str; 16] = [
    "frost_replace_0",
    "frost_replace_1",
    "frost_replace_2",
    "frost_replace_3",
    "frost_replace_4",
    "frost_replace_5",
    "frost_replace_6",
    "frost_replace_7",
    "frost_replace_8",
    "frost_replace_9",
    "frost_replace_10",
    "frost_replace_11",
    "frost_replace_12",
    "frost_replace_13",
    "frost_replace_14",
    "frost_replace_15",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum PhysicalRole {
    Accumulator,
    Snapshot(usize),
    Horizontal(usize),
    Filtered(usize),
    Bloom(usize),
    CheckpointSource,
    CheckpointDestination,
    Terminal,
}

impl PhysicalRole {
    // Resolve the three scratch roles through the occurrence-to-slot map.
    pub(super) fn in_scratch_slot(self, occurrence_slots: &[usize]) -> Self {
        match self {
            Self::Snapshot(i) => Self::Snapshot(occurrence_slots[i]),
            Self::Horizontal(i) => Self::Horizontal(occurrence_slots[i]),
            Self::Filtered(i) => Self::Filtered(occurrence_slots[i]),
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScratchExtent {
    pub snapshot: (u32, u32),
    pub filtered: (u32, u32),
}

impl ScratchExtent {
    pub(super) fn from_params(params: &FrostedGlassParams) -> Self {
        Self {
            snapshot: (params.snapshot[2], params.snapshot[3]),
            filtered: (params.filtered_domain[2], params.filtered_domain[3]),
        }
    }

    fn merged(self, other: Self) -> Self {
        Self {
            snapshot: (self.snapshot.0.max(other.snapshot.0), self.snapshot.1.max(other.snapshot.1)),
            filtered: (self.filtered.0.max(other.filtered.0), self.filtered.1.max(other.filtered.1)),
        }
    }

    pub(super) fn contains(self, required: Self) -> bool {
        self.merged(required) == self
    }

    pub(super) fn rounded(self, limit: u32) -> Self {
        let round = |extent: u32| extent.div_ceil(32).checked_mul(32).unwrap_or(limit).min(limit);
        Self {
            snapshot: (round(self.snapshot.0), round(self.snapshot.1)),
            filtered: (round(self.filtered.0), round(self.filtered.1)),
        }
    }

    pub(super) fn texture_bytes(self) -> Option<u64> {
        // Snapshot and horizontal storage share an extent. The filtered target has its own extent.
        attachment_bytes(self.snapshot, 12)?.checked_add(attachment_bytes(self.filtered, 8)?)
    }
}

struct ScratchGroup {
    extent:      ScratchExtent,
    occurrences: Vec<usize>,
    bytes:       u64,
}

// Choose the highest nonnegative saving. Group order keeps the first pair visited on a tie.
fn group_scratch(extents: impl Iterator<Item = (usize, ScratchExtent)>) -> Option<Vec<ScratchGroup>> {
    let mut groups = extents
        .map(|(index, extent)| {
            Some(ScratchGroup {
                extent,
                occurrences: vec![index],
                bytes: extent.texture_bytes()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;

    loop {
        let mut best: Option<(u64, usize, usize, ScratchExtent, u64)> = None;
        for (i, a) in groups.iter().enumerate() {
            for (j, b) in groups.iter().enumerate().skip(i + 1) {
                let extent = a.extent.merged(b.extent);
                let Some(bytes) = extent.texture_bytes() else { continue };
                let combined = a.bytes.checked_add(b.bytes)?;
                if let Some(saved) = combined.checked_sub(bytes)
                    && best.is_none_or(|(previous, ..)| saved > previous)
                {
                    best = Some((saved, i, j, extent, bytes));
                }
            }
        }

        let Some((_, i, j, extent, bytes)) = best else { break };
        let removed = groups.remove(j);
        groups[i].occurrences.extend(removed.occurrences);
        groups[i].extent = extent;
        groups[i].bytes = bytes;
    }

    Some(groups)
}

fn attachment_bytes(size: (u32, u32), bytes_per_pixel: u64) -> Option<u64> {
    u64::from(size.0).checked_mul(u64::from(size.1))?.checked_mul(bytes_per_pixel)
}

fn allocation_bytes(size: (u32, u32), scratch: &[ScratchExtent], occurrence_count: usize, bloom: Option<&BloomPlan>) -> Option<u64> {
    // Charge one accumulator and one uniform per occurrence plus the terminal uniform.
    let uniforms = (occurrence_count as u64)
        .checked_add(1)?
        .checked_mul(std::mem::size_of::<FrostedGlassParams>() as u64)?;
    let mut bytes = attachment_bytes(size, 4)?.checked_add(uniforms)?;
    for extent in scratch {
        bytes = bytes.checked_add(extent.texture_bytes()?)?;
    }

    if let Some(bloom) = bloom {
        bytes = bytes.checked_add(bloom.bytes()?)?;
    }

    Some(bytes)
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Filter {
    Horizontal,
    Vertical,
    Replace,
    Terminal,
    Bloom(BloomStage),
}

// Logical attachments keep their exact regions and distinct writers.
// Check physical aliases against the completed graph order.
pub(crate) struct FrostedSurfacePlan {
    pub topology:       RenderGraphTopology,
    pub output:         AttachmentHandle,
    pub occurrences:    Vec<Occurrence>,
    pub(crate) bloom:   Option<BloomPlan>,
    pub(super) roles:   HashMap<AttachmentHandle, PhysicalRole>,
    pub(super) groups:  Vec<(BufferHandle, Filter, usize)>,
    pub(super) scratch: Vec<ScratchExtent>,
    occurrence_group:   Vec<usize>,
    pub size:           (u32, u32),
    pub format:         wgpu::TextureFormat,
    pub minimum_bytes:  u64,
    pub(super) direct:  Option<DirectRestore>,
}

pub(super) struct DirectRestore {
    pub source:  AttachmentHandle,
    pub uniform: BufferHandle,
}

fn attachment(builder: &mut RenderGraphBuilder, format: wgpu::TextureFormat, size: (u32, u32)) -> AttachmentHandle {
    builder.declare_attachment(AttachmentDesc {
        label: "HAL385 logical attachment version",
        size: AttachmentSize::Absolute {
            width:  size.0,
            height: size.1,
        },
        format,
        samples: 1,
        clear_color: None,
        load_op: wgpu::LoadOp::Load,
        store_op: wgpu::StoreOp::Store,
    })
}

fn uniform(builder: &mut RenderGraphBuilder) -> BufferHandle {
    builder.declare_buffer(BufferDesc {
        label: "HAL385 immutable occurrence",
        size:  std::mem::size_of::<super::FrostedGlassParams>() as u64,
        usage: wgpu::BufferUsages::UNIFORM,
    })
}

fn validate_prefix_schedule(commands: &[SurfaceDrawCommand], cutoff: usize) -> Result<(), Refusal> {
    // Require a MainUnderlay prefix ending at the last FrostedGlass command.
    if cutoff == 0
        || cutoff > commands.len()
        || !matches!(commands[cutoff - 1], SurfaceDrawCommand::FrostedGlass { .. })
        || commands[..cutoff].iter().any(|command| !command.in_main_underlay())
        || commands[cutoff..]
            .iter()
            .any(|command| matches!(command, SurfaceDrawCommand::FrostedGlass { .. }))
    {
        return Err(Refusal::InvalidTarget);
    }

    Ok(())
}

impl FrostedSurfacePlan {
    pub fn new<P: crate::compositor::Contract>(
        draw_plan: &crate::renderer::draw_plan::DrawPlan<P>,
        commands: &[SurfaceDrawCommand],
        occurrences: Vec<Occurrence>,
        bloom: Option<BloomPlan>,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> Result<Self, Refusal> {
        Self::with_prefix(draw_plan, commands, occurrences, bloom, size, format, None)
    }

    pub fn restore_direct<P: crate::compositor::Contract>(
        draw_plan: &crate::renderer::draw_plan::DrawPlan<P>,
        commands: &[SurfaceDrawCommand],
        cutoff: usize,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> Result<Self, Refusal> {
        validate_prefix_schedule(commands, cutoff)?;

        // Seed the terminal pass from the checkpoint and encode the remaining commands there.
        let mut builder = RenderGraphBuilder::new();
        let source = attachment(&mut builder, format, size);
        let output = attachment(&mut builder, format, size);
        let group = uniform(&mut builder);
        builder.add_pass(
            RenderPassNode::new(
                "frost_prefix_direct",
                Box::new(DirectTerminal {
                    seed:   FilterPass {
                        output,
                        group,
                        filter: Filter::Terminal,
                        viewport: [0, 0, size.0, size.1],
                        scissor: None,
                    },
                    suffix: cutoff..commands.len(),
                }),
            )
            .read(ResourceRef::Attachment(source))
            .read(ResourceRef::Buffer(group))
            .write(ResourceRef::Attachment(output)),
        );

        Ok(Self {
            topology: builder.build(draw_plan).map_err(Refusal::Graph)?,
            output,
            occurrences: Vec::new(),
            bloom: None,
            roles: HashMap::from([(source, PhysicalRole::CheckpointSource), (output, PhysicalRole::Terminal)]),
            groups: vec![(group, Filter::Terminal, 0)],
            scratch: Vec::new(),
            occurrence_group: Vec::new(),
            size,
            format,
            // The selected checkpoint's resident charge includes its binding and uniform.
            minimum_bytes: 0,
            direct: Some(DirectRestore { source, uniform: group }),
        })
    }

    pub fn with_prefix<P: crate::compositor::Contract>(
        draw_plan: &crate::renderer::draw_plan::DrawPlan<P>,
        commands: &[SurfaceDrawCommand],
        mut occurrences: Vec<Occurrence>,
        bloom: Option<BloomPlan>,
        size: (u32, u32),
        format: wgpu::TextureFormat,
        prefix: Option<super::prefix::PrefixAction>,
    ) -> Result<Self, Refusal> {
        use super::prefix::PrefixAction;

        if let Some(action) = prefix {
            if bloom.is_some() {
                return Err(Refusal::InvalidTarget);
            }

            validate_prefix_schedule(commands, action.cutoff())?;
            if matches!(action, PrefixAction::Restore(_)) {
                occurrences.clear();
            }
        }

        let overflow = Refusal::ResourceBudget {
            required_bytes: u64::MAX,
            limit_bytes:    super::PLAN_BUDGET,
        };

        // Batching sorts primitives by draw key. Group ties use their original
        // ordinals while retaining the original plan's occurrence indices.
        let mut order = (0..occurrences.len()).collect::<Vec<_>>();
        order.sort_unstable_by_key(|&index| occurrences[index].ordinal);
        let scratch_groups =
            group_scratch(order.into_iter().map(|index| (index, ScratchExtent::from_params(&occurrences[index].params)))).ok_or_else(|| overflow.clone())?;

        let mut occurrence_group = vec![0; occurrences.len()];
        let scratch: Vec<_> = scratch_groups
            .into_iter()
            .enumerate()
            .map(|(group, entry)| {
                for occurrence in entry.occurrences {
                    occurrence_group[occurrence] = group;
                }
                entry.extent
            })
            .collect();
        let minimum_bytes = allocation_bytes(size, &scratch, occurrences.len(), bloom.as_ref()).ok_or(overflow)?;

        // Build distinct logical attachment versions while assigning their backing roles.
        let mut b = RenderGraphBuilder::new();
        let mut roles = HashMap::new();
        let mut groups = Vec::new();
        let mut previous = None;
        let mut version = None;
        let mut segment = 0usize;
        let mut prefix_copies = 0;

        // Restore the checkpoint into the first accumulator version before walking the suffix.
        if matches!(prefix, Some(PrefixAction::Restore(_))) {
            let source = attachment(&mut b, format, size);
            roles.insert(source, PhysicalRole::CheckpointSource);
            let destination = attachment(&mut b, format, size);
            roles.insert(destination, PhysicalRole::Accumulator);
            previous = Some(
                b.add_pass(
                    RenderPassNode::new(
                        "frost_prefix_restore",
                        Box::new(CopySnapshot {
                            source,
                            destination,
                            roi: [0, 0, size.0, size.1],
                        }),
                    )
                    .read(ResourceRef::Attachment(source))
                    .write(ResourceRef::Attachment(destination)),
                ),
            );
            version = Some(destination);
            prefix_copies += 1;
        }

        // Walk each scope in order, splitting its ranges at FrostedGlass and Bloom markers.
        for scope in [PassDrawScope::MainUnderlay, PassDrawScope::Overlay] {
            let mut start = if scope == PassDrawScope::MainUnderlay {
                match prefix {
                    Some(PrefixAction::Restore(end)) => end,
                    _ => 0,
                }
            } else {
                0
            };

            let markers: Vec<_> = commands
                .iter()
                .enumerate()
                .filter_map(|(i, c)| {
                    if !scope.contains_command(c) {
                        return None;
                    }
                    let frost = match c {
                        SurfaceDrawCommand::FrostedGlass { ordinal, .. } => occurrences.iter().position(|o| o.ordinal == *ordinal),
                        _ => None,
                    };
                    let blooms = bloom.as_ref().is_some_and(|b| b.command == i);
                    (frost.is_some() || blooms).then_some((i, frost, blooms))
                })
                .collect();

            for (at, index, blooms) in markers.iter().copied().chain(std::iter::once((commands.len(), None, false))) {
                // An analytic source is drawn by the normal range. A Frosted
                // source is instead completed by its replacement below.
                let end = at + usize::from(blooms && index.is_none());
                let out = attachment(&mut b, format, size);
                roles.insert(out, PhysicalRole::Accumulator);
                let first = version.is_none();
                let mut pass = RenderPassNode::new(
                    SEGMENTS[segment],
                    Box::new(NormalSegment {
                        output: out,
                        range: start..end,
                        scope,
                        clear: first,
                    }),
                )
                .write(ResourceRef::Attachment(out));
                if let Some(old) = version {
                    pass = pass.read(ResourceRef::Attachment(old));
                }
                if let Some(dep) = previous {
                    pass = pass.depends_on(dep);
                }
                previous = Some(b.add_pass(pass));
                version = Some(out);
                segment += 1;

                if let Some(n) = index {
                    let p = &occurrences[n].params;
                    let s = (p.snapshot[2], p.snapshot[3]);
                    let v = (p.filtered_domain[2], p.filtered_domain[3]);
                    let snapshot = attachment(&mut b, format, s);
                    roles.insert(snapshot, PhysicalRole::Snapshot(n));
                    let hx = attachment(&mut b, wgpu::TextureFormat::Rgba16Float, s);
                    roles.insert(hx, PhysicalRole::Horizontal(n));
                    let filtered = attachment(&mut b, wgpu::TextureFormat::Rgba16Float, v);
                    roles.insert(filtered, PhysicalRole::Filtered(n));

                    // Copy the captured ROI into the zero-based snapshot.
                    let copy = b.add_pass(
                        RenderPassNode::new(
                            COPIES[n],
                            Box::new(CopySnapshot {
                                source:      out,
                                destination: snapshot,
                                roi:         p.snapshot,
                            }),
                        )
                        .read(ResourceRef::Attachment(out))
                        .write(ResourceRef::Attachment(snapshot))
                        .depends_on(previous.unwrap()),
                    );

                    // Filter the snapshot horizontally, then filter that output vertically.
                    let hgroup = uniform(&mut b);
                    groups.push((hgroup, Filter::Horizontal, n));
                    let horizontal = b.add_pass(
                        RenderPassNode::new(
                            HORIZONTAL[n],
                            Box::new(FilterPass {
                                output:   hx,
                                group:    hgroup,
                                filter:   Filter::Horizontal,
                                viewport: [0, 0, s.0, s.1],
                                scissor:  None,
                            }),
                        )
                        .read(ResourceRef::Attachment(snapshot))
                        .read(ResourceRef::Buffer(hgroup))
                        .write(ResourceRef::Attachment(hx))
                        .depends_on(copy),
                    );

                    let vgroup = uniform(&mut b);
                    groups.push((vgroup, Filter::Vertical, n));
                    let vertical = b.add_pass(
                        RenderPassNode::new(
                            VERTICAL[n],
                            Box::new(FilterPass {
                                output:   filtered,
                                group:    vgroup,
                                filter:   Filter::Vertical,
                                viewport: [0, 0, v.0, v.1],
                                scissor:  None,
                            }),
                        )
                        .read(ResourceRef::Attachment(hx))
                        .read(ResourceRef::Buffer(vgroup))
                        .write(ResourceRef::Attachment(filtered))
                        .depends_on(horizontal),
                    );

                    // Write the replacement to a new logical accumulator version.
                    let replaced = attachment(&mut b, format, size);
                    roles.insert(replaced, PhysicalRole::Accumulator);
                    let rgroup = uniform(&mut b);
                    groups.push((rgroup, Filter::Replace, n));
                    previous = Some(
                        b.add_pass(
                            RenderPassNode::new(
                                REPLACE[n],
                                Box::new(FilterPass {
                                    output:   replaced,
                                    group:    rgroup,
                                    filter:   Filter::Replace,
                                    viewport: p.visible,
                                    scissor:  None,
                                }),
                            )
                            .read(ResourceRef::Attachment(snapshot))
                            .read(ResourceRef::Attachment(filtered))
                            .read(ResourceRef::Attachment(out))
                            .read(ResourceRef::Buffer(rgroup))
                            .write(ResourceRef::Attachment(replaced))
                            .depends_on(vertical),
                        ),
                    );
                    version = Some(replaced);

                    // Capture the full replaced accumulator at the requested cutoff.
                    if prefix == Some(PrefixAction::Capture(at + 1)) {
                        let destination = attachment(&mut b, format, size);
                        roles.insert(destination, PhysicalRole::CheckpointDestination);
                        previous = Some(
                            b.add_pass(
                                RenderPassNode::new(
                                    "frost_prefix_capture",
                                    Box::new(CopySnapshot {
                                        source: replaced,
                                        destination,
                                        roi: [0, 0, size.0, size.1],
                                    }),
                                )
                                .read(ResourceRef::Attachment(replaced))
                                .write(ResourceRef::Attachment(destination))
                                .depends_on(previous.unwrap()),
                            ),
                        );
                        prefix_copies += 1;
                    }
                }

                // Run the Bloom stages in order and carry forward their composite accumulator.
                if blooms {
                    let selected = bloom.as_ref().expect("qualified Bloom marker");
                    let regions = selected.regions();
                    let mut input = None;
                    let old = version.unwrap();

                    for stage in BloomStage::ALL {
                        let i = stage as usize;
                        let composite = stage == BloomStage::Composite;
                        let (output, viewport) = if composite {
                            let output = attachment(&mut b, format, size);
                            roles.insert(output, PhysicalRole::Accumulator);
                            (output, selected.composite.output_roi)
                        } else {
                            let [_, _, w, h] = regions[i];
                            let output = attachment(&mut b, HDR_FORMAT, (w, h));
                            roles.insert(output, PhysicalRole::Bloom(i));
                            (output, [0, 0, w, h])
                        };

                        let group = b.declare_buffer(BufferDesc {
                            label: stage.name(),
                            size:  if stage == BloomStage::Source { selected.source_stride } else { stage.uniform_size() },
                            usage: wgpu::BufferUsages::UNIFORM,
                        });
                        let filter = Filter::Bloom(stage);
                        groups.push((group, filter, 0));

                        let mut pass = RenderPassNode::new(
                            stage.name(),
                            Box::new(FilterPass {
                                output,
                                group,
                                filter,
                                viewport,
                                scissor: composite.then_some(selected.scissor),
                            }),
                        )
                        .read(ResourceRef::Buffer(group))
                        .write(ResourceRef::Attachment(output))
                        .depends_on(previous.unwrap());

                        if let Some(input) = input {
                            pass = pass.read(ResourceRef::Attachment(input));
                        }
                        if composite {
                            // The previous physical A is loaded as an attachment.
                            // This dependency does not bind it as a shader input.
                            pass = pass.read(ResourceRef::Attachment(old));
                            version = Some(output);
                        }
                        previous = Some(b.add_pass(pass));
                        input = Some(output);
                    }
                }

                if at == commands.len() {
                    break;
                }
                start = at + 1;
            }
        }

        // Read the final accumulator version into the terminal attachment.
        let output = attachment(&mut b, format, size);
        roles.insert(output, PhysicalRole::Terminal);
        let group = uniform(&mut b);
        groups.push((group, Filter::Terminal, 0));
        b.add_pass(
            RenderPassNode::new(
                "frost_terminal",
                Box::new(FilterPass {
                    output,
                    group,
                    filter: Filter::Terminal,
                    viewport: [0, 0, size.0, size.1],
                    scissor: None,
                }),
            )
            .read(ResourceRef::Attachment(version.unwrap()))
            .read(ResourceRef::Buffer(group))
            .write(ResourceRef::Attachment(output))
            .depends_on(previous.unwrap()),
        );

        let topology = b.build(draw_plan).map_err(Refusal::Graph)?;
        // Every pass is in the unique dependency chain. Aliasing A never changes
        // graph writer identity or introduces a future-writer dependency cycle.
        if topology.passes_in_order().count() != segment + (occurrences.len() + usize::from(bloom.is_some())) * 4 + 1 + prefix_copies {
            return Err(Refusal::Graph(GraphError::DuplicatePassName { name: "frost chain" }));
        }

        Ok(Self {
            topology,
            output,
            occurrences,
            bloom,
            roles,
            groups,
            scratch,
            occurrence_group,
            size,
            format,
            minimum_bytes,
            direct: None,
        })
    }

    pub(super) fn allocation_bytes(&self, scratch: &[ScratchExtent]) -> Option<u64> {
        allocation_bytes(self.size, scratch, self.occurrences.len(), self.bloom.as_ref())
    }

    pub(super) fn validate_scratch_slots(&self, capacity: &[ScratchExtent], group_slots: &[usize]) -> Result<Vec<usize>, Refusal> {
        if group_slots.len() != self.scratch.len() {
            return Err(Refusal::InvalidTarget);
        }

        // Each scratch group needs a distinct slot that contains its required extent.
        let mut used = vec![false; capacity.len()];
        for (&slot, &required) in group_slots.iter().zip(&self.scratch) {
            if !capacity.get(slot).is_some_and(|extent| extent.contains(required)) || used[slot] {
                return Err(Refusal::InvalidTarget);
            }
            used[slot] = true;
        }

        // Resolve occurrence slots before proving their lifetimes against the topology.
        let occurrence_slots = self.occurrence_group.iter().map(|&group| group_slots[group]).collect::<Vec<_>>();
        validate_alias_order(&self.topology, &self.roles, &occurrence_slots).map_err(Refusal::Graph)?;

        Ok(occurrence_slots)
    }
}

// Check physical slot lifetimes against completed pass order (HAL385 §§8.5, 13.1).
fn validate_alias_order(topology: &RenderGraphTopology, roles: &HashMap<AttachmentHandle, PhysicalRole>, occurrence_slots: &[usize]) -> Result<(), GraphError> {
    let mut lifetimes: HashMap<_, Option<(usize, usize)>> = roles
        .iter()
        .filter(|(_, role)| !matches!(role, PhysicalRole::Bloom(_) | PhysicalRole::Terminal | PhysicalRole::CheckpointSource))
        .map(|(&handle, _)| (handle, None))
        .collect();

    // Visit each pass's reads before its writes when recording logical lifetimes.
    for (index, pass) in topology.passes_in_order().enumerate() {
        for resource in &pass.reads {
            if let ResourceRef::Attachment(handle) = resource
                && let Some(lifetime) = lifetimes.get_mut(handle)
            {
                let Some((_, last_use)) = lifetime else {
                    return Err(GraphError::CycleDetected {
                        path: vec!["HAL385 read before logical write"],
                    });
                };
                *last_use = index;
            }
        }

        for resource in &pass.writes {
            if let ResourceRef::Attachment(handle) = resource
                && roles.get(handle) == Some(&PhysicalRole::CheckpointSource)
            {
                return Err(GraphError::CycleDetected {
                    path: vec!["HAL385 immutable checkpoint source"],
                });
            }

            if let ResourceRef::Attachment(handle) = resource
                && let Some(lifetime) = lifetimes.get_mut(handle)
                && lifetime.replace((index, index)).is_some()
            {
                return Err(GraphError::CycleDetected {
                    path: vec!["HAL385 single-writer version"],
                });
            }
        }
    }

    // Group logical lifetimes by the physical slot they resolve to.
    let mut slots: HashMap<_, Vec<_>> = HashMap::new();
    for (handle, lifetime) in lifetimes {
        let Some(lifetime) = lifetime else {
            return Err(GraphError::CycleDetected {
                path: vec!["HAL385 single-writer version"],
            });
        };
        let slot = roles[&handle].in_scratch_slot(occurrence_slots);
        slots.entry(slot).or_default().push(lifetime);
    }

    for (role, versions) in &mut slots {
        // An accumulator writer may Load the previous A version in the same
        // pass. A scratch writer must strictly follow every previous reader.
        versions.sort_unstable();
        if versions
            .windows(2)
            .any(|v| v[0].1 > v[1].0 || (*role != PhysicalRole::Accumulator && v[0].1 == v[1].0))
        {
            return Err(GraphError::CycleDetected {
                path: vec!["HAL385 reader before physical overwrite"],
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::render_graph::RenderPassNodeId;

    #[test]
    fn frosted_normal_segment_admission_intersects_the_selected_range() {
        use crate::renderer::render_graph::passes::pipeline_dispatch::admitted_command_range;

        assert_eq!(admitted_command_range(&(0..0), &(0..4)), None);
        assert_eq!(admitted_command_range(&(0..4), &(4..8)), None);
        assert_eq!(admitted_command_range(&(4..8), &(0..4)), None);
        assert_eq!(admitted_command_range(&(2..6), &(0..4)), Some(2..4));
        assert_eq!(admitted_command_range(&(2..6), &(4..8)), Some(4..6));
        assert_eq!(admitted_command_range(&(0..8), &(2..6)), Some(2..6));
        assert_eq!(admitted_command_range(&(2..6), &(0..8)), Some(2..6));
    }

    #[test]
    fn frosted_glass_scratch_groups_preserve_cost_and_break_ties_in_occurrence_order() {
        let extent = |size| ScratchExtent {
            snapshot: size,
            filtered: size,
        };
        let wide = extent((64, 16));
        let tall = extent((16, 64));
        let small = extent((16, 16));
        let groups = group_scratch([wide, tall, small].into_iter().enumerate()).unwrap();
        assert_eq!(groups.len(), 2, "a wide/tall bounding box would raise cost");
        assert_eq!(groups[0].occurrences, [0, 2], "equal savings favor the earliest pair");
        assert_eq!(groups[1].occurrences, [1]);
        assert_eq!(groups[0].extent, wide);
        assert_eq!(groups[1].extent, tall);
        let equal = group_scratch([extent((16, 8)), extent((8, 16))].into_iter().enumerate()).unwrap();
        assert_eq!(equal.len(), 1, "zero savings permit a merge");
        assert_eq!(equal[0].extent, small);
    }

    #[test]
    fn frosted_glass_scratch_checks_the_selected_slot_at_the_next_writer() {
        let first = AttachmentHandle(0);
        let next = AttachmentHandle(1);
        let pass = |name, output| {
            RenderPassNode::new(
                name,
                Box::new(NormalSegment {
                    output,
                    range: 0..0,
                    scope: PassDrawScope::MainUnderlay,
                    clear: false,
                }),
            )
        };
        let topology = RenderGraphTopology {
            passes:       vec![
                pass("first", first).write(ResourceRef::Attachment(first)),
                pass("overwrite", next)
                    .read(ResourceRef::Attachment(first))
                    .write(ResourceRef::Attachment(next)),
            ],
            sorted_order: vec![RenderPassNodeId(0), RenderPassNodeId(1)],
            resources:    Vec::new(),
        };
        let scratch = HashMap::from([(first, PhysicalRole::Snapshot(0)), (next, PhysicalRole::Snapshot(1))]);
        validate_alias_order(&topology, &scratch, &[0, 1]).unwrap();
        assert!(matches!(validate_alias_order(&topology, &scratch, &[0, 0]), Err(GraphError::CycleDetected { .. })));
        let accumulator = HashMap::from([(first, PhysicalRole::Accumulator), (next, PhysicalRole::Accumulator)]);
        validate_alias_order(&topology, &accumulator, &[]).unwrap();
    }
}

struct NormalSegment {
    output: AttachmentHandle,
    range:  Range<usize>,
    scope:  PassDrawScope,
    clear:  bool,
}

impl PassExecutor for NormalSegment {
    fn execute(&self, c: &mut PassContext<'_>) -> Result<(), PassExecutionError> {
        let view = c
            .resources
            .get_attachment(self.output)
            .ok_or(PassExecutionError::missing_attachment(c.pass_name, self.output))?;

        // A clear segment still runs when its scoped command range is empty.
        if !self.clear
            && !c
                .draw_data
                .draw_ranges
                .for_scope(self.scope)
                .any(|admitted| super::super::render_graph::passes::pipeline_dispatch::admitted_command_range(&self.range, admitted).is_some())
        {
            return Ok(());
        }

        let color = c.constants.clear_color;
        let mut p = c.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label:                    Some(c.pass_name),
            color_attachments:        &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load:  if self.clear {
                        wgpu::LoadOp::Clear(wgpu::Color {
                            r: color.r as f64,
                            g: color.g as f64,
                            b: color.b as f64,
                            a: color.a as f64,
                        })
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes:         None,
            multiview_mask:           None,
            occlusion_query_set:      None,
        });

        super::super::render_graph::passes::pipeline_dispatch::encode_draw_commands_range_for_scope(
            &mut p,
            c.constants,
            c.draw_data,
            c.render_resources,
            c.buffers,
            self.scope,
            self.range.clone(),
        );

        Ok(())
    }
}

struct CopySnapshot {
    source:      AttachmentHandle,
    destination: AttachmentHandle,
    roi:         [u32; 4],
}

impl PassExecutor for CopySnapshot {
    fn execute(&self, c: &mut PassContext<'_>) -> Result<(), PassExecutionError> {
        let resources = &c
            .resources
            .frosted
            .as_ref()
            .ok_or(PassExecutionError::missing_attachment(c.pass_name, self.source))?;
        let source = resources
            .textures
            .get(&self.source)
            .ok_or(PassExecutionError::missing_attachment(c.pass_name, self.source))?;
        let destination = resources
            .textures
            .get(&self.destination)
            .ok_or(PassExecutionError::missing_attachment(c.pass_name, self.destination))?;

        // Copy from the captured ROI to the destination origin.
        c.encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture:   source,
                mip_level: 0,
                origin:    wgpu::Origin3d {
                    x: self.roi[0],
                    y: self.roi[1],
                    z: 0,
                },
                aspect:    wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture:   destination,
                mip_level: 0,
                origin:    wgpu::Origin3d::ZERO,
                aspect:    wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width:                 self.roi[2],
                height:                self.roi[3],
                depth_or_array_layers: 1,
            },
        );

        Ok(())
    }
}

struct FilterPass {
    output:   AttachmentHandle,
    group:    BufferHandle,
    filter:   Filter,
    viewport: [u32; 4],
    scissor:  Option<[u32; 4]>,
}

impl PassExecutor for FilterPass {
    fn execute(&self, c: &mut PassContext<'_>) -> Result<(), PassExecutionError> {
        self.encode(c, None)
    }
}

struct DirectTerminal {
    seed:   FilterPass,
    suffix: Range<usize>,
}

impl PassExecutor for DirectTerminal {
    fn execute(&self, c: &mut PassContext<'_>) -> Result<(), PassExecutionError> {
        self.seed.encode(c, Some(&self.suffix))
    }
}

impl FilterPass {
    fn encode(&self, c: &mut PassContext<'_>, suffix: Option<&Range<usize>>) -> Result<(), PassExecutionError> {
        let view = c
            .resources
            .get_attachment(self.output)
            .ok_or(PassExecutionError::missing_attachment(c.pass_name, self.output))?;
        let r = c
            .resources
            .frosted
            .as_ref()
            .ok_or(PassExecutionError::missing_buffer(c.pass_name, self.group))?;
        let group = r.groups.get(&self.group).ok_or(PassExecutionError::missing_buffer(c.pass_name, self.group))?;
        let pipeline = match self.filter {
            Filter::Horizontal => &r.pipelines.horizontal,
            Filter::Vertical => &r.pipelines.vertical,
            Filter::Replace => &r.pipelines.replace,
            Filter::Terminal => &r.pipelines.terminal,
            Filter::Bloom(stage) => r.bloom.as_ref().ok_or(PassExecutionError::missing_buffer(c.pass_name, self.group))?.get(stage),
        };

        // Replace and Bloom Composite load the attachment. Other filter passes clear to transparent.
        let mut p = c.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label:                    Some(c.pass_name),
            color_attachments:        &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load:  if matches!(self.filter, Filter::Replace | Filter::Bloom(BloomStage::Composite)) {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes:         None,
            multiview_mask:           None,
            occlusion_query_set:      None,
        });

        p.set_pipeline(pipeline);
        p.set_bind_group(0, c.render_resources.rect_globals_bind_group, &[c.draw_data.target.globals_offset]);
        let offsets: &[u32] = if matches!(self.filter, Filter::Bloom(BloomStage::Source)) { &[0] } else { &[] };
        p.set_bind_group(1, group, offsets);

        let v = self.viewport;
        p.set_viewport(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32, 0.0, 1.0);
        let [x, y, w, h] = self.scissor.unwrap_or(v);
        p.set_scissor_rect(x, y, w, h);
        p.draw(0..3, 0..1);

        // Continue with the remaining underlay and the overlay in the same seeded pass.
        if let Some(suffix) = suffix {
            use crate::renderer::render_graph::passes::pipeline_dispatch::encode_draw_commands_range_for_scope;
            for (scope, range) in [(PassDrawScope::MainUnderlay, suffix.clone()), (PassDrawScope::Overlay, 0..suffix.end)] {
                encode_draw_commands_range_for_scope(&mut p, c.constants, c.draw_data, c.render_resources, c.buffers, scope, range);
            }
        }

        Ok(())
    }
}
