//! Usage text of the console.

/// Usage text.
pub const USAGE: &str = "\
Usage:
  anyvox-cli devices
      List audio endpoints and the virtual cable status.

  anyvox-cli apps
      List the applications that have an audio session (playing ones
      first), with their stable identifier, and whether per-application
      capture works on this system.

  anyvox-cli capture-app --app <id or name> --output <out.wav> [--secs <n>]
      Record one application (and the processes it starts) into a mono
      48 kHz WAV file, following it if it restarts.
        --app   identifier or name shown by `apps` (name: case-insensitive).
        --secs  recording length (default 10).

  anyvox-cli run --input <in.wav> --output <out.wav> --languages <mine>:<theirs>
                 [--to file|cable] [--tail-secs <n>] [--latency-ms <n>]
                 [--metrics-json <metrics.json>]
      Play a mono or stereo 48 kHz WAV file as the microphone, translate it
      through a local fake Gemini server (never the real service), and save
      what the call would hear into <out.wav>.
        --to file    (default) record the engine output directly.
        --to cable   play into the virtual cable and record its recording end.
        --tail-secs  keep running after the input ends (default 4).
        --latency-ms latency injected by the fake server (default none).
        --metrics-json  write the measurements (per-sentence latencies,
                     completeness, sessions, errors) to this JSON file.

  anyvox-cli speech --output <speech.wav> [--sentences <s,s,...>]
                    [--gap-ms <n>] [--seed <n>] [--lead-ms <n>]
      Write synthetic speech-like sentences (no real voice) at 48 kHz, mono:
      a lead silence, then each sentence followed by the gap.
        --sentences  sentence lengths in seconds (default 0.6,2,4).
        --gap-ms     silence after each sentence (default 3000).
        --seed       random seed of the syllables (default 1).
        --lead-ms    silence before the first sentence (default 1000).

  anyvox-cli two-way --mic <mine.wav> (--call <theirs.wav> | --call-app <id or name>)
                     --sent <sent.wav> --heard <heard.wav> --languages <mine>:<theirs>
                     [--to file|cable] [--tail-secs <n>] [--latency-ms <n>]
                     [--metrics-json <metrics.json>]
      Play one mono or stereo 48 kHz WAV file as the microphone and another
      as the call application (or capture a real application playing sound),
      translate both directions through a local fake Gemini server (never
      the real service), and save what the call would hear into <sent.wav>
      and what the user would hear into <heard.wav>. With files only and
      --to file, no device is used.
        --call-app   application captured by process, as shown by `apps`
                     (waited for up to 15 s).
        --to file    (default) record what goes to the call directly.
        --to cable   play it into the virtual cable and record its
                     recording end.
        --tail-secs  keep running after the longer input ends (default 4;
                     with --call-app, after the microphone file ends).
        --latency-ms latency injected by the fake server (default none).
        --metrics-json  write the measurements of both directions (latency,
                     completeness, cross-talk, sessions, errors) to this file.

  anyvox-cli listen --app <id or name> --heard <heard.wav> --languages <mine>:<theirs>
                    [--secs <n>] [--listen-volume <percent>] [--latency-ms <n>]
                    [--metrics-json <metrics.json>] [--reference <played.wav>]
                    [--stop-while-lowered] [--journal <folder>]
      Translate a real application playing sound in the \"listen\" mode
      through a local fake Gemini server (never the real service): the
      application is lowered while the translation plays and set back
      afterwards. What the user would hear is saved into <heard.wav>.
        --app        application captured by process, as shown by `apps`
                     (waited for up to 15 s).
        --secs       listening length once translation is on (default 20).
        --listen-volume  level of the original while the translation plays
                     (default the engine's).
        --latency-ms latency injected by the fake server (default none).
        --metrics-json  write the measurements (the application's level over
                     time, its level after stopping and quitting, loudness
                     of what was heard) to this file.
        --reference  the WAV file the application plays, to compare
                     loudness with.
        --stop-while-lowered  stop as soon as the application is lowered
                     (after 3 s at least), to check it is set back.
        --journal    keep the volume journal in this folder (default in
                     memory): a level a killed run left lowered is set back
                     at the next start, or by `restore-volumes`.

  anyvox-cli restore-volumes --journal <folder>
      Set the applications a killed `listen` left lowered back to their own
      level, from its journal folder. Fails while one has no audio session.

Example with the virtual cable installed:
  anyvox-cli run --input speech.wav --output heard.wav --languages fr:en --to cable
";
