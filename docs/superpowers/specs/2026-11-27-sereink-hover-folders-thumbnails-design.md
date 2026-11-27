# SereinK: hover counts, folder discoverability, share picker thumbnails

Approved 2026-11-27 by owner. Picks: hover counts = B, thumbnails = one-shot cached (b),
RAM = reduce bounds without removing features. Folder feature already exists and needs only
discoverability.

## Goals

- Hovering a guild rail icon shows the guild name plus total members and online members.
- Server folders can be found without guessing; grouping still works by drag or context menu.
- The screen-share picker shows a small thumbnail per source so the right window is chosen.
- Lower RAM growth without removing visible features.

## Non-goals / anti-goals

- No fabricated counts: never show a number that is not sourced from gateway or guild profile.
- No per-guild background polling or unbounded network requests.
- No live N-way screen capture for picker thumbnails (kills CPU/GPU).
- No change to rendering cadence or removal of blur/transparency/cosmetics.

## Design

1. **Guild counts (B).** Add a bounded per-guild count cache in client-core state, filled from
   `GUILD_MEMBER_LIST_UPDATE` (`member_count` / `groups`) already decoded by the gateway and
   from a bounded one-shot guild-profile request on first hover (TTL ~5 min, max ~256 entries).
   New event carries `{guild, members, online}`; UI tooltip renders it. Failure -> name only.
   Wire shapes stay labeled unverified in docs.

2. **Folders.** Already implemented end to end. Add a clearer entry in the server right-click
   menu so grouping is discoverable; do not change model/storage.

3. **Share thumbnails (b).** On picker open, capture one downscaled frame per visible source,
   cache as small egui textures (bounded, LRU). Windows uses GDI one-shot capture; protected
   or minimized windows fall back to the existing kind icon. Live preview during an active
   share stays unchanged. Tabs: Applications / Entire Screen.

4. **RAM.** Tighten decoded-image cache bounds further where they are already LRU-bounded;
   keep every feature and every visual setting intact.

## Verification

Local build is unavailable (no MSVC linker); use the GitHub Actions fast build, then hand a
binary to the owner. Format with `cargo +1.98.1 fmt --all`.
