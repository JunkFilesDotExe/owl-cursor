# The owl with wgpu and Tauri

An experiment, not a replacement. The owl's skeleton and moves come from the main program. Here [wgpu](https://wgpu.rs) fills its shapes instead of Direct3D 11, and [Tauri](https://tauri.app) makes the windows, the tray icon and the settings page.

It follows the pointer, reacts to clicks, scales and sleeps. Left out is everything that needs Windows' own calls: hiding the arrow, noticing menus, typing and full-screen programs, the wheel, and shortcuts. Settings are not saved.

## Compared with the released versions

On GitHub's Windows machines, with about 60 frames a second and no real graphics card. Two runs, each with all three programs on the same machine. The owl is at 40%, drawn at every refresh, with the graphics card option on.

| | 1.4 | 1.5 | wgpu and Tauri |
|---|---|---|---|
| Program's own work, mouse still | 1.9% and 2.7% of a core | 1.0% and 1.3% | 3.3% and 5.2% |
| Program's own work, fast mouse | 5.1% and 7.6% | 2.0% and 2.8% | 3.9% and 7.6% |
| Memory | 8 MB | 8 MB | 90 MB |
| Memory with the settings open | 10 MB | 10 MB | 160 to 180 MB, in 6 or 7 processes |
| Time until the owl shows | 60 to 80 ms | 70 to 110 ms | 250 to 410 ms |
| Program file | 0.8 MB | 0.8 MB | 12.5 MB |
| Libraries built in | 25 | 25 | 248 |
| See-through, and clicks fall through | yes | yes | yes |

Memory grows on a real card in every version, because its driver is loaded too. The processor figures leave out the threads of Windows' stand-in for a card.

## Try it

```
cargo build --release
cargo test --release --test picture -- --nocapture
```

`--test compare` measures it against released versions, named by `OWL_14` and `OWL_15`.
