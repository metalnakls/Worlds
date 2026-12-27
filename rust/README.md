# Show My World for Horizon

Adapted from Miraculixx's worlds-preview. MCUI selects the world folder or server address before the shared panorama pass. The same saved camera and atlas upload continue through Home, Options and nested screens. The launcher and client share the same draw hook. An unread or missing preview uses a neutral sky and lake panorama until the destination has its own capture. It is generated in memory and never saved as a world image. Disabling Show My World restores the stock background. In-world menus retain their live view. The frame adapter requests all six faces on the first paused frame so a quick disconnect can refresh the preview. Background captures still take one face per frame. A first visit also seeds the server panorama after eight seconds of play. Failed captures retry at 20 and 45 seconds. Leaving cancels unfinished cubes. The library stores a local equirectangular preview in cache/panoramas using distinct hashed keys for worlds and servers. Only render frames are used. No desktop images or server requests are involved.

Build with ./dev mods show_my_world mcui in MCR. Use an isolated profile, pause in a world, return to Home and check the matching card, missing previews, re-entry fade and fallback when disabled.

The saved heading and camera coordinates follow the local RGBA bytes. Old files still load. If the starting camera has moved by more than one block or the old file lacks a location, the first playable frame replaces the preview directly. The entry hook reads the live camera angles and vertical field of view from Horizon. The presentation hook advances the transition only after a drawn frame. Check a delayed join, a window resize and a camera facing across the panorama seam.

Save and Quit starts the return in the shared local and multiplayer close action.
The saving hook paints the paused preview under Horizon’s own progress UI. The
same camera continues on Home while the card list reloads. Test a fast local
save and a saved-server disconnect. Explicit saves and quitting the client
must leave the normal save UI alone.

## In-game settings

Capture on pause controls new recordings only. Existing previews remain readable. Panorama transitions control entry and return fades. Check both directions after restart.

Home and joining use a 2048 × 1024 sphere (8 MiB per new preview) and uploads a moving 1024 × 512 window to the existing atlas. Older 1024 × 512 previews still load. Server visits seed a missing high-resolution preview after eight seconds when recording is enabled. Pausing updates it.

The server connection selects the preview for direct joins, reconnects and transfers. During a server pack reload the connection HUD keeps drawing the panorama, status and Cancel button. A late reload keeps that view in place until it finishes. No extra progress bar is painted over gameplay. A new atlas invalidates the upload even if its address is unchanged. Check both cached and first-time joins. Only transition to the live camera when both overlays are gone. Verify the saved server with a resource pack.
