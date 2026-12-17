local CFG = {
  -- canvas / timing
  W = 960, H = 640, FPS = 60,

  -- dial
  DIAL_MAX = 12,
  EARLY_THRESHOLD = 4,     -- dial >= 4 on arrival home = Golden Hour Hero

  -- hunger / candy / dog
  HUNGER_MAX = 4,
  CANDY_START = 2,
  SNIFF_MAX = 3,

  -- costs (time pips)
  WALK_COST = 2,
  RUN_COST = 1,
  SHORTCUT_COST = 1,
  MINIGAME_COST = 2,
  LUNCH_COST = 1,
  DOG_LEAD_COST = 1,
  DOG_LEAD_DIAL_MAX = 4,   -- only usable at Golden Hour or later

  -- hunger costs
  RUN_HUNGER = 1,
  PHYSICAL_MG_HUNGER = 1,

  -- colors (hex / X11 names)
  PAPER = "#f5efe0",
  INK = "#2b2b2b",
  DIAL_OK = "#4a7c59",
  DIAL_WARN = "#c9a227",
  DIAL_BAD = "#b23a48",
  HUNGER = "#d9822b",
  CANDY = "#e05a8a",
  DOG = "#8b5a2b",
  UI_BG = "#2d4a33",
  UI_BG_HOVER = "#3a5a40",
  UI_DISABLED = "#7a7a7a",
  PANEL_BG = "#efe6cf",
  WHITE = "#ffffff",
}

return CFG