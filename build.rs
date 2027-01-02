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

121 DIALOGEX 0, 0, 414, 245
STYLE 0x80C808C0
CAPTION "TeaTab task manager"
FONT 9, "Segoe UI"
BEGIN
  LTEXT "", 205, 12, 10, 255, 12
  RTEXT "Refreshes every 2 seconds", -1, 267, 10, 135, 12
  GROUPBOX "Private working set", -1, 12, 27, 96, 37
  CTEXT "", 201, 15, 43, 90, 13
  GROUPBOX "Private commit", -1, 113, 27, 96, 37
  CTEXT "", 202, 116, 43, 90, 13
  GROUPBOX "Processes", -1, 214, 27, 86, 37
  CTEXT "", 203, 217, 43, 80, 13
  GROUPBOX "CPU", -1, 305, 27, 97, 37
  CTEXT "", 204, 308, 43, 91, 13
  LTEXT "Tab", -1, 15, 75, 30, 11
  LTEXT "State", -1, 49, 75, 72, 11
  LTEXT "Keep awake", -1, 126, 75, 75, 11
  LTEXT "Page", -1, 205, 75, 185, 11
  CONTROL "", 207, "LISTBOX", 0x50A10181, 12, 88, 390, 101
  LTEXT "Totals cover this process tree. Tabs may share processes.", -1, 12, 195, 390, 12
  DEFPUSHBUTTON "Go to tab", 1, 268, 216, 66, 18
  PUSHBUTTON "Close", 2, 340, 216, 62, 18
END
"#,
            )
            .compile()
            .expect("compile TeaTab Windows resources");
    }
}
