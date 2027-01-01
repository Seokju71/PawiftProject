// 12: Interactive raylib Snake game (WASD / arrow keys, R to restart)
// Run with: make snake   (or: pawift run examples/ex12_raylib_snake.sw)
// Interactive window example; intentionally excluded from `make examples`.
module ex12_raylib_snake;

import raylib;

const GRID_W: i32 = 24;
const GRID_H: i32 = 18;
const CELL: i32 = 28;
const HUD_H: i32 = 56;
const START_LEN: i32 = 4;
const BASE_TICK: f32 = 0.14f32;
const MIN_TICK: f32 = 0.055f32;
const TICK_STEP: f32 = 0.004f32;

// 0 = running, 1 = game over, 2 = paused
var g_status: i32;
var g_len: i32;
var g_score: i32;
var g_dir_x: i32;
var g_dir_y: i32;
var g_next_x: i32;
var g_next_y: i32;
var g_food_x: i32;
var g_food_y: i32;
var g_timer: f32;
var g_sx: [i32; 512];
var g_sy: [i32; 512];

func is_on_snake(x: i32, y: i32) -> bool {
  for i: i32 in 0..<g_len {
    if g_sx[i] == x && g_sy[i] == y {
      return true;
    }
  }
  return false;
}

func spawn_food() {
  var tries: i32 = 0;
  while tries < 1024 {
    let x: i32 = raylib.get_random_value(0, GRID_W - 1);
    let y: i32 = raylib.get_random_value(0, GRID_H - 1);
    if !is_on_snake(x, y) {
      g_food_x = x;
      g_food_y = y;
      return;
    }
    tries = tries + 1;
  }
  // Board is effectively full: scan for any free cell.
  for y: i32 in 0..<GRID_H {
    for x: i32 in 0..<GRID_W {
      if !is_on_snake(x, y) {
        g_food_x = x;
        g_food_y = y;
        return;
      }
    }
  }
  g_status = 1;
}

func reset_game() {
  g_status = 0;
  g_len = START_LEN;
  g_score = 0;
  g_dir_x = 1;
  g_dir_y = 0;
  g_next_x = 1;
  g_next_y = 0;
  g_timer = 0.0f32;

  let two: i32 = 2;
  let start_x: i32 = idiv(GRID_W, two) - START_LEN;
  let start_y: i32 = idiv(GRID_H, two);
  // Head (index 0) starts on the right so the initial move to the right is valid.
  for i: i32 in 0..<START_LEN {
    g_sx[i] = start_x + (START_LEN - 1 - i);
    g_sy[i] = start_y;
  }
  spawn_food();
}

func current_tick() -> f32 {
  let t: f32 = BASE_TICK - (g_score as f32) * TICK_STEP;
  if t < MIN_TICK {
    return MIN_TICK;
  }
  return t;
}

func queue_direction(dx: i32, dy: i32) {
  // Disallow reversing into the body; compare against current direction.
  if dx == -g_dir_x && dy == -g_dir_y {
    return;
  }
  if dx == g_dir_x && dy == g_dir_y {
    return;
  }
  g_next_x = dx;
  g_next_y = dy;
}

func handle_input() {
  if raylib.is_key_pressed(raylib.KEY_W) || raylib.is_key_pressed(raylib.KEY_UP) {
    queue_direction(0, -1);
  }
  if raylib.is_key_pressed(raylib.KEY_S) || raylib.is_key_pressed(raylib.KEY_DOWN) {
    queue_direction(0, 1);
  }
  if raylib.is_key_pressed(raylib.KEY_A) || raylib.is_key_pressed(raylib.KEY_LEFT) {
    queue_direction(-1, 0);
  }
  if raylib.is_key_pressed(raylib.KEY_D) || raylib.is_key_pressed(raylib.KEY_RIGHT) {
    queue_direction(1, 0);
  }
  if raylib.is_key_pressed(raylib.KEY_P) || raylib.is_key_pressed(raylib.KEY_SPACE) {
    if g_status == 0 {
      g_status = 2;
    } else if g_status == 2 {
      g_status = 0;
    }
  }
  if g_status == 1 && raylib.is_key_pressed(raylib.KEY_R) {
    reset_game();
  }
}

func step_snake() {
  g_dir_x = g_next_x;
  g_dir_y = g_next_y;

  let nx: i32 = g_sx[0] + g_dir_x;
  let ny: i32 = g_sy[0] + g_dir_y;

  // Wall collision.
  if nx < 0 || nx >= GRID_W || ny < 0 || ny >= GRID_H {
    g_status = 1;
    return;
  }

  let eating: bool = nx == g_food_x && ny == g_food_y;
  if eating && g_len < 512 {
    g_len = g_len + 1;
  }

  // Shift body toward the tail; head becomes index 0.
  var i: i32 = g_len - 1;
  while i > 0 {
    g_sx[i] = g_sx[i - 1];
    g_sy[i] = g_sy[i - 1];
    i = i - 1;
  }
  g_sx[0] = nx;
  g_sy[0] = ny;

  // Self collision (skip head itself).
  for j: i32 in 1..<g_len {
    if g_sx[j] == nx && g_sy[j] == ny {
      g_status = 1;
      return;
    }
  }

  if eating {
    g_score = g_score + 1;
    spawn_food();
  }
}

func draw_board() {
  let bg0: Color = raylib.rgba(18, 24, 22, 255);
  let bg1: Color = raylib.rgba(22, 30, 27, 255);
  let grid_line: Color = raylib.rgba(32, 44, 39, 255);
  let border: Color = raylib.rgba(80, 120, 96, 255);

  raylib.draw_rectangle(0, 0, GRID_W * CELL, HUD_H, bg1);
  for y: i32 in 0..<GRID_H {
    for x: i32 in 0..<GRID_W {
      let px: i32 = x * CELL;
      let py: i32 = HUD_H + y * CELL;
      if ((x + y) & 1) == 0 {
        raylib.draw_rectangle(px, py, CELL, CELL, bg0);
      } else {
        raylib.draw_rectangle(px, py, CELL, CELL, bg1);
      }
      raylib.draw_rectangle_lines(px, py, CELL, CELL, grid_line);
    }
  }
  raylib.draw_rectangle_lines(0, HUD_H, GRID_W * CELL, GRID_H * CELL, border);
}

func draw_entities() {
  let food: Color = raylib.rgba(240, 92, 74, 255);
  let food_hi: Color = raylib.rgba(255, 196, 120, 255);
  let body: Color = raylib.rgba(88, 200, 122, 255);
  let body_alt: Color = raylib.rgba(64, 168, 102, 255);
  let head: Color = raylib.rgba(170, 245, 150, 255);
  let eye: Color = raylib.rgba(14, 20, 18, 255);

  let two: i32 = 2;
  let half: i32 = idiv(CELL, two);
  let fx: i32 = g_food_x * CELL;
  let fy: i32 = HUD_H + g_food_y * CELL;
  raylib.draw_circle(fx + half, fy + half, (CELL as f32) * 0.36f32, food);
  raylib.draw_circle(fx + half - 3, fy + half - 3, 3.0f32, food_hi);

  var i: i32 = g_len - 1;
  while i >= 0 {
    let px: i32 = g_sx[i] * CELL;
    let py: i32 = HUD_H + g_sy[i] * CELL;
    if i == 0 {
      let two: i32 = 2;
  let half: i32 = idiv(CELL, two);
      raylib.draw_rectangle(px + 2, py + 2, CELL - 4, CELL - 4, head);
      raylib.draw_circle(px + half - 4, py + half - 3, 2.4f32, eye);
      raylib.draw_circle(px + half + 4, py + half - 3, 2.4f32, eye);
    } else if (i & 1) == 0 {
      raylib.draw_rectangle(px + 3, py + 3, CELL - 6, CELL - 6, body);
    } else {
      raylib.draw_rectangle(px + 3, py + 3, CELL - 6, CELL - 6, body_alt);
    }
    i = i - 1;
  }
}

func draw_hud() {
  let text: Color = raylib.rgba(222, 236, 226, 255);
  let dim: Color = raylib.rgba(132, 156, 142, 255);
  let panel: Color = raylib.rgba(26, 36, 32, 255);

  raylib.draw_rectangle(0, 0, GRID_W * CELL, HUD_H, panel);
  raylib.draw_text("SNAKE", 16, 18, 24, text);
  raylib.draw_text("SCORE \(g_score)", 180, 18, 22, text);
  raylib.draw_text("LEN \(g_len)", 340, 18, 22, text);
  raylib.draw_text("WASD/Arrows  P pause  R restart  ESC quit", 470, 22, 15, dim);
}

func draw_overlay() {
  if g_status == 0 {
    return;
  }
  let shade: Color = raylib.rgba(6, 10, 9, 190);
  let title: Color = raylib.rgba(255, 230, 150, 255);
  let sub: Color = raylib.rgba(222, 236, 226, 255);
  let board_h: i32 = GRID_H * CELL;
  let two: i32 = 2;
  let cx: i32 = idiv(GRID_W * CELL, two);
  let cy: i32 = HUD_H + idiv(board_h, two);

  raylib.draw_rectangle(0, HUD_H, GRID_W * CELL, board_h, shade);
  if g_status == 1 {
    raylib.draw_text("GAME OVER", cx - 118, cy - 42, 40, title);
    raylib.draw_text("Score \(g_score)  -  Press R to restart", cx - 132, cy + 16, 20, sub);
  } else {
    raylib.draw_text("PAUSED", cx - 86, cy - 28, 40, title);
    raylib.draw_text("Press P or Space to resume", cx - 126, cy + 28, 20, sub);
  }
}

func main() -> i32 {
  raylib.init_window(GRID_W * CELL, HUD_H + GRID_H * CELL, "Pawift Snake");
  raylib.set_target_fps(60);
  let seed: u32 = (raylib.get_time() * 1000000.0f64) as u32;
  raylib.set_random_seed(seed + 1);
  reset_game();

  let bg: Color = raylib.rgba(18, 24, 22, 255);
  while !raylib.window_should_close() {
    handle_input();

    if g_status == 0 {
      g_timer = g_timer + raylib.get_frame_time();
      let tick: f32 = current_tick();
      if g_timer >= tick {
        g_timer = g_timer - tick;
        step_snake();
      }
    }

    raylib.begin_drawing();
    raylib.clear_background(bg);
    draw_board();
    if g_status != 1 {
      draw_entities();
    }
    draw_hud();
    draw_overlay();
    raylib.end_drawing();
  }

  raylib.close_window();
  return 0;
}
