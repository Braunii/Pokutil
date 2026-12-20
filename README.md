# Pokutil

Desktop toolbox for Pokémon games, fan games and ROM hacks, built with Rust + Iced.

Run: `cargo run --release`

Tools: Pokédex · Team Builder (Smogon sets, enemy comparison) · Catch Rate calculator · Games (info blocks + Pokédex tracker).
Click a tool in the sidebar to open a tab; drag a tab onto the edge of a pane to split, or its centre to move it.

Data lives in `~/.local/share/pokutil` (config, data/, images/, cache/).
Cloud: top bar → "Add cloud" (Cloudflare R2 account ID, access key, secret, bucket). Changes upload automatically; "Load from cloud" downloads manually.
Thumbnails: click an image slot, then paste (Ctrl+V), drop a file on the window, or use Browse.

Games: a field of type **Section** holds other fields (including more sections) so you can nest as deep as you like. The filter box above a game's Info view searches block titles, field names and values, and shows the matching fields with the sections they sit in.
