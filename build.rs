fn main() {
    println!("cargo:rerun-if-changed=assets/teatab.ico");
    if cfg!(windows) {
        winresource::WindowsResource::new()
            .set_icon("assets/teatab.ico")
            .set("ProductName", "TeaTab")
            .set("FileDescription", "TeaTab Browser")
            .set("OriginalFilename", "TeaTab.exe")
            .compile()
            .expect("compile TeaTab Windows resources");
    }
}
