# Backlog

Deferred work, to do when the weekly usage limit allows.

## Audio
- Gunshots sound like a toy (user listened to shots_street.wav on 2026-12-18). They need a heavier low-end body, a sharper supersonic crack, mechanical detail and believable street and outdoor echoes. Use different weapon models, not just a seed change.
- Weak spots the audio agent found itself:
  - gull and bird calls (simple FM)
  - thunder
  - gunshot echoes
  - glass and crash sounds peaking at the limiter
  - missing propagation delay for distant sounds
  - only one global reverb zone
  - no device-change handling in the mixer
  - linear-interpolation resampling
- The user listened to the hatchback and bus engines, the police siren pass-by, the city ambience and the gravel footsteps on 2026-12-18 and approved them.
- Hybrid plan: replace the weakest sounds with CC0 recordings. Only Kenney, Freesound (CC0 filter) and OpenGameArt (CC0) qualify. Before each download, ask the user, giving the file, source and size.

## World
- City outlines are near-circular; make them organic, following terrain and coast.
- The motorway is only about 20 km. Add proper interchanges and a full link between the three cities.
- Generation takes 2.2–2.5 s against a 2 s target.
- Far LOD in dense city centres is about 13k triangles against a 2k target.
- Add an airfield, hedgerows and road-sign text.

## Models
- Vehicle shells are single-sided, so pillars and roof show through in the first-person interior.
- Opening a door shows the interior through the gap instead of a door frame.
- Skirts and coats clip through the legs on long strides.
- The bus and truck lack dual rear wheels, and the van lacks cargo rear doors.

## Renderer
- Foliage alpha test costs about 3 ms.
- The glyph atlas reset can corrupt one frame of text.
- No rain particles or wet-road reflections.
- Blob shadows are not placed on the ground.
- renderdemo uses a real Istanbul place name ("Karaköy Rıhtımı"); replace it with a fictional one.

## Not started yet
- Interiors: every building enterable, generated on entry from world seed + building id, working fixtures, live TV channels. A brief existed; it was stopped before it wrote anything, to save the weekly limit.
- Traffic and pedestrian AI, full HUD and menus, weapons, wanted level and police/jandarma, missions, save/load, own scripting language and mod loader.
