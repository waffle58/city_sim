# W1 verdict: PASS WITH CONDITIONS

Judged by an agent standing in for the owner, who authorised it. Build W2 onward; no 512 x 512 GPU test now.
Basis: dam, trench and lake +2 m played in real time off-screen at 3, 10 and 30 s (lake 10 and 30), wide and close, a
frame every 0.125 s. Looked at as frame sequences, not as live video. Cities: Skylines comparison is from memory.

**Rising water looks real.** Dam and lake at 30 s: the edge follows the ground, silt clears, trees go under.
**Arriving water looks fake as built**, at every speed. The causes below are drawing faults, not proof that the method fails.

## Speed: 30 s
* **30 s** is the standard. **10 s** only for small changes (about 1 m or less). **3 s never**: the dam gains 11 m in 0.9 s.
* Even at 30 s the dam gains 8.6 m in the first 2.9 s. Cap the rise near 1 m/s and the front near 20 m/s, and let long
  jobs take longer. The trench front now does 93 m/s at 10 s and 31 m/s at 30 s, while its ripples move at 9 m/s at most.
  (The caps are my judgement; test them.)

## What gives it away (seen in the frames)
1. Trench: a flat white square lands on the pit floor, then the whole pit floor turns to water at once (30 s run: 12.0 to
   12.8 s, mostly white). Worst fault.
2. Two water sheets at one height cut holes: bare bed shows in the full pit for over 1 s at the hand-over (31.0 s), and in
   the river as the lake starts to rise (lake, 5 to 6 s). Water seems to drain before it rises.
3. White foam on dry trench banks before any water comes; a thick surf ring flashes round the pit (18 s).
4. An even white line round still lake edges; the steep river is solid white, not clear.
5. Trees fall all at once in a mat; a few stay floating after the end.
6. The shallow lake is flat grey, and the old river bed shows through it as a dark band.

## Conditions
* **W2**: one owner of the surface at every point, never two sheets at one height. Dry ground gets no foam or wet film.
  Store the distance along the water from its source for W3.
* **W3 (gate)**: the front crosses the floor from the inlet, as a thin, ragged, spreading tongue; no square, no whole-floor
  pop. Speed caps above; ripples match the front. Hand-over without a visible change. Foam only where water moves, none on
  still lake edges; clear streams, white only on real drops. Trees fall singly over time, none left floating. Fix the
  treeless start. A new edit during a fill goes on from the level shown.
  **Judge the trench again at 30 s, close and wide. If it still looks fake, run the 512 x 512 test before W5.**
* **W4**: dragging shows the final shoreline at once as a preview; the fill plays on release. Undo may be quick (10 s).
* **W5**: starts only after the W3 gate. A breach runs on from the live river with no gap, white flash or empty bed.
* **W6**: the same front runs down rills, fills each hollow, then spills. Clear shallow water, not white ribbons.
* **W7**: rise and fall at 30 s or slower; falling water leaves wet ground and no foam line. Show the flood area beforehand.

Frame time is no obstacle: 6.1 to 6.9 ms mean in W1's own runs. First searches (71 to 194 ms) must go to W3's worker.
