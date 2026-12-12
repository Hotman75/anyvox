# Fixtures

Server frames recorded against the real Gemini Live Translate service
(`gemini-4-live-translate`), stripped of every piece of content:

- audio data is replaced by its size, `"<N bytes>"`;
- transcription text is replaced by its length, `"<N chars>"`;
- session resumption handles are replaced by `"<handle>"`;
- the client side (key, setup, audio sent) was never recorded.

When loaded, `anyvox_fake_gemini::scenario::Recording` puts back synthetic
content of the same size (a quiet sawtooth and `x` letters), so the replay has
the real timing, sizes, order and close codes of the service, but no real
audio and no real text.

Each line holds `t_ms`, the time since the connection opened, and `frame`:
`"binary"` (every server frame observed was binary) with a `message`, or
`"close"` with `code` and `reason`.

| File | What it shows |
|---|---|
| `normal-wav.jsonl` | A short spoken file translated end to end, then a normal `1000` close. |
| `invalid-key.jsonl` | `1007` "API key not valid" about 90 ms after opening, before `setupComplete`. |
| `second-setup.jsonl` | `1007` after a second `setup` message on an open session. |
| `goaway.jsonl` | Start and end of a session kept open past `goAway`: the first 12 s, then from 5 s before `goAway` to the `1008` closure 50 s later. The hour in between was cut. |
