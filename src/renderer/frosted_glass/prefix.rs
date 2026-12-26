//! Exact, bounded CPU evidence for HAL385 §14. No GPU handles or hash-based hits.
use crate::renderer::batcher::DrawBatchKey;

pub(crate) const WITNESS_LIMIT: usize = 1024 * 1024;

// Compare the backing minimum against both budgets, with checkpoints in the plan sum
// and unavailable storage in the resident sum.
pub(crate) fn prefix_admission(backing_minimum: u64, checkpoints: u64, resident_unavailable: u64) -> bool {
    backing_minimum.checked_add(checkpoints).is_some_and(|n| n <= super::PLAN_BUDGET)
        && resident_unavailable.checked_add(backing_minimum).is_some_and(|n| n <= super::RESIDENT_BUDGET)
}

// The witness retains exact bytes, batch keys, and image identities alongside the target and cutoff.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PrefixWitness {
    pub cutoff: usize,
    pub size:   (u32, u32),
    pub format: wgpu::TextureFormat,
    pub images: Box<[(u64, std::num::NonZeroU64)]>,
    bytes:      Box<[u8]>,
    keys:       Box<[DrawBatchKey]>,
}

pub(crate) struct WitnessBuilder {
    bytes:  Vec<u8>,
    keys:   Vec<DrawBatchKey>,
    images: Vec<(u64, std::num::NonZeroU64)>,
    charge: usize,
}

impl WitnessBuilder {
    pub fn new() -> Self {
        Self {
            bytes:  Vec::new(),
            keys:   Vec::new(),
            images: Vec::new(),
            charge: std::mem::size_of::<PrefixWitness>(),
        }
    }

    fn reserve(&mut self, bytes: usize) -> Option<()> {
        // Store the accumulated charge before testing the limit.
        self.charge = self.charge.checked_add(bytes)?;
        (self.charge <= WITNESS_LIMIT).then_some(())
    }

    pub fn bytes(&mut self, value: &[u8]) -> Option<()> {
        // Reserve the little-endian length prefix and the payload together.
        self.reserve(8usize.checked_add(value.len())?)?;
        self.bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
        self.bytes.extend_from_slice(value);
        Some(())
    }

    pub fn u64(&mut self, value: u64) -> Option<()> {
        self.bytes(&value.to_le_bytes())
    }

    pub fn floats(&mut self, values: &[f32]) -> Option<()> {
        if !values.iter().all(|v| v.is_finite()) {
            return None;
        }
        self.bytes(bytemuck::cast_slice(values))
    }

    pub fn key(&mut self, key: &DrawBatchKey) -> Option<()> {
        // Count the key and its control subtree order data.
        self.reserve(std::mem::size_of::<DrawBatchKey>().checked_add(key.control_subtree_order.as_ref().map_or(0, |m| std::mem::size_of_val(m.as_ref())))?)?;
        self.keys.push(key.clone());
        Some(())
    }

    pub fn image(&mut self, id: u64, generation: std::num::NonZeroU64) -> Option<()> {
        self.reserve(std::mem::size_of::<(u64, std::num::NonZeroU64)>())?;
        // Keep the exact pair and record both values in the byte stream.
        self.images.push((id, generation));
        self.u64(id)?;
        self.u64(generation.get())
    }

    pub fn finish(self, cutoff: usize, size: (u32, u32), format: wgpu::TextureFormat) -> PrefixWitness {
        PrefixWitness {
            cutoff,
            size,
            format,
            images: self.images.into_boxed_slice(),
            bytes: self.bytes.into_boxed_slice(),
            keys: self.keys.into_boxed_slice(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrefixAction {
    Capture(usize),
    Restore(usize),
}

impl PrefixAction {
    pub fn cutoff(self) -> usize {
        match self {
            Self::Capture(end) | Self::Restore(end) => end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frosted_prefix_optional_restore_cannot_displace_current_mandatory_minima() {
        const MIB: u64 = 1024 * 1024;
        // Both ordinary targets fit (120+120). Restoring the first target
        // needs A=100 and the distinct 64 MiB source: 100+120+64 does not fit.
        assert!(prefix_admission(240 * MIB, 0, 0));
        assert!(!prefix_admission(220 * MIB, 64 * MIB, 64 * MIB));
        // Resident floor includes the protected source exactly once. Declining
        // its unencoded read makes that otherwise idle 64 MiB evictable.
        assert!(prefix_admission(128 * MIB, 0, 640 * MIB));
        assert!(!prefix_admission(100 * MIB, 64 * MIB, 704 * MIB));
        assert!(prefix_admission(100 * MIB, 64 * MIB, 640 * MIB));
        assert!(!prefix_admission(128 * MIB, 0, 641 * MIB), "non-reclaimable prior work remains a real refusal");
        assert!(!prefix_admission(u64::MAX, 1, 0));
    }
    #[test]
    fn frosted_prefix_witness_compares_exact_bits_and_bounds_retained_source() {
        let make = |value| {
            let mut proof = WitnessBuilder::new();
            proof.floats(&[value]).unwrap();
            proof.finish(3, (64, 48), wgpu::TextureFormat::Bgra8Unorm)
        };
        assert_ne!(make(0.0), make(-0.0), "no digest or approximate equality");
        assert_eq!(make(1.0), make(1.0));
        let mut proof = WitnessBuilder::new();
        assert!(proof.floats(&[f32::NAN]).is_none());
        let mut proof = WitnessBuilder::new();
        assert!(proof.bytes(&vec![0; WITNESS_LIMIT]).is_none());
    }
}
