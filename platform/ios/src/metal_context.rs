//! Native Metal device and command-queue ownership for iOS.

use std::fmt;

/// Failures that can occur while initializing or using the native Metal context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalContextError {
    /// The system did not provide a default Metal device.
    DeviceUnavailable,
    /// The selected Metal device could not create a command queue.
    CommandQueueUnavailable,
    /// The command queue could not allocate a command buffer.
    CommandBufferUnavailable,
}

impl fmt::Display for MetalContextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceUnavailable => {
                formatter.write_str("the system does not provide a Metal device")
            }
            Self::CommandQueueUnavailable => {
                formatter.write_str("the Metal device could not create a command queue")
            }
            Self::CommandBufferUnavailable => {
                formatter.write_str("the Metal command queue could not create a command buffer")
            }
        }
    }
}

impl std::error::Error for MetalContextError {}

#[cfg(target_os = "ios")]
mod ios {
    use super::MetalContextError;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLCommandBuffer, MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice,
    };

    /// Owns the retained system Metal device and its command queue.
    ///
    /// This context does not create a layer, pipeline, drawable, or encoder,
    /// and does not submit GPU work. Callers must serialize renderer operations.
    pub struct MetalContext {
        device: Retained<ProtocolObject<dyn MTLDevice>>,
        command_queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    }

    impl MetalContext {
        /// Creates a context using the system's default Metal device.
        pub fn new() -> Result<Self, MetalContextError> {
            let device =
                MTLCreateSystemDefaultDevice().ok_or(MetalContextError::DeviceUnavailable)?;
            let command_queue = device
                .newCommandQueue()
                .ok_or(MetalContextError::CommandQueueUnavailable)?;

            Ok(Self {
                device,
                command_queue,
            })
        }

        /// Returns the retained Metal device as a borrowed protocol object.
        #[must_use]
        pub fn device(&self) -> &ProtocolObject<dyn MTLDevice> {
            &self.device
        }

        /// Returns the retained Metal command queue as a borrowed protocol object.
        #[must_use]
        pub fn command_queue(&self) -> &ProtocolObject<dyn MTLCommandQueue> {
            &self.command_queue
        }

        /// Creates a retained command buffer without submitting it.
        ///
        /// The caller owns the returned buffer and must either encode and submit
        /// it in a later renderer slice or release it promptly. Do not keep
        /// uncommitted command buffers alive across frames.
        pub fn create_command_buffer(
            &self,
        ) -> Result<Retained<ProtocolObject<dyn MTLCommandBuffer>>, MetalContextError> {
            self.command_queue
                .commandBuffer()
                .ok_or(MetalContextError::CommandBufferUnavailable)
        }
    }
}

#[cfg(target_os = "ios")]
pub use ios::MetalContext;

#[cfg(test)]
mod tests {
    use super::MetalContextError;

    #[test]
    fn initialization_errors_have_actionable_messages() {
        assert_eq!(
            MetalContextError::DeviceUnavailable.to_string(),
            "the system does not provide a Metal device"
        );
        assert_eq!(
            MetalContextError::CommandQueueUnavailable.to_string(),
            "the Metal device could not create a command queue"
        );
        assert_eq!(
            MetalContextError::CommandBufferUnavailable.to_string(),
            "the Metal command queue could not create a command buffer"
        );
    }
}
