//! Logical resource declarations and graph-local references (SPEC-HAL-084).
//!
//! Descriptors record requested resource properties and attachment operations.
//! The current graph compile step receives attachment views from its caller
//! and starts with an empty buffer map.

use wgpu::TextureFormat;

/// A graph-local identifier issued by the builder for an attachment declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttachmentHandle(pub(crate) u32);

/// A graph-local identifier issued by the builder for a buffer declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferHandle(pub(crate) u32);

/// A reference to a declared resource for graph dependency tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceRef {
    /// An attachment dependency identified by its graph-local handle.
    Attachment(AttachmentHandle),

    /// A buffer dependency identified by its graph-local handle.
    Buffer(BufferHandle),
}

/// Requested texture properties and pass operations for a logical attachment.
#[derive(Debug, Clone)]
pub struct AttachmentDesc {
    /// Static debug label for the attachment.
    pub label: &'static str,

    /// Requested dimensions, fixed or relative to the swapchain extent.
    pub size: AttachmentSize,

    /// Requested texture format.
    pub format: TextureFormat,

    /// Requested sample count. A count of 1 is single-sampled.
    pub samples: u32,

    /// Optional clear-color metadata stored separately from `load_op`.
    pub clear_color: Option<wgpu::Color>,

    /// Explicit load operation, including its own clear color for `Clear`.
    pub load_op: wgpu::LoadOp<wgpu::Color>,

    /// Explicit store operation for the attachment contents.
    pub store_op: wgpu::StoreOp,
}

/// Raw size request for a logical attachment.
#[derive(Debug, Clone, Copy)]
pub enum AttachmentSize {
    /// A request for fixed pixel dimensions.
    Absolute {
        /// Requested width in pixels.
        width: u32,

        /// Requested height in pixels.
        height: u32,
    },

    /// A request with independent factors relative to the swapchain extent.
    SwapchainRelative {
        /// Requested width as a factor of the swapchain width.
        factor_x: f32,

        /// Requested height as a factor of the swapchain height.
        factor_y: f32,
    },
}

impl AttachmentSize {
    /// Swapchain-relative request with both factors set to `1.0`.
    pub const SWAPCHAIN_FULL: Self = Self::SwapchainRelative { factor_x: 1.0, factor_y: 1.0 };
}

/// Requested capacity and usage for a logical buffer.
#[derive(Debug, Clone)]
pub struct BufferDesc {
    /// Static debug label for the buffer.
    pub label: &'static str,

    /// Requested capacity in bytes.
    pub size: u64,

    /// Requested buffer usage flags.
    pub usage: wgpu::BufferUsages,
}

/// Stored configuration for a declared graph resource.
#[derive(Debug, Clone)]
pub enum ResourceDescriptor {
    /// An attachment's requested texture properties and pass operations.
    Attachment(AttachmentDesc),

    /// A buffer's requested capacity and usage flags.
    Buffer(BufferDesc),
}
