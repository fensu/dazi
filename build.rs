fn main() {
    #[cfg(windows)]
    {
        let ico = std::path::Path::new("assets/dazi.ico");
        println!("cargo:rerun-if-changed=assets/dazi.ico");
        if ico.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/dazi.ico");
            res.set("ProductName", "Dazi (打字记)");
            res.set("FileDescription", "Dazi - Minimalist Daily Keystroke Tracker");
            let _ = res.compile();
        }
    }
}
