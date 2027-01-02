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

121 DIALOGEX 0, 0, 510, 301
STYLE 0x80C808C0
CAPTION "TeaTab task manager"
FONT 9, "Segoe UI"
BEGIN
  LTEXT "", 205, 12, 9, 300, 12
  RTEXT "Refreshes every 2 seconds", -1, 325, 9, 173, 12
  GROUPBOX "Total RAM*", -1, 12, 24, 77, 35
  CTEXT "", 209, 14, 39, 73, 13
  GROUPBOX "Private working set", -1, 93, 24, 92, 35
  CTEXT "", 201, 95, 39, 88, 13
  GROUPBOX "Private commit", -1, 189, 24, 82, 35
  CTEXT "", 202, 191, 39, 78, 13
  GROUPBOX "Processes", -1, 275, 24, 55, 35
  CTEXT "", 203, 277, 39, 51, 13
  GROUPBOX "CPU", -1, 334, 24, 59, 35
  CTEXT "", 204, 336, 39, 55, 13
  GROUPBOX "Est. RAM saved", -1, 397, 24, 101, 35
  CTEXT "", 206, 399, 39, 97, 13
  LTEXT "Tab", -1, 14, 68, 29, 11
  LTEXT "State", -1, 44, 68, 63, 11
  LTEXT "Keep awake", -1, 109, 68, 65, 11
  LTEXT "Last input", -1, 175, 68, 53, 11
  LTEXT "Renderer", -1, 229, 68, 66, 11
  LTEXT "Page", -1, 296, 68, 190, 11
  CONTROL "", 207, "LISTBOX", 0x50A10181, 12, 81, 486, 96
  PUSHBUTTON "&Suspend", 210, 12, 183, 65, 18
  PUSHBUTTON "&Unload", 211, 82, 183, 63, 18
  PUSHBUTTON "&Resume", 212, 150, 183, 66, 18
  PUSHBUTTON "&Protect", 213, 221, 183, 72, 18
  PUSHBUTTON "Unload &eligible tabs", 214, 331, 183, 101, 18
  PUSHBUTTON "S&top", 215, 437, 183, 61, 18
  LTEXT "", 208, 12, 209, 486, 13
  LTEXT "* Total RAM adds all working sets and can count shared pages more than once.", -1, 12, 228, 486, 11
  LTEXT "Renderer estimates (~) cover a single main frame. Shared and unknown memory stays unassigned.", -1, 12, 241, 486, 11
  LTEXT "Savings compare private RAM before and after the last manual unload. Other activity can affect this.", -1, 12, 254, 486, 11
  DEFPUSHBUTTON "&Go to tab", 1, 364, 272, 68, 18
  PUSHBUTTON "Close", 2, 437, 272, 61, 18
END
"#,
            )
            .compile()
            .expect("compile TeaTab Windows resources");
    }
}
