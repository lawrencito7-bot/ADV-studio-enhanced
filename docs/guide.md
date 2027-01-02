# User guide

[Español](guia.md)

The language is set in Settings, **About**.

## Your first stream

1. In **Production**, click **Add input** and choose your camera.
2. In the **Mixer**, click **Add audio** and choose the microphone or mixer.
3. Create a scene for each part of the service with the **+** button in Scenes: Worship, Sermon, Announcements.
4. Open the gear at the top, go to **Streaming**, choose YouTube or Facebook and paste your key.
5. Pick a scene. It appears in **Preview**. The white button (or the space bar) sends it **Live**.
6. Click **Go live**.

Anything on air has a red border.

To stream to YouTube and Facebook at the same time, turn on **Stream to two places at once** in Settings, Streaming. It needs twice the upload speed. If one of them drops, the other keeps going.

## Arrange the picture

- Drag an input in the Preview to move it. Pull a corner or use the mouse wheel to resize it.
- The gear on each input opens four sections: **Place**, **Options** (camera resolution, video file), **Filters** (green screen, color, crop) and **Audio**.
- The same input can be in several scenes: **Add input**, **Already open**.

## Overlays

The eight circles show something on top of any scene, such as a logo. The first click asks what to show; after that, each click shows or hides it. Right-click to change its place, size and entrance. The app uses overlays 6, 7 and 8 for the Bible, subtitles and titles.

## Titles

Type the name and role in the **Titles** tab and click **Show title**. The gear changes the design.

To use your own artwork, made in Canva for example, choose **Your image**. An image shaped like the screen (16:9) covers all of it; a plate is fitted to the name. **Toward the center** and **Upward** move the title.

## Bible

On the **Bible** screen, use **Load Bible** with one of these files:

- a BibleAquifer ZIP such as `Spanish-json.zip`;
- a JSON;
- a TXT with one verse per line: `John 3:16 For God so loved...`

Click to select, Shift + click to select several, double-click to show live. You can also type `John 3:16-18` in the search box.

The gear next to the designs changes the font, size and colors.

## Voice

In the **Voice** tab, download speech recognition once (39 MB). Then click **Listen**. When someone quotes a verse, a card appears with **Show** and **Dismiss**: nothing goes on air until you confirm it, unless you change that in Settings, Voice. Recognition is in Spanish for now.

Live captions are turned on in the same place. The audio never leaves your computer.

## Moments

While you record or stream:

- **Save the last 30 s** turns what just happened into a clip, in the `clips` folder next to your recordings.
- **Mark** notes a moment with a name, such as "Testimony".
- Scene changes, verses and titles are noted on their own.

When you finish, **Copy chapters for YouTube** puts them on the clipboard for the video description. The recording also carries them inside, and leaves them in a `.capitulos.txt` file.

## Phone

In Settings, **Phone**, click **Turn on** and scan the code. The phone and the computer must be on the same WiFi network.

The PIN travels unencrypted on that network. It keeps people from getting in by accident; do not open that port to the internet.

## Network audio and X Air mixers

- **Add audio**, **Audio over WiFi** receives sound from another computer or the mixer with WiFi Audio Sender or VBAN.
- On the **Audio** screen, **X Air mixer** connects to an XR12, XR16 or XR18 by its IP.
- Each channel feeds the mixes M, A and B. **Master and mixes** chooses which one is recorded and which one is streamed.

## Projector and Multiview

In Settings, **Screens**, open the **Clean output** on the projector: it shows only what is on air. **Multiview** shows every scene; one click sends a scene to Preview and two clicks put it on air. Esc closes them.

## Shortcuts

| Key | Action |
|---|---|
| Space | Transition |
| Enter | Cut |
| Ctrl + R | Record or stop |
| Ctrl + G | Save clip |
| Ctrl + K | Mark moment |
| Ctrl + L | Title |
| Ctrl + B | Bible |
| Ctrl + U | Subtitles |
| Ctrl + M | Multiview |
| F1, F2, F3 | Bible, Production, Audio |
| Ctrl + 1 to 8 | Overlays |
| 1 to 9 | Select an input in the scene |

Change them in Settings, **Shortcuts**.

## If something goes wrong

- **The camera is black or says "no signal".** Close other programs using it and click **Reconnect** in the camera's gear.
- **The stream keeps dropping.** Lower the quality in Settings, Picture and quality. Dropped frames are shown at the top.
- **It feels slow.** Try **Graphics card** in the same section.
- **Something else.** In Settings, About, **Open the error log** takes you to `registro.txt`. Attach it to your report, after checking it has no private data.
