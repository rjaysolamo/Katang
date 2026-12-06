//! Minimal runtime-compiled Metal shader library and render pipeline.

use std::fmt;

/// Failures while compiling the initial Metal shader or creating its pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalPipelineError {
    /// Metal could not compile the embedded shader source.
    ShaderLibraryUnavailable,
    /// The embedded library did not contain the required vertex function.
    VertexFunctionUnavailable,
    /// The embedded library did not contain the required fragment function.
    FragmentFunctionUnavailable,
    /// Metal could not create the render pipeline state.
    PipelineUnavailable,
}

impl fmt::Display for MetalPipelineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShaderLibraryUnavailable => {
                formatter.write_str("Metal could not compile the embedded shader library")
            }
            Self::VertexFunctionUnavailable => {
                formatter.write_str("the Metal shader library has no vertex_main function")
            }
            Self::FragmentFunctionUnavailable => {
                formatter.write_str("the Metal shader library has no fragment_main function")
            }
            Self::PipelineUnavailable => {
                formatter.write_str("Metal could not create the render pipeline state")
            }
        }
    }
}

impl std::error::Error for MetalPipelineError {}

#[cfg(target_os = "ios")]
mod ios {
    use super::MetalPipelineError;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::ns_string;
    use objc2_metal::{
        MTLDevice, MTLLibrary, MTLPixelFormat, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    };

    const SHADER_SOURCE: &str = r#"
        #include <metal_stdlib>
        using namespace metal;

        struct KatangVertexInput {
            packed_float2 position;
            packed_float4 color;
        };

        struct KatangVertexOutput {
            float4 position [[position]];
            float4 color;
        };

        vertex KatangVertexOutput vertex_main(
            const device KatangVertexInput *vertices [[buffer(0)]],
            uint vertex_id [[vertex_id]]
        ) {
            KatangVertexOutput output;
            output.position = float4(vertices[vertex_id].position, 0.0, 1.0);
            output.color = vertices[vertex_id].color;
            return output;
        }

        fragment float4 fragment_main(KatangVertexOutput input [[stage_in]]) {
            return input.color;
        }
    "#;

    /// Owns the compiled initial Metal render pipeline state.
    ///
    /// The vertex shader reads packed position/color records from vertex
    /// buffer index zero. Rust-side `MetalVertex` uses the matching C layout.
    pub struct MetalPipeline {
        state: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    }

    impl MetalPipeline {
        /// Compiles the rectangle shaders and creates a BGRA8Unorm pipeline.
        pub fn new(device: &ProtocolObject<dyn MTLDevice>) -> Result<Self, MetalPipelineError> {
            let library = device
                .newLibraryWithSource_options_error(ns_string!(SHADER_SOURCE), None)
                .map_err(|_| MetalPipelineError::ShaderLibraryUnavailable)?;
            let vertex = library
                .newFunctionWithName(ns_string!("vertex_main"))
                .ok_or(MetalPipelineError::VertexFunctionUnavailable)?;
            let fragment = library
                .newFunctionWithName(ns_string!("fragment_main"))
                .ok_or(MetalPipelineError::FragmentFunctionUnavailable)?;

            let descriptor = MTLRenderPipelineDescriptor::new();
            descriptor.setVertexFunction(Some(&vertex));
            descriptor.setFragmentFunction(Some(&fragment));

            let attachments = descriptor.colorAttachments();
            // SAFETY: Metal render pipeline descriptors provide a fixed
            // color-attachment array; attachment zero is always valid.
            let color_attachment = unsafe { attachments.objectAtIndexedSubscript(0) };
            color_attachment.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            color_attachment.setBlendingEnabled(false);

            let state = device
                .newRenderPipelineStateWithDescriptor_error(&descriptor)
                .map_err(|_| MetalPipelineError::PipelineUnavailable)?;

            Ok(Self { state })
        }

        /// Returns the retained pipeline state as a borrowed protocol object.
        #[must_use]
        pub fn state(&self) -> &ProtocolObject<dyn MTLRenderPipelineState> {
            &self.state
        }
    }
}

#[cfg(target_os = "ios")]
pub use ios::MetalPipeline;

#[cfg(test)]
mod tests {
    use super::MetalPipelineError;

    #[test]
    fn pipeline_errors_have_actionable_messages() {
        assert_eq!(
            MetalPipelineError::ShaderLibraryUnavailable.to_string(),
            "Metal could not compile the embedded shader library"
        );
        assert_eq!(
            MetalPipelineError::VertexFunctionUnavailable.to_string(),
            "the Metal shader library has no vertex_main function"
        );
        assert_eq!(
            MetalPipelineError::FragmentFunctionUnavailable.to_string(),
            "the Metal shader library has no fragment_main function"
        );
        assert_eq!(
            MetalPipelineError::PipelineUnavailable.to_string(),
            "Metal could not create the render pipeline state"
        );
    }
}
