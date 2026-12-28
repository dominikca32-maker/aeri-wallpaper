//! Drawing: one Direct3D 11 device, and for each screen a window with a swap chain that
//! DirectComposition shows (so it can fade over the ordinary wallpaper).

use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, Result};

use crate::art::{Art, SIZE};
use crate::card::{COVER, Card};
use crate::sound::BARS;

const GRID: u16 = 64;

/// The shader's constants; see shader.hlsl.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub blend: f32,
    pub time: f32,
    pub intensity: f32,
    pub zoom: f32,
    pub saturation: f32,
    pub dim_a: f32,
    pub dim_b: f32,
    pub alpha: f32,
    pub resolution: [f32; 2],
    pub dither: f32,
    pub bars_alpha: f32,
    pub gap: f32,
    pub bar_w: f32,
    pub bar_bottom: f32,
    pub bar_max: f32,
    pub accent: [f32; 3],
    pub radius: f32,
    pub bars: [f32; BARS],
    /// The playing song's cover and the one before: left, top, side, corner radius.
    pub covers: [[f32; 4]; 2],
    /// Left, top, width, height.
    pub text: [f32; 4],
    pub note: [f32; 4],
    /// How plain each cover is, then its shadow.
    pub cover_alpha: [f32; 2],
    pub cover_shade: [f32; 2],
    pub text_alpha: [f32; 2],
    pub note_alpha: f32,
    /// 1: the cover before is over the playing song's.
    pub before_on_top: f32,
}

pub struct Gpu {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    factory: IDXGIFactory2,
    comp: IDCompositionDevice,
    constants: ID3D11Buffer,
    /// The playing song's picture and the one before.
    tex: [ID3D11Texture2D; 2],
}

pub struct Surface {
    swap: IDXGISwapChain1,
    view: ID3D11RenderTargetView,
    size: (u32, u32),
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
}

/// An RGBA square `w` wide at half its size.
fn halved(px: &[u8], w: usize) -> Vec<u8> {
    let n = w / 2;
    (0..n * n * 4)
        .map(|i| {
            let (x, y, c) = (i / 4 % n, i / 4 / n, i % 4);
            let at = |dx, dy| px[((2 * y + dy) * w + 2 * x + dx) * 4 + c] as u32;
            ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8
        })
        .collect()
}

fn made<T>(v: Option<T>) -> Result<T> {
    v.ok_or_else(windows::core::Error::empty)
}

impl Gpu {
    pub fn new() -> Result<Self> {
        // SAFETY: plain creation calls; descriptions and data outlive them.
        unsafe {
            let (mut device, mut ctx) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
            let (device, ctx) = (made(device)?, made(ctx)?);
            let dxgi: IDXGIDevice = device.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let comp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;

            let (mut vs, mut ps) = (None, None);
            device.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/vs.cso")), None, Some(&mut vs))?;
            device.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/ps.cso")), None, Some(&mut ps))?;

            let row = GRID + 1;
            let indices: Vec<u16> = (0..GRID).flat_map(|y| (0..GRID).flat_map(move |x| {
                let a = y * row + x;
                [a, a + row, a + 1, a + row, a + row + 1, a + 1]
            })).collect();
            let mut index = None;
            device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: indices.len() as u32 * 2, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32, ..Default::default() }, Some(&D3D11_SUBRESOURCE_DATA { pSysMem: indices.as_ptr() as _, ..Default::default() }), Some(&mut index))?;
            let mut constants = None;
            device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size_of::<Frame>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut constants))?;
            let constants = made(constants)?;

            let texture = || -> Result<(ID3D11Texture2D, Option<ID3D11ShaderResourceView>)> {
                let desc = D3D11_TEXTURE2D_DESC { Width: SIZE as u32, Height: SIZE as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R16G16B16A16_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() };
                let (mut t, mut v) = (None, None);
                device.CreateTexture2D(&desc, None, Some(&mut t))?;
                let t = made(t)?;
                device.CreateShaderResourceView(&t, None, Some(&mut v))?;
                Ok((t, v))
            };
            let ((ta, va), (tb, vb)) = (texture()?, texture()?);
            let mut sampler = None;
            device.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut sampler))?;
            let mut raster = None;
            device.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() }, Some(&mut raster))?;

            // Nothing else is ever bound, so it's set once.
            ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.IASetIndexBuffer(index.as_ref(), DXGI_FORMAT_R16_UINT, 0);
            ctx.VSSetShader(vs.as_ref(), None);
            ctx.PSSetShader(ps.as_ref(), None);
            ctx.VSSetConstantBuffers(0, Some(&[Some(constants.clone())]));
            ctx.PSSetConstantBuffers(0, Some(&[Some(constants.clone())]));
            ctx.PSSetShaderResources(0, Some(&[va, vb]));
            ctx.PSSetSamplers(0, Some(&[sampler]));
            ctx.RSSetState(raster.as_ref());
            Ok(Self { device, ctx, factory, comp, constants, tex: [ta, tb] })
        }
    }

    /// `slot` 0 is the playing song's picture, 1 the one it fades from.
    pub fn upload(&self, slot: usize, art: &Art) {
        let data: Vec<[u16; 4]> = art.px.iter().map(|p| [p[0], p[1], p[2], 1.0].map(|v| (v * 65535.0 + 0.5) as u16)).collect();
        // SAFETY: the data is the whole texture, `SIZE` pixels of 8 bytes a row.
        unsafe { self.ctx.UpdateSubresource(&self.tex[slot], 0, None, data.as_ptr() as _, SIZE as u32 * 8, 0) };
    }

    /// The playing song's card and the one before. Only the bindings keep the textures.
    pub fn cards(&self, now: &Card, before: &Card, note: &(Vec<u8>, (usize, usize))) -> Result<()> {
        let texture = |data: &[u8], (w, h): (usize, usize), bytes: usize, format| -> Result<Option<ID3D11ShaderResourceView>> {
            // Nothing bound reads as see-through black.
            if w * h == 0 || data.len() != w * h * bytes {
                return Ok(None);
            }
            // The cover smaller too, for where it's shown small.
            let small = if bytes == 4 { let half = halved(data, w); let quarter = halved(&half, w / 2); vec![half, quarter] } else { Vec::new() };
            let desc = D3D11_TEXTURE2D_DESC { Width: w as u32, Height: h as u32, MipLevels: small.len() as u32 + 1, ArraySize: 1, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() };
            let start: Vec<_> = std::iter::once(data).chain(small.iter().map(Vec::as_slice)).enumerate().map(|(i, d)| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr() as _, SysMemPitch: ((w >> i) * bytes) as u32, SysMemSlicePitch: 0 }).collect();
            let (mut t, mut v) = (None, None);
            // SAFETY: the data is as big as described, checked above.
            unsafe {
                self.device.CreateTexture2D(&desc, Some(start.as_ptr()), Some(&mut t))?;
                self.device.CreateShaderResourceView(&made(t)?, None, Some(&mut v))?;
            }
            Ok(v)
        };
        let cover = |c: &Card| texture(&c.cover, (COVER, COVER), 4, DXGI_FORMAT_R8G8B8A8_UNORM);
        let text = |c: &Card| texture(&c.text, c.size, 1, DXGI_FORMAT_R8_UNORM);
        let views = [cover(now)?, cover(before)?, text(now)?, text(before)?, texture(&note.0, note.1, 1, DXGI_FORMAT_R8_UNORM)?];
        // SAFETY: a view for each slot.
        unsafe { self.ctx.PSSetShaderResources(2, Some(&views)) };
        Ok(())
    }

    pub fn surface(&self, hwnd: HWND, w: u32, h: u32) -> Result<Surface> {
        let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() };
        // SAFETY: the window is this thread's own.
        unsafe {
            let swap = self.factory.CreateSwapChainForComposition(&self.device, &desc, None)?;
            let target = self.comp.CreateTargetForHwnd(hwnd, true)?;
            let visual = self.comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            self.comp.Commit()?;
            let back: ID3D11Texture2D = swap.GetBuffer(0)?;
            let mut view = None;
            self.device.CreateRenderTargetView(&back, None, Some(&mut view))?;
            Ok(Surface { swap, view: made(view)?, size: (w, h), _target: target, _visual: visual })
        }
    }

    pub fn draw(&self, s: &Surface, frame: &Frame) -> Result<()> {
        // SAFETY: `Frame` is as big as the constant buffer.
        unsafe {
            self.render(&s.view, s.size, frame);
            s.swap.Present(0, DXGI_PRESENT(0)).ok()
        }
    }

    unsafe fn render(&self, view: &ID3D11RenderTargetView, (w, h): (u32, u32), frame: &Frame) {
        unsafe {
            self.ctx.UpdateSubresource(&self.constants, 0, None, frame as *const _ as _, 0, 0);
            self.ctx.OMSetRenderTargets(Some(&[Some(view.clone())]), None);
            self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            self.ctx.DrawIndexed(GRID as u32 * GRID as u32 * 6, 0, 0);
        }
    }

    /// The same picture into memory, as BGRA, for `--picture`.
    pub fn picture(&self, w: u32, h: u32, frame: &Frame) -> Result<Vec<u8>> {
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        // SAFETY: the mapped rows are read within their pitch before unmapping.
        unsafe {
            let (mut t, mut copy, mut view) = (None, None, None);
            self.device.CreateTexture2D(&desc, None, Some(&mut t))?;
            self.device.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc }, None, Some(&mut copy))?;
            let (t, copy) = (made(t)?, made(copy)?);
            self.device.CreateRenderTargetView(&t, None, Some(&mut view))?;
            self.render(&made(view)?, (w, h), frame);
            self.ctx.CopyResource(&copy, &t);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let out = (0..h as usize).flat_map(|y| std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4).iter().copied()).collect();
            self.ctx.Unmap(&copy, 0);
            Ok(out)
        }
    }
}
