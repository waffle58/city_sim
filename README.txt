City Sim
A city builder on real terrain (Godot 4.7 and Rust). Road profiles are its main feature.

Needs: Rust (cargo), Godot 4.7.2, and Git Bash on Windows.
Set GODOT_BIN to the Godot executable if it is not at the path written in tools/dev.sh.

Run from the repository root:
  tools/dev.sh build                       build the bridge library (do this first)
  tools/dev.sh import                      import assets (first checkout)
  DEV_WINDOW=show DEV_TIMEOUT=36000 tools/dev.sh godot
                                           play (without these the window opens
                                           off-screen and closes after 120 s)
  tools/dev.sh test                        Rust tests and every scene in godot/dev/tests
  tools/dev.sh export                      Windows build (needs Godot export templates)

Docs: roadmap.md, docs/HANDOVER.md, docs/ARCHITECTURE.md, docs/AUDIT.md.
