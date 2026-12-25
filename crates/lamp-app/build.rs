//! lamp.exe's icon, and the name Windows shows for it: in Explorer, the volume mixer and the task manager.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/lamp.ico");
    println!("cargo:rerun-if-env-changed=LAMP_BUILD");
    #[cfg(windows)]
    {
        let build: u64 = std::env::var("LAMP_BUILD").ok().and_then(|b| b.parse().ok()).unwrap_or(0);
        let v: Vec<u64> = env!("CARGO_PKG_VERSION").split('.').filter_map(|n| n.parse().ok()).collect();
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon/lamp.ico");
        for (k, v) in [("ProductName", "midnite lamp"), ("FileDescription", "midnite lamp"), ("CompanyName", "midnite"), ("LegalCopyright", "MIT"), ("OriginalFilename", "lamp.exe"), ("InternalName", "lamp")] {
            r.set(k, v);
        }
        let n = v[0] << 48 | v[1] << 32 | v[2] << 16 | build & 0xffff;
        r.set_version_info(winresource::VersionInfo::FILEVERSION, n).set_version_info(winresource::VersionInfo::PRODUCTVERSION, n);
        let text = format!("{}.{build}", env!("CARGO_PKG_VERSION"));
        r.set("FileVersion", &text).set("ProductVersion", &text);
        if let Err(e) = r.compile() {
            println!("cargo:warning=lamp.exe has no icon: {e}");
        }
    }
}
