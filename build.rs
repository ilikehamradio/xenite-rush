// Embeds the icon in the Windows .exe so Explorer and the taskbar show it.
fn main() {
    println!("cargo:rerun-if-changed=packaging/xenite-rush.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/xenite-rush.ico");
        res.compile().expect("failed to embed the Windows icon");
    }
}
