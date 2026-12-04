#[cfg(windows)]
mod d3d12 {
    use std::slice;
    use std::time::{Duration, Instant};
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
    use windows::core::Interface;

    const BYTES: usize = 4096;

    fn device() -> Result<ID3D12Device, String> {
        let mut device = None;
        // SAFETY: the output points to a live, initialized COM slot.
        unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device) }
            .map_err(|error| format!("D3D12CreateDevice: {error}"))?;
        device.ok_or_else(|| "D3D12CreateDevice no devolvió un dispositivo".into())
    }

    pub fn probe() -> Result<(), String> {
        device().map(|_| ())
    }

    fn buffer(
        device: &ID3D12Device,
        heap_type: D3D12_HEAP_TYPE,
        state: D3D12_RESOURCE_STATES,
    ) -> Result<ID3D12Resource, String> {
        let heap = D3D12_HEAP_PROPERTIES {
            Type: heap_type,
            CreationNodeMask: 1,
            VisibleNodeMask: 1,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: BYTES as u64,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut resource = None;
        // SAFETY: the buffer and heap descriptions are initialized and live through the call.
        unsafe {
            device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                state,
                None,
                &mut resource,
            )
        }
        .map_err(|error| format!("CreateCommittedResource: {error}"))?;
        resource.ok_or_else(|| "D3D12 no devolvió el búfer solicitado".into())
    }

    pub fn copy_test() -> Result<usize, String> {
        let device = device()?;
        let upload = buffer(
            &device,
            D3D12_HEAP_TYPE_UPLOAD,
            D3D12_RESOURCE_STATE_GENERIC_READ,
        )?;
        let readback = buffer(
            &device,
            D3D12_HEAP_TYPE_READBACK,
            D3D12_RESOURCE_STATE_COPY_DEST,
        )?;
        let data: [u8; BYTES] = std::array::from_fn(|i| (i.wrapping_mul(37) ^ (i >> 4)) as u8);
        let empty = D3D12_RANGE { Begin: 0, End: 0 };
        let full = D3D12_RANGE {
            Begin: 0,
            End: BYTES,
        };
        let fail = |error: windows::core::Error| error.to_string();

        // SAFETY: both resources are BYTES-wide committed buffer subresources. The CPU writes only the
        // upload buffer and reads the readback buffer only after the queue reaches the fence.
        unsafe {
            let mut mapped = std::ptr::null_mut();
            upload
                .Map(0, Some(&empty), Some(&mut mapped))
                .map_err(fail)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), mapped.cast(), BYTES);
            upload.Unmap(0, Some(&full));

            let kind = D3D12_COMMAND_LIST_TYPE_COPY;
            let queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                    Type: kind,
                    ..Default::default()
                })
                .map_err(fail)?;
            let allocator: ID3D12CommandAllocator =
                device.CreateCommandAllocator(kind).map_err(fail)?;
            let list: ID3D12GraphicsCommandList = device
                .CreateCommandList(0, kind, &allocator, None)
                .map_err(fail)?;
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(fail)?;
            list.CopyBufferRegion(&readback, 0, &upload, 0, BYTES as u64);
            list.Close().map_err(fail)?;
            queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>().map_err(fail)?)]);

            let completion = queue.Signal(&fence, 1).map_err(fail).and_then(|()| {
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    match fence.GetCompletedValue() {
                        u64::MAX => return Err("D3D12 perdió el dispositivo".into()),
                        0 if Instant::now() < deadline => {
                            std::thread::sleep(Duration::from_millis(1))
                        }
                        0 => {
                            return Err(
                                "la cola D3D12 no completó la copia en cinco segundos".into()
                            );
                        }
                        _ => return Ok(()),
                    }
                }
            });
            if let Err(error) = completion {
                // The CLI exits on this error. Keep submitted objects alive until process exit.
                std::mem::forget((list, allocator, fence, queue, upload, readback, device));
                return Err(error);
            }

            readback
                .Map(0, Some(&full), Some(&mut mapped))
                .map_err(fail)?;
            let actual = slice::from_raw_parts(mapped.cast::<u8>(), BYTES);
            let mismatch = actual.iter().zip(data).position(|(&a, b)| a != b);
            readback.Unmap(0, Some(&empty));
            if let Some(offset) = mismatch {
                return Err(format!("la copia D3D12 difiere en el byte {offset}"));
            }
        }
        Ok(BYTES)
    }
}

#[cfg(windows)]
pub use d3d12::{copy_test, probe};

#[cfg(not(windows))]
pub fn probe() -> Result<(), String> {
    Err("la comprobación D3D12 requiere Ephemeral.exe en Windows".into())
}

#[cfg(not(windows))]
pub fn copy_test() -> Result<usize, String> {
    Err("la prueba de copia D3D12 requiere Ephemeral.exe en Windows".into())
}
