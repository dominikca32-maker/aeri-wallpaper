//! Compiles the shader at build time, so the program needn't load the shader compiler.
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::core::{PCSTR, s};

fn main() {
    println!("cargo:rerun-if-changed=src/shader.hlsl");
    let src = std::fs::read("src/shader.hlsl").unwrap();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for (entry, target, file) in [(s!("vs"), s!("vs_5_0"), "vs.cso"), (s!("ps"), s!("ps_5_0"), "ps.cso")] {
        let (mut code, mut err) = (None, None);
        // SAFETY: the source outlives the call; the blobs are read while they're alive.
        unsafe {
            let r = D3DCompile(src.as_ptr() as _, src.len(), PCSTR::null(), None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut err));
            if let Some(e) = &err {
                let e = std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize());
                println!("cargo:warning={}", String::from_utf8_lossy(e));
            }
            r.unwrap();
            let c = code.unwrap();
            std::fs::write(out.join(file), std::slice::from_raw_parts(c.GetBufferPointer() as *const u8, c.GetBufferSize())).unwrap();
        }
    }
}
