// Vendor binding: raylib 5.x (C ABI, Track B / @cold)
//
// Third-party vendor wrapper for raylib (https://www.raylib.com).
// All C calls are declared with @extern(..., lib: "raylib") and @effect(io),
// so linking pulls in -lraylib and calling them from @realtime is rejected
// with E0301. Install the raylib development library to build programs that
// import this module (e.g. libraylib-dev on Debian/Ubuntu).
//
// This is a focused binding: window/lifecycle, input, 2D/3D drawing, textures,
// color helpers, random values, and basic collision checks.
module raylib;

// ---------------------------------------------------------------------------
// C-layout-compatible value types
// ---------------------------------------------------------------------------

@pub
@repr(C)
struct Vector2 {
  x: f32;
  y: f32;
}

@pub
@repr(C)
struct Vector3 {
  x: f32;
  y: f32;
  z: f32;
}

@pub
@repr(C)
struct Vector4 {
  x: f32;
  y: f32;
  z: f32;
  w: f32;
}

@pub
@repr(C)
struct Color {
  r: u8;
  g: u8;
  b: u8;
  a: u8;
}

@pub
@repr(C)
struct Rectangle {
  x: f32;
  y: f32;
  width: f32;
  height: f32;
}

@pub
@repr(C)
struct Camera2D {
  offset: Vector2;
  target: Vector2;
  rotation: f32;
  zoom: f32;
}

@pub
@repr(C)
struct Camera3D {
  position: Vector3;
  target: Vector3;
  up: Vector3;
  fovy: f32;
  projection: i32;
}

@pub
@repr(C)
struct Texture2D {
  id: u32;
  width: i32;
  height: i32;
  mipmaps: i32;
  format: i32;
}

@pub
@repr(C)
struct Image {
  data: Ptr<u8>;
  width: i32;
  height: i32;
  mipmaps: i32;
  format: i32;
}

// ---------------------------------------------------------------------------
// Constants (raylib enums / macros)
// ---------------------------------------------------------------------------

@pub const FLAG_VSYNC_HINT: u32 = 64;
@pub const FLAG_FULLSCREEN_MODE: u32 = 2;
@pub const FLAG_WINDOW_RESIZABLE: u32 = 4;
@pub const FLAG_WINDOW_UNDECORATED: u32 = 8;
@pub const FLAG_WINDOW_HIDDEN: u32 = 128;
@pub const FLAG_WINDOW_MINIMIZED: u32 = 512;
@pub const FLAG_WINDOW_MAXIMIZED: u32 = 1024;
@pub const FLAG_WINDOW_UNFOCUSED: u32 = 2048;
@pub const FLAG_WINDOW_TOPMOST: u32 = 4096;
@pub const FLAG_WINDOW_ALWAYS_RUN: u32 = 256;
@pub const FLAG_WINDOW_TRANSPARENT: u32 = 16;
@pub const FLAG_WINDOW_HIGHDPI: u32 = 8192;
@pub const FLAG_WINDOW_MOUSE_PASSTHROUGH: u32 = 16384;
@pub const FLAG_BORDERLESS_WINDOWED_MODE: u32 = 32768;
@pub const FLAG_MSAA_4X_HINT: u32 = 32;
@pub const FLAG_INTERLACED_HINT: u32 = 65536;

@pub const LOG_ALL: i32 = 0;
@pub const LOG_TRACE: i32 = 1;
@pub const LOG_DEBUG: i32 = 2;
@pub const LOG_INFO: i32 = 3;
@pub const LOG_WARNING: i32 = 4;
@pub const LOG_ERROR: i32 = 5;
@pub const LOG_FATAL: i32 = 6;
@pub const LOG_NONE: i32 = 7;

@pub const CAMERA_PERSPECTIVE: i32 = 0;
@pub const CAMERA_ORTHOGRAPHIC: i32 = 1;

@pub const MOUSE_BUTTON_LEFT: i32 = 0;
@pub const MOUSE_BUTTON_RIGHT: i32 = 1;
@pub const MOUSE_BUTTON_MIDDLE: i32 = 2;
@pub const MOUSE_BUTTON_SIDE: i32 = 3;
@pub const MOUSE_BUTTON_EXTRA: i32 = 4;
@pub const MOUSE_BUTTON_FORWARD: i32 = 5;
@pub const MOUSE_BUTTON_BACK: i32 = 6;

@pub const MOUSE_CURSOR_DEFAULT: i32 = 0;
@pub const MOUSE_CURSOR_ARROW: i32 = 1;
@pub const MOUSE_CURSOR_IBEAM: i32 = 2;
@pub const MOUSE_CURSOR_CROSSHAIR: i32 = 3;
@pub const MOUSE_CURSOR_POINTING_HAND: i32 = 4;
@pub const MOUSE_CURSOR_RESIZE_EW: i32 = 5;
@pub const MOUSE_CURSOR_RESIZE_NS: i32 = 6;
@pub const MOUSE_CURSOR_RESIZE_NWSE: i32 = 7;
@pub const MOUSE_CURSOR_RESIZE_NESW: i32 = 8;
@pub const MOUSE_CURSOR_RESIZE_ALL: i32 = 9;
@pub const MOUSE_CURSOR_NOT_ALLOWED: i32 = 10;

@pub const KEY_NULL: i32 = 0;
@pub const KEY_SPACE: i32 = 32;
@pub const KEY_APOSTROPHE: i32 = 39;
@pub const KEY_COMMA: i32 = 44;
@pub const KEY_MINUS: i32 = 45;
@pub const KEY_PERIOD: i32 = 46;
@pub const KEY_SLASH: i32 = 47;
@pub const KEY_ZERO: i32 = 48;
@pub const KEY_ONE: i32 = 49;
@pub const KEY_TWO: i32 = 50;
@pub const KEY_THREE: i32 = 51;
@pub const KEY_FOUR: i32 = 52;
@pub const KEY_FIVE: i32 = 53;
@pub const KEY_SIX: i32 = 54;
@pub const KEY_SEVEN: i32 = 55;
@pub const KEY_EIGHT: i32 = 56;
@pub const KEY_NINE: i32 = 57;
@pub const KEY_SEMICOLON: i32 = 59;
@pub const KEY_EQUAL: i32 = 61;
@pub const KEY_A: i32 = 65;
@pub const KEY_B: i32 = 66;
@pub const KEY_C: i32 = 67;
@pub const KEY_D: i32 = 68;
@pub const KEY_E: i32 = 69;
@pub const KEY_F: i32 = 70;
@pub const KEY_G: i32 = 71;
@pub const KEY_H: i32 = 72;
@pub const KEY_I: i32 = 73;
@pub const KEY_J: i32 = 74;
@pub const KEY_K: i32 = 75;
@pub const KEY_L: i32 = 76;
@pub const KEY_M: i32 = 77;
@pub const KEY_N: i32 = 78;
@pub const KEY_O: i32 = 79;
@pub const KEY_P: i32 = 80;
@pub const KEY_Q: i32 = 81;
@pub const KEY_R: i32 = 82;
@pub const KEY_S: i32 = 83;
@pub const KEY_T: i32 = 84;
@pub const KEY_U: i32 = 85;
@pub const KEY_V: i32 = 86;
@pub const KEY_W: i32 = 87;
@pub const KEY_X: i32 = 88;
@pub const KEY_Y: i32 = 89;
@pub const KEY_Z: i32 = 90;
@pub const KEY_ESCAPE: i32 = 256;
@pub const KEY_ENTER: i32 = 257;
@pub const KEY_TAB: i32 = 258;
@pub const KEY_BACKSPACE: i32 = 259;
@pub const KEY_INSERT: i32 = 260;
@pub const KEY_DELETE: i32 = 261;
@pub const KEY_RIGHT: i32 = 262;
@pub const KEY_LEFT: i32 = 263;
@pub const KEY_DOWN: i32 = 264;
@pub const KEY_UP: i32 = 265;
@pub const KEY_PAGE_UP: i32 = 266;
@pub const KEY_PAGE_DOWN: i32 = 267;
@pub const KEY_HOME: i32 = 268;
@pub const KEY_END: i32 = 269;
@pub const KEY_F1: i32 = 290;
@pub const KEY_F2: i32 = 291;
@pub const KEY_F3: i32 = 292;
@pub const KEY_F4: i32 = 293;
@pub const KEY_F5: i32 = 294;
@pub const KEY_F6: i32 = 295;
@pub const KEY_F7: i32 = 296;
@pub const KEY_F8: i32 = 297;
@pub const KEY_F9: i32 = 298;
@pub const KEY_F10: i32 = 299;
@pub const KEY_F11: i32 = 300;
@pub const KEY_F12: i32 = 301;
@pub const KEY_LEFT_SHIFT: i32 = 340;
@pub const KEY_LEFT_CONTROL: i32 = 341;
@pub const KEY_LEFT_ALT: i32 = 342;
@pub const KEY_LEFT_SUPER: i32 = 343;
@pub const KEY_RIGHT_SHIFT: i32 = 344;
@pub const KEY_RIGHT_CONTROL: i32 = 345;
@pub const KEY_RIGHT_ALT: i32 = 346;
@pub const KEY_RIGHT_SUPER: i32 = 347;

// ---------------------------------------------------------------------------
// Color helpers (pure @realtime)
// ---------------------------------------------------------------------------

@pub
@realtime
@inline
func rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
  return Color(r: r, g: g, b: b, a: a);
}

@pub
@realtime
@inline
func color_raywhite() -> Color {
  return Color(r: 245, g: 245, b: 245, a: 255);
}

@pub
@realtime
@inline
func color_lightgray() -> Color {
  return Color(r: 200, g: 200, b: 200, a: 255);
}

@pub
@realtime
@inline
func color_gray() -> Color {
  return Color(r: 130, g: 130, b: 130, a: 255);
}

@pub
@realtime
@inline
func color_darkgray() -> Color {
  return Color(r: 80, g: 80, b: 80, a: 255);
}

@pub
@realtime
@inline
func color_yellow() -> Color {
  return Color(r: 253, g: 249, b: 0, a: 255);
}

@pub
@realtime
@inline
func color_gold() -> Color {
  return Color(r: 255, g: 203, b: 0, a: 255);
}

@pub
@realtime
@inline
func color_orange() -> Color {
  return Color(r: 255, g: 161, b: 0, a: 255);
}

@pub
@realtime
@inline
func color_pink() -> Color {
  return Color(r: 255, g: 109, b: 194, a: 255);
}

@pub
@realtime
@inline
func color_red() -> Color {
  return Color(r: 230, g: 41, b: 55, a: 255);
}

@pub
@realtime
@inline
func color_maroon() -> Color {
  return Color(r: 190, g: 33, b: 55, a: 255);
}

@pub
@realtime
@inline
func color_green() -> Color {
  return Color(r: 0, g: 228, b: 48, a: 255);
}

@pub
@realtime
@inline
func color_lime() -> Color {
  return Color(r: 0, g: 158, b: 47, a: 255);
}

@pub
@realtime
@inline
func color_darkgreen() -> Color {
  return Color(r: 0, g: 117, b: 44, a: 255);
}

@pub
@realtime
@inline
func color_skyblue() -> Color {
  return Color(r: 102, g: 191, b: 255, a: 255);
}

@pub
@realtime
@inline
func color_blue() -> Color {
  return Color(r: 0, g: 121, b: 241, a: 255);
}

@pub
@realtime
@inline
func color_darkblue() -> Color {
  return Color(r: 0, g: 82, b: 172, a: 255);
}

@pub
@realtime
@inline
func color_purple() -> Color {
  return Color(r: 200, g: 122, b: 255, a: 255);
}

@pub
@realtime
@inline
func color_violet() -> Color {
  return Color(r: 135, g: 60, b: 190, a: 255);
}

@pub
@realtime
@inline
func color_darkpurple() -> Color {
  return Color(r: 112, g: 31, b: 126, a: 255);
}

@pub
@realtime
@inline
func color_beige() -> Color {
  return Color(r: 211, g: 176, b: 131, a: 255);
}

@pub
@realtime
@inline
func color_brown() -> Color {
  return Color(r: 127, g: 106, b: 79, a: 255);
}

@pub
@realtime
@inline
func color_darkbrown() -> Color {
  return Color(r: 76, g: 63, b: 47, a: 255);
}

@pub
@realtime
@inline
func color_white() -> Color {
  return Color(r: 255, g: 255, b: 255, a: 255);
}

@pub
@realtime
@inline
func color_black() -> Color {
  return Color(r: 0, g: 0, b: 0, a: 255);
}

@pub
@realtime
@inline
func color_blank() -> Color {
  return Color(r: 0, g: 0, b: 0, a: 0);
}

@pub
@realtime
@inline
func color_magenta() -> Color {
  return Color(r: 255, g: 0, b: 255, a: 255);
}

// ---------------------------------------------------------------------------
// Raw C ABI declarations (private) and @cold wrappers
// ---------------------------------------------------------------------------

@extern(name: "InitWindow", lib: "raylib", cc: cdecl)
@effect(io)
func c_initwindow(width: i32, height: i32, title: Ptr<u8>);

@pub
@cold
func init_window(width: i32, height: i32, title: String) {
  c_initwindow(width, height, title.c_str());
}

@extern(name: "CloseWindow", lib: "raylib", cc: cdecl)
@effect(io)
func c_closewindow();

@pub
@cold
func close_window() {
  c_closewindow();
}

@extern(name: "WindowShouldClose", lib: "raylib", cc: cdecl)
@effect(io)
func c_windowshouldclose() -> bool;

@pub
@cold
func window_should_close() -> bool {
  return c_windowshouldclose();
}

@extern(name: "IsWindowReady", lib: "raylib", cc: cdecl)
@effect(io)
func c_iswindowready() -> bool;

@pub
@cold
func is_window_ready() -> bool {
  return c_iswindowready();
}

@extern(name: "IsWindowFullscreen", lib: "raylib", cc: cdecl)
@effect(io)
func c_iswindowfullscreen() -> bool;

@pub
@cold
func is_window_fullscreen() -> bool {
  return c_iswindowfullscreen();
}

@extern(name: "IsWindowResized", lib: "raylib", cc: cdecl)
@effect(io)
func c_iswindowresized() -> bool;

@pub
@cold
func is_window_resized() -> bool {
  return c_iswindowresized();
}

@extern(name: "ToggleFullscreen", lib: "raylib", cc: cdecl)
@effect(io)
func c_togglefullscreen();

@pub
@cold
func toggle_fullscreen() {
  c_togglefullscreen();
}

@extern(name: "SetWindowTitle", lib: "raylib", cc: cdecl)
@effect(io)
func c_setwindowtitle(title: Ptr<u8>);

@pub
@cold
func set_window_title(title: String) {
  c_setwindowtitle(title.c_str());
}

@extern(name: "SetWindowSize", lib: "raylib", cc: cdecl)
@effect(io)
func c_setwindowsize(width: i32, height: i32);

@pub
@cold
func set_window_size(width: i32, height: i32) {
  c_setwindowsize(width, height);
}

@extern(name: "SetWindowPosition", lib: "raylib", cc: cdecl)
@effect(io)
func c_setwindowposition(x: i32, y: i32);

@pub
@cold
func set_window_position(x: i32, y: i32) {
  c_setwindowposition(x, y);
}

@extern(name: "SetWindowMinSize", lib: "raylib", cc: cdecl)
@effect(io)
func c_setwindowminsize(width: i32, height: i32);

@pub
@cold
func set_window_min_size(width: i32, height: i32) {
  c_setwindowminsize(width, height);
}

@extern(name: "SetConfigFlags", lib: "raylib", cc: cdecl)
@effect(io)
func c_setconfigflags(flags: u32);

@pub
@cold
func set_config_flags(flags: u32) {
  c_setconfigflags(flags);
}

@extern(name: "SetExitKey", lib: "raylib", cc: cdecl)
@effect(io)
func c_setexitkey(key: i32);

@pub
@cold
func set_exit_key(key: i32) {
  c_setexitkey(key);
}

@extern(name: "SetTargetFPS", lib: "raylib", cc: cdecl)
@effect(io)
func c_settargetfps(fps: i32);

@pub
@cold
func set_target_fps(fps: i32) {
  c_settargetfps(fps);
}

@extern(name: "GetFPS", lib: "raylib", cc: cdecl)
@effect(io)
func c_getfps() -> i32;

@pub
@cold
func get_fps() -> i32 {
  return c_getfps();
}

@extern(name: "GetFrameTime", lib: "raylib", cc: cdecl)
@effect(io)
func c_getframetime() -> f32;

@pub
@cold
func get_frame_time() -> f32 {
  return c_getframetime();
}

@extern(name: "GetTime", lib: "raylib", cc: cdecl)
@effect(io)
func c_gettime() -> f64;

@pub
@cold
func get_time() -> f64 {
  return c_gettime();
}

@extern(name: "GetScreenWidth", lib: "raylib", cc: cdecl)
@effect(io)
func c_getscreenwidth() -> i32;

@pub
@cold
func get_screen_width() -> i32 {
  return c_getscreenwidth();
}

@extern(name: "GetScreenHeight", lib: "raylib", cc: cdecl)
@effect(io)
func c_getscreenheight() -> i32;

@pub
@cold
func get_screen_height() -> i32 {
  return c_getscreenheight();
}

@extern(name: "SetTraceLogLevel", lib: "raylib", cc: cdecl)
@effect(io)
func c_settraceloglevel(log_level: i32);

@pub
@cold
func set_trace_log_level(log_level: i32) {
  c_settraceloglevel(log_level);
}

@extern(name: "TakeScreenshot", lib: "raylib", cc: cdecl)
@effect(io)
func c_takescreenshot(file_name: Ptr<u8>);

@pub
@cold
func take_screenshot(file_name: String) {
  c_takescreenshot(file_name.c_str());
}

@extern(name: "GetMonitorCount", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmonitorcount() -> i32;

@pub
@cold
func get_monitor_count() -> i32 {
  return c_getmonitorcount();
}

@extern(name: "GetMonitorWidth", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmonitorwidth(monitor: i32) -> i32;

@pub
@cold
func get_monitor_width(monitor: i32) -> i32 {
  return c_getmonitorwidth(monitor);
}

@extern(name: "GetMonitorHeight", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmonitorheight(monitor: i32) -> i32;

@pub
@cold
func get_monitor_height(monitor: i32) -> i32 {
  return c_getmonitorheight(monitor);
}

@extern(name: "GetMonitorRefreshRate", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmonitorrefreshrate(monitor: i32) -> i32;

@pub
@cold
func get_monitor_refresh_rate(monitor: i32) -> i32 {
  return c_getmonitorrefreshrate(monitor);
}

@extern(name: "GetMonitorPosition", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmonitorposition(monitor: i32) -> Vector2;

@pub
@cold
func get_monitor_position(monitor: i32) -> Vector2 {
  return c_getmonitorposition(monitor);
}

@extern(name: "GetWindowPosition", lib: "raylib", cc: cdecl)
@effect(io)
func c_getwindowposition() -> Vector2;

@pub
@cold
func get_window_position() -> Vector2 {
  return c_getwindowposition();
}

@extern(name: "GetWindowScaleDPI", lib: "raylib", cc: cdecl)
@effect(io)
func c_getwindowscaledpi() -> Vector2;

@pub
@cold
func get_window_scale_dpi() -> Vector2 {
  return c_getwindowscaledpi();
}

@extern(name: "IsKeyPressed", lib: "raylib", cc: cdecl)
@effect(io)
func c_iskeypressed(key: i32) -> bool;

@pub
@cold
func is_key_pressed(key: i32) -> bool {
  return c_iskeypressed(key);
}

@extern(name: "IsKeyPressedRepeat", lib: "raylib", cc: cdecl)
@effect(io)
func c_iskeypressedrepeat(key: i32) -> bool;

@pub
@cold
func is_key_pressed_repeat(key: i32) -> bool {
  return c_iskeypressedrepeat(key);
}

@extern(name: "IsKeyDown", lib: "raylib", cc: cdecl)
@effect(io)
func c_iskeydown(key: i32) -> bool;

@pub
@cold
func is_key_down(key: i32) -> bool {
  return c_iskeydown(key);
}

@extern(name: "IsKeyReleased", lib: "raylib", cc: cdecl)
@effect(io)
func c_iskeyreleased(key: i32) -> bool;

@pub
@cold
func is_key_released(key: i32) -> bool {
  return c_iskeyreleased(key);
}

@extern(name: "GetCharPressed", lib: "raylib", cc: cdecl)
@effect(io)
func c_getcharpressed() -> i32;

@pub
@cold
func get_char_pressed() -> i32 {
  return c_getcharpressed();
}

@extern(name: "IsMouseButtonPressed", lib: "raylib", cc: cdecl)
@effect(io)
func c_ismousebuttonpressed(button: i32) -> bool;

@pub
@cold
func is_mouse_button_pressed(button: i32) -> bool {
  return c_ismousebuttonpressed(button);
}

@extern(name: "IsMouseButtonDown", lib: "raylib", cc: cdecl)
@effect(io)
func c_ismousebuttondown(button: i32) -> bool;

@pub
@cold
func is_mouse_button_down(button: i32) -> bool {
  return c_ismousebuttondown(button);
}

@extern(name: "IsMouseButtonReleased", lib: "raylib", cc: cdecl)
@effect(io)
func c_ismousebuttonreleased(button: i32) -> bool;

@pub
@cold
func is_mouse_button_released(button: i32) -> bool {
  return c_ismousebuttonreleased(button);
}

@extern(name: "GetMousePosition", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmouseposition() -> Vector2;

@pub
@cold
func get_mouse_position() -> Vector2 {
  return c_getmouseposition();
}

@extern(name: "GetMouseDelta", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmousedelta() -> Vector2;

@pub
@cold
func get_mouse_delta() -> Vector2 {
  return c_getmousedelta();
}

@extern(name: "GetMouseWheelMove", lib: "raylib", cc: cdecl)
@effect(io)
func c_getmousewheelmove() -> f32;

@pub
@cold
func get_mouse_wheel_move() -> f32 {
  return c_getmousewheelmove();
}

@extern(name: "ShowCursor", lib: "raylib", cc: cdecl)
@effect(io)
func c_showcursor();

@pub
@cold
func show_cursor() {
  c_showcursor();
}

@extern(name: "HideCursor", lib: "raylib", cc: cdecl)
@effect(io)
func c_hidecursor();

@pub
@cold
func hide_cursor() {
  c_hidecursor();
}

@extern(name: "SetMouseCursor", lib: "raylib", cc: cdecl)
@effect(io)
func c_setmousecursor(cursor: i32);

@pub
@cold
func set_mouse_cursor(cursor: i32) {
  c_setmousecursor(cursor);
}

@extern(name: "BeginDrawing", lib: "raylib", cc: cdecl)
@effect(io)
func c_begindrawing();

@pub
@cold
func begin_drawing() {
  c_begindrawing();
}

@extern(name: "EndDrawing", lib: "raylib", cc: cdecl)
@effect(io)
func c_enddrawing();

@pub
@cold
func end_drawing() {
  c_enddrawing();
}

@extern(name: "ClearBackground", lib: "raylib", cc: cdecl)
@effect(io)
func c_clearbackground(color: Color);

@pub
@cold
func clear_background(color: Color) {
  c_clearbackground(color);
}

@extern(name: "BeginMode2D", lib: "raylib", cc: cdecl)
@effect(io)
func c_beginmode2d(camera: Camera2D);

@pub
@cold
func begin_mode_2d(camera: Camera2D) {
  c_beginmode2d(camera);
}

@extern(name: "EndMode2D", lib: "raylib", cc: cdecl)
@effect(io)
func c_endmode2d();

@pub
@cold
func end_mode_2d() {
  c_endmode2d();
}

@extern(name: "BeginMode3D", lib: "raylib", cc: cdecl)
@effect(io)
func c_beginmode3d(camera: Camera3D);

@pub
@cold
func begin_mode_3d(camera: Camera3D) {
  c_beginmode3d(camera);
}

@extern(name: "EndMode3D", lib: "raylib", cc: cdecl)
@effect(io)
func c_endmode3d();

@pub
@cold
func end_mode_3d() {
  c_endmode3d();
}

@extern(name: "DrawPixel", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawpixel(pos_x: i32, pos_y: i32, color: Color);

@pub
@cold
func draw_pixel(pos_x: i32, pos_y: i32, color: Color) {
  c_drawpixel(pos_x, pos_y, color);
}

@extern(name: "DrawLine", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawline(start_pos_x: i32, start_pos_y: i32, end_pos_x: i32, end_pos_y: i32, color: Color);

@pub
@cold
func draw_line(start_pos_x: i32, start_pos_y: i32, end_pos_x: i32, end_pos_y: i32, color: Color) {
  c_drawline(start_pos_x, start_pos_y, end_pos_x, end_pos_y, color);
}

@extern(name: "DrawLineV", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawlinev(start_pos: Vector2, end_pos: Vector2, color: Color);

@pub
@cold
func draw_line_v(start_pos: Vector2, end_pos: Vector2, color: Color) {
  c_drawlinev(start_pos, end_pos, color);
}

@extern(name: "DrawLineEx", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawlineex(start_pos: Vector2, end_pos: Vector2, thick: f32, color: Color);

@pub
@cold
func draw_line_ex(start_pos: Vector2, end_pos: Vector2, thick: f32, color: Color) {
  c_drawlineex(start_pos, end_pos, thick, color);
}

@extern(name: "DrawCircle", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawcircle(center_x: i32, center_y: i32, radius: f32, color: Color);

@pub
@cold
func draw_circle(center_x: i32, center_y: i32, radius: f32, color: Color) {
  c_drawcircle(center_x, center_y, radius, color);
}

@extern(name: "DrawCircleV", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawcirclev(center: Vector2, radius: f32, color: Color);

@pub
@cold
func draw_circle_v(center: Vector2, radius: f32, color: Color) {
  c_drawcirclev(center, radius, color);
}

@extern(name: "DrawCircleLines", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawcirclelines(center_x: i32, center_y: i32, radius: f32, color: Color);

@pub
@cold
func draw_circle_lines(center_x: i32, center_y: i32, radius: f32, color: Color) {
  c_drawcirclelines(center_x, center_y, radius, color);
}

@extern(name: "DrawCircleLinesV", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawcirclelinesv(center: Vector2, radius: f32, color: Color);

@pub
@cold
func draw_circle_lines_v(center: Vector2, radius: f32, color: Color) {
  c_drawcirclelinesv(center, radius, color);
}

@extern(name: "DrawRectangle", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawrectangle(pos_x: i32, pos_y: i32, width: i32, height: i32, color: Color);

@pub
@cold
func draw_rectangle(pos_x: i32, pos_y: i32, width: i32, height: i32, color: Color) {
  c_drawrectangle(pos_x, pos_y, width, height, color);
}

@extern(name: "DrawRectangleV", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawrectanglev(position: Vector2, size: Vector2, color: Color);

@pub
@cold
func draw_rectangle_v(position: Vector2, size: Vector2, color: Color) {
  c_drawrectanglev(position, size, color);
}

@extern(name: "DrawRectangleRec", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawrectanglerec(rec: Rectangle, color: Color);

@pub
@cold
func draw_rectangle_rec(rec: Rectangle, color: Color) {
  c_drawrectanglerec(rec, color);
}

@extern(name: "DrawRectanglePro", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawrectanglepro(rec: Rectangle, origin: Vector2, rotation: f32, color: Color);

@pub
@cold
func draw_rectangle_pro(rec: Rectangle, origin: Vector2, rotation: f32, color: Color) {
  c_drawrectanglepro(rec, origin, rotation, color);
}

@extern(name: "DrawRectangleLines", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawrectanglelines(pos_x: i32, pos_y: i32, width: i32, height: i32, color: Color);

@pub
@cold
func draw_rectangle_lines(pos_x: i32, pos_y: i32, width: i32, height: i32, color: Color) {
  c_drawrectanglelines(pos_x, pos_y, width, height, color);
}

@extern(name: "DrawRectangleLinesEx", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawrectanglelinesex(rec: Rectangle, line_thick: f32, color: Color);

@pub
@cold
func draw_rectangle_lines_ex(rec: Rectangle, line_thick: f32, color: Color) {
  c_drawrectanglelinesex(rec, line_thick, color);
}

@extern(name: "DrawRectangleRounded", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawrectanglerounded(rec: Rectangle, roundness: f32, segments: i32, color: Color);

@pub
@cold
func draw_rectangle_rounded(rec: Rectangle, roundness: f32, segments: i32, color: Color) {
  c_drawrectanglerounded(rec, roundness, segments, color);
}

@extern(name: "DrawTriangle", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawtriangle(v1: Vector2, v2: Vector2, v3: Vector2, color: Color);

@pub
@cold
func draw_triangle(v1: Vector2, v2: Vector2, v3: Vector2, color: Color) {
  c_drawtriangle(v1, v2, v3, color);
}

@extern(name: "DrawTriangleLines", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawtrianglelines(v1: Vector2, v2: Vector2, v3: Vector2, color: Color);

@pub
@cold
func draw_triangle_lines(v1: Vector2, v2: Vector2, v3: Vector2, color: Color) {
  c_drawtrianglelines(v1, v2, v3, color);
}

@extern(name: "DrawPoly", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawpoly(center: Vector2, sides: i32, radius: f32, rotation: f32, color: Color);

@pub
@cold
func draw_poly(center: Vector2, sides: i32, radius: f32, rotation: f32, color: Color) {
  c_drawpoly(center, sides, radius, rotation, color);
}

@extern(name: "DrawLine3D", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawline3d(start_pos: Vector3, end_pos: Vector3, color: Color);

@pub
@cold
func draw_line_3d(start_pos: Vector3, end_pos: Vector3, color: Color) {
  c_drawline3d(start_pos, end_pos, color);
}

@extern(name: "DrawCube", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawcube(position: Vector3, width: f32, height: f32, length: f32, color: Color);

@pub
@cold
func draw_cube(position: Vector3, width: f32, height: f32, length: f32, color: Color) {
  c_drawcube(position, width, height, length, color);
}

@extern(name: "DrawCubeWires", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawcubewires(position: Vector3, width: f32, height: f32, length: f32, color: Color);

@pub
@cold
func draw_cube_wires(position: Vector3, width: f32, height: f32, length: f32, color: Color) {
  c_drawcubewires(position, width, height, length, color);
}

@extern(name: "DrawSphere", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawsphere(center_pos: Vector3, radius: f32, color: Color);

@pub
@cold
func draw_sphere(center_pos: Vector3, radius: f32, color: Color) {
  c_drawsphere(center_pos, radius, color);
}

@extern(name: "DrawGrid", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawgrid(slices: i32, spacing: f32);

@pub
@cold
func draw_grid(slices: i32, spacing: f32) {
  c_drawgrid(slices, spacing);
}

@extern(name: "DrawFPS", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawfps(pos_x: i32, pos_y: i32);

@pub
@cold
func draw_fps(pos_x: i32, pos_y: i32) {
  c_drawfps(pos_x, pos_y);
}

@extern(name: "DrawText", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawtext(text: Ptr<u8>, pos_x: i32, pos_y: i32, font_size: i32, color: Color);

@pub
@cold
func draw_text(text: String, pos_x: i32, pos_y: i32, font_size: i32, color: Color) {
  c_drawtext(text.c_str(), pos_x, pos_y, font_size, color);
}

@extern(name: "MeasureText", lib: "raylib", cc: cdecl)
@effect(io)
func c_measuretext(text: Ptr<u8>, font_size: i32) -> i32;

@pub
@cold
func measure_text(text: String, font_size: i32) -> i32 {
  return c_measuretext(text.c_str(), font_size);
}

@extern(name: "LoadTexture", lib: "raylib", cc: cdecl)
@effect(io)
func c_loadtexture(file_name: Ptr<u8>) -> Texture2D;

@pub
@cold
func load_texture(file_name: String) -> Texture2D {
  return c_loadtexture(file_name.c_str());
}

@extern(name: "UnloadTexture", lib: "raylib", cc: cdecl)
@effect(io)
func c_unloadtexture(texture: Texture2D);

@pub
@cold
func unload_texture(texture: Texture2D) {
  c_unloadtexture(texture);
}

@extern(name: "IsTextureValid", lib: "raylib", cc: cdecl)
@effect(io)
func c_istexturevalid(texture: Texture2D) -> bool;

@pub
@cold
func is_texture_valid(texture: Texture2D) -> bool {
  return c_istexturevalid(texture);
}

@extern(name: "DrawTexture", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawtexture(texture: Texture2D, pos_x: i32, pos_y: i32, tint: Color);

@pub
@cold
func draw_texture(texture: Texture2D, pos_x: i32, pos_y: i32, tint: Color) {
  c_drawtexture(texture, pos_x, pos_y, tint);
}

@extern(name: "DrawTextureV", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawtexturev(texture: Texture2D, position: Vector2, tint: Color);

@pub
@cold
func draw_texture_v(texture: Texture2D, position: Vector2, tint: Color) {
  c_drawtexturev(texture, position, tint);
}

@extern(name: "DrawTextureEx", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawtextureex(texture: Texture2D, position: Vector2, rotation: f32, scale: f32, tint: Color);

@pub
@cold
func draw_texture_ex(texture: Texture2D, position: Vector2, rotation: f32, scale: f32, tint: Color) {
  c_drawtextureex(texture, position, rotation, scale, tint);
}

@extern(name: "DrawTextureRec", lib: "raylib", cc: cdecl)
@effect(io)
func c_drawtexturerec(texture: Texture2D, source: Rectangle, position: Vector2, tint: Color);

@pub
@cold
func draw_texture_rec(texture: Texture2D, source: Rectangle, position: Vector2, tint: Color) {
  c_drawtexturerec(texture, source, position, tint);
}

@extern(name: "LoadImage", lib: "raylib", cc: cdecl)
@effect(io)
func c_loadimage(file_name: Ptr<u8>) -> Image;

@pub
@cold
func load_image(file_name: String) -> Image {
  return c_loadimage(file_name.c_str());
}

@extern(name: "UnloadImage", lib: "raylib", cc: cdecl)
@effect(io)
func c_unloadimage(image: Image);

@pub
@cold
func unload_image(image: Image) {
  c_unloadimage(image);
}

@extern(name: "ColorToInt", lib: "raylib", cc: cdecl)
@effect(io)
func c_colortoint(color: Color) -> i32;

@pub
@cold
func color_to_int(color: Color) -> i32 {
  return c_colortoint(color);
}

@extern(name: "ColorNormalize", lib: "raylib", cc: cdecl)
@effect(io)
func c_colornormalize(color: Color) -> Vector4;

@pub
@cold
func color_normalize(color: Color) -> Vector4 {
  return c_colornormalize(color);
}

@extern(name: "Fade", lib: "raylib", cc: cdecl)
@effect(io)
func c_fade(color: Color, alpha: f32) -> Color;

@pub
@cold
func fade(color: Color, alpha: f32) -> Color {
  return c_fade(color, alpha);
}

@extern(name: "ColorBrightness", lib: "raylib", cc: cdecl)
@effect(io)
func c_colorbrightness(color: Color, factor: f32) -> Color;

@pub
@cold
func color_brightness(color: Color, factor: f32) -> Color {
  return c_colorbrightness(color, factor);
}

@extern(name: "SetRandomSeed", lib: "raylib", cc: cdecl)
@effect(io)
func c_setrandomseed(seed: u32);

@pub
@cold
func set_random_seed(seed: u32) {
  c_setrandomseed(seed);
}

@extern(name: "GetRandomValue", lib: "raylib", cc: cdecl)
@effect(io)
func c_getrandomvalue(min: i32, max: i32) -> i32;

@pub
@cold
func get_random_value(min: i32, max: i32) -> i32 {
  return c_getrandomvalue(min, max);
}

@extern(name: "CheckCollisionRecs", lib: "raylib", cc: cdecl)
@effect(io)
func c_checkcollisionrecs(rec1: Rectangle, rec2: Rectangle) -> bool;

@pub
@cold
func check_collision_recs(rec1: Rectangle, rec2: Rectangle) -> bool {
  return c_checkcollisionrecs(rec1, rec2);
}

@extern(name: "CheckCollisionCircles", lib: "raylib", cc: cdecl)
@effect(io)
func c_checkcollisioncircles(center1: Vector2, radius1: f32, center2: Vector2, radius2: f32) -> bool;

@pub
@cold
func check_collision_circles(center1: Vector2, radius1: f32, center2: Vector2, radius2: f32) -> bool {
  return c_checkcollisioncircles(center1, radius1, center2, radius2);
}

@extern(name: "CheckCollisionPointRec", lib: "raylib", cc: cdecl)
@effect(io)
func c_checkcollisionpointrec(point: Vector2, rec: Rectangle) -> bool;

@pub
@cold
func check_collision_point_rec(point: Vector2, rec: Rectangle) -> bool {
  return c_checkcollisionpointrec(point, rec);
}
