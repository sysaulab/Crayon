use crate::canvas::CrayonCanvas;
use crate::text::TextState;

pub struct PageManager {
    canvas: CrayonCanvas,
    pub default_w: u32,
    pub default_h: u32,
    pub dirty: bool,
    /// Terminal cursor and persistent text defaults for the page.
    pub text: TextState,
    // ── Flipbook (double buffering) ──
    pub flip_mode: bool,
    pub flip_front: Option<CrayonCanvas>,
    pub flip_back: Option<CrayonCanvas>,
}

impl PageManager {
    pub fn new(w: u32, h: u32) -> Self {
        let w = crate::config::clamp_canvas_dimension(w);
        let h = crate::config::clamp_canvas_dimension(h);
        Self {
            canvas: CrayonCanvas::new(w, h),
            default_w: w,
            default_h: h,
            dirty: true,
            text: TextState::new(),
            flip_mode: false,
            flip_front: None,
            flip_back: None,
        }
    }

    pub fn reset(&mut self, w: u32, h: u32) {
        // Defense in depth: every caller is expected to validate first, but a
        // clamped reset can never allocate an unbounded canvas or texture.
        let w = crate::config::clamp_canvas_dimension(w);
        let h = crate::config::clamp_canvas_dimension(h);
        self.canvas = CrayonCanvas::new(w, h);
        self.default_w = w;
        self.default_h = h;
        self.text = TextState::new();
        if self.flip_mode {
            self.flip_front = Some(CrayonCanvas::new(w, h));
            self.flip_back = Some(CrayonCanvas::new(w, h));
        }
        self.dirty = true;
    }

    pub fn current_mut(&mut self) -> &mut CrayonCanvas {
        if self.flip_mode {
            // Drawing to the back buffer does not change what's displayed.
            return self.flip_back.as_mut().expect("flip back buffer");
        }
        self.dirty = true;
        &mut self.canvas
    }

    pub fn current_ref(&self) -> &CrayonCanvas {
        if self.flip_mode {
            return self.flip_back.as_ref().expect("flip back buffer");
        }
        &self.canvas
    }

    /// Borrow the drawing canvas and its terminal text state together.
    pub fn current_mut_with_text(&mut self) -> (&mut CrayonCanvas, &mut TextState) {
        if self.flip_mode {
            (
                self.flip_back.as_mut().expect("flip back buffer"),
                &mut self.text,
            )
        } else {
            self.dirty = true;
            (&mut self.canvas, &mut self.text)
        }
    }

    /// Clear the active page and reset the terminal cursor (keep styling).
    pub fn clear_current(&mut self) {
        if self.flip_mode {
            self.flip_back.as_mut().expect("flip back buffer").clear();
        } else {
            self.canvas.clear();
            self.dirty = true;
        }
        self.text.reset_cursor();
    }

    pub fn displayed_ref(&self) -> Option<&CrayonCanvas> {
        if self.flip_mode {
            return self.flip_front.as_ref();
        }
        Some(&self.canvas)
    }

    /// Mutable access to the buffer being presented this frame (the front in
    /// flipbook mode, else the single canvas). Marks the page dirty so the
    /// change is uploaded.
    pub fn displayed_mut(&mut self) -> &mut CrayonCanvas {
        self.dirty = true;
        if self.flip_mode {
            return self.flip_front.as_mut().expect("flip front buffer");
        }
        &mut self.canvas
    }

    // ── Flipbook (double buffering) ──

    pub fn flip_on(&mut self) {
        if self.flip_mode {
            return;
        }
        let w = self.default_w;
        let h = self.default_h;
        self.flip_mode = true;

        // Seed the front buffer with the current canvas so the first
        // presented frame starts from a visible state, not blank paper.
        let mut front = CrayonCanvas::new(w, h);
        if self.canvas.width == w && self.canvas.height == h {
            front.pixels.copy_from_slice(&self.canvas.pixels);
        }
        self.flip_front = Some(front);
        self.flip_back = Some(CrayonCanvas::new(w, h));
        self.text.reset_cursor();
        self.dirty = true;
    }

    pub fn flip(&mut self) {
        if !self.flip_mode {
            return;
        }
        let w = self.default_w;
        let h = self.default_h;
        let recycled = self.flip_front.take();
        self.flip_front = self.flip_back.take();
        let new_back = match recycled {
            Some(mut c) if c.width == w && c.height == h => {
                c.clear();
                c
            }
            _ => CrayonCanvas::new(w, h),
        };
        self.flip_back = Some(new_back);
        self.text.reset_cursor();
        self.dirty = true;
    }

    pub fn flip_off(&mut self) {
        if !self.flip_mode {
            return;
        }
        // Keep the last presented frame as the ongoing canvas.
        if let Some(front) = self.flip_front.take() {
            self.canvas = front;
        }
        self.flip_mode = false;
        self.flip_back = None;
        self.text.reset_cursor();
        self.dirty = true;
    }
}
