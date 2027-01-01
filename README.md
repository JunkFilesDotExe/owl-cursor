<img src="docs/icon.png" width="128" alt="The owl">

# Owl Cursor

A small owl that lives on your mouse pointer. For Windows 10 and 11.

[По-русски](README.ru.md)

![A tour of the owl's moves](docs/owl.gif)

It walks, hops or flies after the pointer, stamps on a left click, swats on a right click, somersaults when you scroll, carries what you drag, shrinks over menus, spins its head while Windows is busy, and naps when you stop.

It also has moods:

- **Shake the mouse** and it gets dizzy.
- **Stroke it slowly** back and forth and it shuts its eyes and leans in.
- **Type** and it taps along, looking at the text cursor in apps that say where it is.
- **Tease it** with a small quick movement after a rest, and sometimes it pounces.
- **Leave the pointer at the side of the screen** and it hides, then peeks out.
- **By day** it yawns and naps sooner. At night it is livelier.
- Once in a while it loses a feather or coughs up a pellet, as owls do.
- **In the holidays**, from December 15 to January 14, it wears a hat. It counts down the last ten seconds of the year and lets off fireworks. If nobody was there to see it, you find it asleep in the confetti. Snow settles on it while it keeps still and flies off when you shake it. The ball of yarn becomes a string of lights, and the owl gets tangled in it. **Holidays** in the settings turns this off.

## Use it

Run `owl-cursor.exe`. The first time, the settings open and you choose: **Just run it** leaves everything as it is, and **Install** copies the owl into your own folder and adds it to the Start menu and to Windows' list of installed apps. It needs no administrator, and removing it there removes all of it. It asks about your settings. Then the owl flies to its icon and shows you where it lives. A newer version takes the place of an older one that is running. The file is unsigned, so Windows SmartScreen may warn about it.

Right-click the owl's icon near the clock for:

- **Colour:** Midnight, Tawny or Snowy ([picture](docs/colours.png))
- **Size:** Small to Huge
- **Do a trick**
- **Ball of yarn:** something to push around
- **High performance:** draw at every refresh of the screen. Smoother on fast screens, but uses more of the processor
- **Hide the arrow:** the owl becomes the pointer, and a small orange dot marks the exact click point
- **Start with Windows:** off unless you turn it on
- **Language:** follows Windows, or pick English or Russian
- **Settings:** all of this in one window with an owl to play with, plus any size from 40% to 200%, full frame rate even when the owl rests or sleeps, shortcuts for pausing and for a trick, and drawing with the graphics card
- **Where the owl stands**, in the settings: on the arrow, or beside it so that you see what you point at. Drag the small owl around the circle to choose the side, and set the distance. The owl walks and flies around that space, and goes to the other side where the screen ends. Switch the place off, and the owl only keeps its distance: it stays where it is, steps aside when the pointer comes too close and follows when it goes far away
- **Free owl**, in the settings: it leaves the arrow alone and lives on your desktop. With nothing open it walks around, chases its ball of yarn and naps in a corner. Otherwise it sits on your windows or on the taskbar, stays off what you are working on and flies away when its window moves. Click it to play, stroke it, or call it over with a shortcut or from its menu
- **Mischief**, a slider for the free owl. **Good owl** minds its own business. **Cheeky** sheds feathers on your work, unrolls its yarn across everything and makes a grab for your pointer. **Absolute menace** flies off with the pointer until you shake it loose or click, walks mud across the screen and drags in notes that it wrote. **Ctrl + Alt + B** sends it to bed at once, and all of it is gone
- **Pause** and **Quit**

Can't find the icon? Start `owl-cursor.exe` again and the settings open.

Every click goes through the owl to whatever is under it. The free owl takes the clicks on itself and nothing else. The owl steps aside for full-screen games. The free owl reads where windows are, and never moves or changes them, however bad it may be. While it carries your pointer off, a click only makes it let go. It cannot tell what you type: it only sees the time of the latest input, never which key, and stores none of it. If you set a shortcut, Windows tells it when that one combination is pressed, and nothing else. It keeps its settings in one file, `%APPDATA%\OwlCursor\settings.txt`.

The settings window is a small web page inside the program, shown by the WebView2 that comes with Windows. It loads nothing from the internet and runs only while it is open. WebView2 keeps its own files in `%LOCALAPPDATA%\OwlCursor`. If it is missing or makes trouble, the owl has a plain window instead: write `plain_settings=yes` into the settings file.

## Updates

About once a day the owl asks GitHub for the number of the newest version. When there is one, it plants a small sign by its icon near the clock. Click the sign to update. If you leave it, the owl takes the sign away and carries a letter for a minute, once a day. The update waits at the top of the icon's menu all the time.

Nothing is installed without your click, and only programs signed with the owner's key are accepted. The request holds nothing about you or your PC. GitHub sees the address it comes from, as with any download. **Check now** in the settings asks at once. You can switch the whole thing off there; then the owl never uses the network.

If the arrow ever stays hidden, start the owl again and quit it from its menu, or sign out and in.

## How it moves

There are no drawn frames. The owl is a skeleton in 3D: a body, a head that turns on its own, wings with separate feathers, legs, tail and ear tufts. Each part is a number chasing a target on a damped spring. A move only sets targets ("wing up, head down"), and the springs add the easing, overshoot and swing. That is why any move can interrupt any other without a jump, and why the owl can face any direction.

- `src/rig.rs`: the parts and their springs
- `src/brain.rs`: what the owl decides to do
- `src/zone.rs`: how it keeps clear of the pointer
- `src/roam.rs`: what the free owl does all day
- `src/mischief.rs`, `src/note.rs`: what it gets up to, and what it writes about it
- `src/draw.rs` and `src/ink.rs`: turn the skeleton into a picture
- `src/shapes.rs`, `src/owl.hlsl` and `src/gpu.rs`: the same picture, filled by a graphics card instead. After changing the shader, run `cargo test --release --test gpu` with `OWL_SHADERS=src` on Windows
- `src/win/`: the see-through window, tray menu, settings window, and the guard that puts the arrow back. The window's thread never waits for another program; `scout.rs` does that on its own thread

The feet belong to the ground: a planted foot stays exactly where it is on the screen while the body passes over it, then swings ahead.

## Build

```
rustup target add wasm32-unknown-unknown   # the owl on the settings page
cargo build --release
cargo test --release
```

Start the owl with `--dev`, or with `OWL_DEV=1` set, and its menu gets a **Dev** part: hold up the new year, set the clock, try on the hats, see the introduction again, pretend that there is an update or start one of its pranks. None of it reaches your settings.

The desktop test moves the real mouse for half a minute. The long ones need `--features long-tests`. On Linux, `docs/make-demo.sh` renders the clip above.

## Thanks

The idea comes from Cat Cursor by @bitan_builds. The owl, its skeleton and the code are original.

## Licence

Source-available under [MIT + NO CLAUDE (MITNC-1.0)](LICENSE). The libraries it uses keep their own licences.
