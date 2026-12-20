fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/companion.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/companion.ico");
        res.set("FileDescription", "STALZONE Companion");
        res.set("ProductName", "STALZONE Companion");
        res.compile().expect("Windows resource compilation failed");
    }
}
