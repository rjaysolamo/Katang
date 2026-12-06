//! Runtime-compiled Metal shaders and render pipelines.

use std::fmt;

/// Failures while compiling Metal shaders or creating their pipelines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalPipelineError {
    /// Metal could not compile the embedded shader source.
    ShaderLibraryUnavailable,
    /// The embedded library did not contain the required vertex function.
    VertexFunctionUnavailable,
    /// The embedded library did not contain the required rectangle fragment function.
    FragmentFunctionUnavailable,
    /// The embedded library did not contain the exact-compositing fragment function.
    CompositeFragmentFunctionUnavailable,
    /// Metal could not create a render pipeline state.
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
            Self::CompositeFragmentFunctionUnavailable => {
                formatter.write_str("the Metal shader library has no composite_fragment_main function")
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

        uint divide_round_nearest_255(uint value) {
            return (value + 127u) / 255u;
        }

        uint composite_channel(uint source, uint source_alpha,
                               uint destination, uint destination_alpha,
                               uint inverse_source_alpha, uint output_alpha) {
            uint source_premultiplied = source * source_alpha;
            uint destination_premultiplied = divide_round_nearest_255(
                destination * destination_alpha * inverse_source_alpha
            );
            uint output_premultiplied =
                source_premultiplied + destination_premultiplied;
            return min(255u, (output_premultiplied + output_alpha / 2u) / output_alpha);
        }

        fragment float4 composite_fragment_main(
            KatangVertexOutput input [[stage_in]],
            texture2d<float, access::read> previous [[texture(0)]]
        ) {
            uint2 pixel = uint2(input.position.xy);
            uint4 destination = uint4(round(previous.read(pixel) * 255.0));
            uint4 source = uint4(round(input.color * 255.0));
            uint inverse_source_alpha = 255u - source.a;
            uint output_alpha = source.a
                + divide_round_nearest_255(destination.a * inverse_source_alpha);

            if (output_alpha == 0u) {
                return float4(0.0);
            }

            uint4 output;
            output.r = composite_channel(source.r, source.a,
                destination.r, destination.a, inverse_source_alpha, output_alpha);
            output.g = composite_channel(source.g, source.a,
                destination.g, destination.a, inverse_source_alpha, output_alpha);
            output.b = composite_channel(source.b, source.a,
                destination.b, destination.a, inverse_source_alpha, output_alpha);
            output.a = min(255u, output_alpha);
            return float4(output) / 255.0;
        }
    "#;

    /// Owns the replacement and exact straight-alpha compositing pipelines.
    ///
    /// Both pipelines disable fixed-function blending. The compositing
    /// fragment shader reads the previous RGBA8 result from texture index zero
    /// and applies Katang's integer CPU reference arithmetic.
    pub struct MetalPipeline {
        state: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
        composite_state: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    }

    impl MetalPipeline {
        /// Compiles both rectangle pipelines for BGRA8Unorm render targets.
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
            let composite_fragment = library
                .newFunctionWithName(ns_string!("composite_fragment_main"))
                .ok_or(MetalPipelineError::CompositeFragmentFunctionUnavailable)?;

            let state_descriptor = MTLRenderPipelineDescriptor::new();
            state_descriptor.setVertexFunction(Some(&vertex));
            state_descriptor.setFragmentFunction(Some(&fragment));
            let state_attachments = state_descriptor.colorAttachments();
            // SAFETY: Metal render pipeline descriptors provide a fixed
            // color-attachment array; attachment zero is always valid.
            let state_attachment = unsafe { state_attachments.objectAtIndexedSubscript(0) };
            state_attachment.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            state_attachment.setBlendingEnabled(false);
            let state = device
                .newRenderPipelineStateWithDescriptor_error(&state_descriptor)
                .map_err(|_| MetalPipelineError::PipelineUnavailable)?;

            let composite_descriptor = MTLRenderPipelineDescriptor::new();
            composite_descriptor.setVertexFunction(Some(&vertex));
            composite_descriptor.setFragmentFunction(Some(&composite_fragment));
            let composite_attachments = composite_descriptor.colorAttachments();
            // SAFETY: Metal render pipeline descriptors provide a fixed
            // color-attachment array; attachment zero is always valid.
            let composite_attachment =
                unsafe { composite_attachments.objectAtIndexedSubscript(0) };
            composite_attachment.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            composite_attachment.setBlendingEnabled(false);
            let composite_state = device
                .newRenderPipelineStateWithDescriptor_error(&composite_descriptor)
                .map_err(|_| MetalPipelineError::PipelineUnavailable)?;

            Ok(Self {
                state,
                composite_state,
            })
        }

        /// Returns the replacement pipeline used by Clear and initial fills.
        #[must_use]
        pub fn state(&self) -> &ProtocolObject<dyn MTLRenderPipelineState> {
            &self.state
        }

        /// Returns the source-over pipeline that samples the previous target.
        #[must_use]
        pub fn composite_state(&self) -> &ProtocolObject<dyn MTLRenderPipelineState> {
            &self.composite_state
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
            MetalPipelineError::CompositeFragmentFunctionUnavailable.to_string(),
            "the Metal shader library has no composite_fragment_main function"
        );
        assert_eq!(
            MetalPipelineError::PipelineUnavailable.to_string(),
            "Metal could not create the render pipeline state"
        );
    }
}
