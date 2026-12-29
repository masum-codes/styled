//! Shows ready made pictures in a window that is see-through around them.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

type Shown = (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual);
/// Pages to draw on that a window shows, see-through where they are empty.
fn on_window(dev: &ID3D11Device, h: HWND, size: (u32, u32), usage: DXGI_USAGE) -> Result<(IDXGISwapChain1, Shown)> {
    unsafe {
        let dx: IDXGIDevice1 = dev.cast()?;
        dx.SetMaximumFrameLatency(1)?;
        let f: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
        let c = f.CreateSwapChainForComposition(dev, &DXGI_SWAP_CHAIN_DESC1 {
            Width: size.0, Height: size.1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: usage,
            BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
        }, None)?;
        let d: IDCompositionDevice = DCompositionCreateDevice(&dx)?;
        let t = d.CreateTargetForHwnd(h, true)?;
        let v = d.CreateVisual()?;
        v.SetContent(&c)?;
        t.SetRoot(&v)?;
        d.Commit()?;
        Ok((c, (d, t, v)))
    }
}

/// Shows pictures that are ready made.
pub struct Sheet {
    ctx: ID3D11DeviceContext,
    chain: IDXGISwapChain1,
    _show: Shown,
    size: (u32, u32),
}
impl Sheet {
    pub fn new(window: HWND, size: (u32, u32)) -> Result<Self> {
        let (mut dev, mut ctx) = (None, None);
        unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))? };
        let (chain, _show) = on_window(&dev.ok_or(E_FAIL)?, window, size, DXGI_USAGE_RENDER_TARGET_OUTPUT)?;
        Ok(Self { ctx: ctx.ok_or(E_FAIL)?, chain, _show, size })
    }
    /// `px` is BGRA, already multiplied with its alpha.
    pub fn show(&mut self, px: &[u8], size: (u32, u32), every: u32) -> Result<()> {
        unsafe {
            if size != self.size {
                self.ctx.ClearState();
                self.chain.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                self.size = size;
            }
            assert_eq!(px.len(), (size.0 * size.1 * 4) as usize);
            let page: ID3D11Texture2D = self.chain.GetBuffer(0)?;
            self.ctx.UpdateSubresource(&page, 0, None, px.as_ptr().cast(), size.0 * 4, 0);
            self.chain.Present(every, DXGI_PRESENT(0)).ok()
        }
    }
}
