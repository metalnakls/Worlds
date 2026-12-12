# Show My World for Horizon

Adapted from Miraculixx's worlds-preview. MCUI passes the selected world folder or server address to the optional home integration. The frame adapter starts a six-face capture on pause. The library stores a local equirectangular preview in cache/panoramas using distinct hashed keys for worlds and servers. Only render frames are used. No desktop images or server requests are involved.

Build with ./dev mods show_my_world mcui in MCR. Use an isolated profile, pause in a world, return to Home and check the matching card, missing previews, re-entry fade and fallback when disabled.

The saved heading follows the RGBA bytes. Older previews without a heading assume the player resumes looking in the saved direction. The entry hook reads the live camera angles and vertical field of view from Horizon. The presentation hook advances the transition only after a drawn frame. Check a delayed join, a window resize and a camera facing across the panorama seam.
