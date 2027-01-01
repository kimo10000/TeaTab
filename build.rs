fn main() {
    println!("cargo:rerun-if-changed=assets/teatab.ico");
    if cfg!(windows) {
        winresource::WindowsResource::new()
            .set_icon("assets/teatab.ico")
            .set("ProductName", "TeaTab")
            .set("FileDescription", "TeaTab Browser")
            .set("OriginalFilename", "TeaTab.exe")
            .append_rc_content(
                r#"
120 DIALOGEX 0, 0, 222, 78
STYLE 0x80C800C0
CAPTION "Move bookmark to a folder"
FONT 9, "Segoe UI"
BEGIN
  LTEXT "Folder name", -1, 10, 8, 200, 10
  EDITTEXT 101, 10, 21, 202, 15, 0x50810080
  DEFPUSHBUTTON "Move", 1, 98, 49, 54, 17
  PUSHBUTTON "Cancel", 2, 158, 49, 54, 17
END
"#,
            )
            .compile()
            .expect("compile TeaTab Windows resources");
    }
}
