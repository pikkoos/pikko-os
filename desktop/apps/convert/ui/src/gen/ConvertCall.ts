// Mirrors pikko_convert::ui_backend::ConvertCall (os/convert). A fixed list of
// calls: none carries a path, a command or a package name. Kept by hand until
// the ts-rs export (the pikko-app host, Task 13) replaces this file.
export type ConvertCall = "preflight" | "start" | "status" | "undo" | "remove_old_desktop" | "restart";
