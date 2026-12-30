# Owl Cursor

A small owl that lives on your mouse pointer. For Windows 10 and 11.

[По-русски](#по-русски)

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

## Use it

Run `owl-cursor.exe`. There is nothing to install. The file is unsigned, so Windows SmartScreen may warn about it.

Right-click the owl's icon near the clock for:

- **Colour:** Midnight, Tawny or Snowy ([picture](docs/colours.png))
- **Size:** Small to Huge
- **Do a trick**
- **Ball of yarn:** something to push around
- **Hide the arrow:** the owl becomes the pointer, and a small orange dot marks the exact click point
- **Start with Windows:** off unless you turn it on
- **Language:** follows Windows, or pick English or Russian
- **Pause** and **Quit**

Every click goes through the owl to whatever is under it. The owl steps aside for full-screen games. It never uses the network. It cannot tell what you type: it only sees the time of the latest input, never which key, and stores none of it. It keeps one file, `%APPDATA%\OwlCursor\settings.txt`.

If the arrow ever stays hidden, start the owl again and quit it from its menu, or sign out and in.

## How it moves

There are no drawn frames. The owl is a skeleton in 3D: a body, a head that turns on its own, wings with separate feathers, legs, tail and ear tufts. Each part is a number chasing a target on a damped spring. A move only sets targets ("wing up, head down"), and the springs add the easing, overshoot and swing. That is why any move can interrupt any other without a jump, and why the owl can face any direction.

- `src/rig.rs`: the parts and their springs
- `src/brain.rs`: what the owl decides to do
- `src/draw.rs`: turns the skeleton into a picture
- `src/win/`: the see-through window, tray menu, and the guard that puts the arrow back. The window's thread never waits for another program; `scout.rs` does that on its own thread

The feet belong to the ground: a planted foot stays exactly where it is on the screen while the body passes over it, then swings ahead.

## Build

```
cargo build --release
cargo test --release
```

The desktop test moves the real mouse for half a minute. On Linux, `docs/make-demo.sh` renders the clip above.

## По-русски

Маленькая сова, которая живёт на курсоре мыши. Скачайте `owl-cursor.exe` и запустите, устанавливать ничего не нужно.

**Если Windows показывает синее окно «Система Windows защитила ваш компьютер»:** нажмите «Подробнее», затем «Выполнить в любом случае». Окно появляется потому, что у файла нет цифровой подписи.

**Как закрыть:** щёлкните правой кнопкой по значку совы возле часов и выберите «Выход». Если значка не видно, нажмите там стрелку ^.

Программа сама говорит по-русски, если Windows на русском. Язык можно сменить в том же меню.

## Thanks

The idea comes from Cat Cursor by @bitan_builds. The owl, its skeleton and the code are original.
