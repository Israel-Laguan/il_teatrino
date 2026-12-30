# Demo checkpoints

Run `python3 -m tools.rendering.demos scenes --check` from a fresh clone with the Python dependencies. Playback also needs the external pack, generated props and the live Jackdaw project. Use `python3 -m tools.rendering.demos assets FOLDER` on Linux x86_64, set JACKDAW_WORKSPACE to that folder, run `python3 -m tools.verification.session OUT` and then `python3 -m tools.rendering.demos capture OUT NAME`.

For each cut, import the listed models and embedded clips, restore transforms and camera from BSN, then sample the extracted score on the 30 fps timeline. Compare clip-only and acting rows at the frames below. The original [manifest](../../scenes/demos/manifest.json) records driver-specific sheet hashes. No images were regenerated.

## wave • Look, smile and wave

[Scene](../../scenes/demos/wave.bsn) · [Scores](fixtures/wave.json) · Frames 0, 30, 42, 52, 62, 112

Models and props: models/rocketbox/v2/Female_Adult_01.mid.glb. Clips in actor order: wave. Track windows in seconds: 0.3–4.3.

Replay faceLimits, look, tracks.

## walk • Walk and talk

[Scene](../../scenes/demos/walk.bsn) · [Scores](fixtures/walk.json) · Frames 0, 24, 48, 72, 96, 120

Models and props: models/rocketbox/v2/Male_Adult_01.mid.glb. Clips in actor order: walk. Track windows in seconds: 0.0–4.0.

Replay faceLimits, gestures, look, tracks, visemes.

## phone-read • Pick up a phone and read

[Scene](../../scenes/demos/phone-read.bsn) · [Scores](fixtures/phone-read.json) · Frames 0, 26, 40, 58, 78, 116

Models and props: models/rocketbox/acting_phone.glb, models/rocketbox/v2/Female_Adult_01.mid.glb. Clips in actor order: phone_text. Track windows in seconds: 0.0–4.0.

Replay faceLimits, grip, look, tracks.

## phone-react • React to a message

[Scene](../../scenes/demos/phone-react.bsn) · [Scores](fixtures/phone-react.json) · Frames 0, 34, 48, 70, 92, 116

Models and props: models/rocketbox/acting_phone.glb, models/rocketbox/v2/Male_Adult_01.mid.glb. Clips in actor order: phone_text. Track windows in seconds: 4.0–8.0.

Replay faceLimits, grip, look, tracks.

## baton • A baton in both hands

[Scene](../../scenes/demos/baton.bsn) · [Scores](fixtures/baton.json) · Frames 0, 24, 48, 72, 96, 120

Models and props: models/canonical/prop_baton.glb, models/rocketbox/v2/Male_Adult_01.mid.glb. Clips in actor order: idle_breathe. Track windows in seconds: 0.0–4.0.

Replay faceLimits, grip, look, tracks.

## eye-contact • One looks away and back

[Scene](../../scenes/demos/eye-contact.bsn) · [Scores](fixtures/eye-contact.json) · Frames 0, 30, 52, 66, 90, 116

Models and props: models/rocketbox/v2/Female_Adult_01.mid.glb, models/rocketbox/v2/Male_Adult_01.mid.glb. Clips in actor order: talk, listen. Track windows in seconds: 3.0–7.0, 2.0–6.0.

Replay faceLimits, gestures, look, tracks, visemes.

## point • A child follows a pointing hand

[Scene](../../scenes/demos/point.bsn) · [Scores](fixtures/point.json) · Frames 0, 28, 40, 58, 84, 116

Models and props: models/canonical/prop_baton.glb, models/rocketbox/v2/Female_Child_01.mid.glb, models/rocketbox/v2/Male_Adult_01.mid.glb. Clips in actor order: idle_breathe, idle_breathe. Track windows in seconds: 0.0–4.0, 0.0–4.0.

Replay faceLimits, gestures, look, tracks.

## handoff • From hand to hand and down

[Scene](../../scenes/demos/handoff.bsn) · [Scores](fixtures/handoff.json) · Frames 0, 30, 46, 66, 90, 120

Models and props: models/canonical/prop_baton.glb, models/rocketbox/v2/Female_Adult_01.mid.glb. Clips in actor order: idle_breathe. Track windows in seconds: 0.0–4.0.

Replay faceLimits, grip, look, tracks.

## talk • Silent talking in close-up

[Scene](../../scenes/demos/talk.bsn) · [Scores](fixtures/talk.json) · Frames 8, 22, 40, 58, 80, 108

Models and props: models/rocketbox/v2/Female_Adult_01.mid.glb. Clips in actor order: talk. Track windows in seconds: 8.0–12.0.

Replay faceLimits, gestures, look, tracks, visemes.

## news • Good news turns bad

[Scene](../../scenes/demos/news.bsn) · [Scores](fixtures/news.json) · Frames 0, 26, 46, 66, 90, 120

Models and props: models/rocketbox/v2/Male_Adult_01.mid.glb. Clips in actor order: talk. Track windows in seconds: 9.0–13.0.

Replay faceLimits, gestures, look, tracks.
