//! Native Metal device and command-queue ownership for iOS.

use std::fmt;

/// Failures that can occur while initializing the native Metal context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalContextError {
    /// The system did not provide a default Metal device.
    DeviceUnavailable,
    /// The selected Metal device could not create a command queue.
    CommandQueueUnavailable,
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
        }
    }
}

impl std::error::Error for MetalContextError {}

#[cfg(target_os = "ios")]
mod ios {
    use super::MetalContextError;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice};

    /// Owns the retained system Metal device and its command queue.
    ///
    /// This context does not create a layer, pipeline, drawable, command buffer,
    /// or submit GPU work. Callers must serialize future renderer operations.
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
    }
}
