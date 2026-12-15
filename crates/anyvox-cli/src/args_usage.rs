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
                 [--to file|cable] [--tail-secs <n>] [--max-tail-secs <n>]
                 [--burst-factor <n>] [--latency-ms <n>]
                 [--metrics-json <metrics.json>] [--jitter-ms <n>] [--free-key]
      Play a mono or stereo 48 kHz WAV file as the microphone, translate it
      through a local fake Gemini server (the real service only with
      --free-key), and save what the call would hear into <out.wav>.
        --to file    (default) record the engine output directly.
        --to cable   play into the virtual cable and record its recording end.
        --tail-secs  least time kept running after the input ends (default 4);
                     the run then goes on until the engine is at rest and
                     its playback buffer empty.
        --max-tail-secs  most time kept running after the input ends
                     (default 30).
        --burst-factor  fastest pace of the audio held while a session
                     opens, as a multiple of real time (default: the
                     engine's).
        --latency-ms latency injected by the fake server (default none).
        --jitter-ms  largest random delay of each answer block of the fake
                     server (default none).
        --free-key   use the real Gemini service with the free key stored in
                     the Windows Credential Manager (target
                     anyvox-dev/gemini-free-key); sends the file's audio to
                     the service. Not with --latency-ms or --jitter-ms.
        --metrics-json  write the measurements (per-sentence latencies,
                     completeness, sessions, errors) to this JSON file.

  anyvox-cli word-loss --reference <ref.txt> --heard <heard.txt>
      Align the words of a transcription on a reference text and print, as
      JSON numbers: reference words, lost, inserted, substituted, losses per
      third (begin, middle, end) and in the first and last sentence.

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
                     [--scope both|mine|theirs] [--to file|cable] [--tail-secs <n>]
                     [--latency-ms <n>] [--metrics-json <metrics.json>]
      Play one mono or stereo 48 kHz WAV file as the microphone and another
      as the call application (or capture a real application playing sound),
      translate both directions through a local fake Gemini server (never
      the real service), and save what the call would hear into <sent.wav>
      and what the user would hear into <heard.wav>. With files only and
      --to file, no device is used.
        --call-app   application captured by process, as shown by `apps`
                     (waited for up to 15 s).
        --scope      directions translated: both (default), mine (only the
                     microphone) or theirs (only the call).
        --to file    (default) record what goes to the call directly.
        --to cable   play it into the virtual cable and record its
                     recording end.
        --tail-secs  keep running after the longer input ends (default 4;
                     with --call-app, after the microphone file ends).
        --latency-ms latency injected by the fake server (default none).
        --metrics-json  write the measurements of both directions (latency,
                     completeness, cross-talk, sessions, errors) to this file.

  anyvox-cli speak [--input <in.wav>] --languages <mine>:<theirs>
                   --to cable|device:<id>|file:<out.wav> [--playback continuous|sentence]
                   [--echo-guard on|off] [--secs <n>] [--tail-secs <n>]
                   [--latency-ms <n>]
      Translate the voice in the \"speak\" mode through a local fake Gemini
      server (never the real service): a WAV file played as the microphone
      (--input) or the real microphone.
        --to cable   play into the virtual cable.
        --to device:<id>  play on the playback device `devices` shows.
        --to file:<out.wav>  keep the translation in memory and, once
                     translation stops, save it as a WAV file (24 kHz mono);
                     an existing file is never replaced, a numbered name
                     (`out (2).wav`) is taken instead.
        --playback   on a device: continuous (default) or sentence by sentence.
        --echo-guard on (default): the microphone is closed while the
                     translation plays continuously on a device; off when
                     listening with headphones.
        --secs       real microphone: stop after this long (default: press
                     Enter to stop).
        --tail-secs  after --input ends, keep running (default 4).
        --latency-ms latency injected by the fake server (default none).

  anyvox-cli listen --app <id or name> --heard <heard.wav> --languages <mine>:<theirs>
                    [--secs <n>] [--listen-volume <percent>] [--latency-ms <n>]
                    [--metrics-json <metrics.json>] [--reference <played.wav>]
                    [--stop-while-lowered] [--journal <folder>] [--free-key]
      Translate a real application playing sound in the \"listen\" mode
      through a local fake Gemini server (the real service only with
      --free-key): the application is lowered while the translation plays and set back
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
        --free-key   use the real Gemini service with the free key, as `run`
                     does; sends the application's sound to the service.

  anyvox-cli restore-volumes --journal <folder>
      Set the applications a killed `listen` left lowered back to their own
      level, from its journal folder. Fails while one has no audio session.

  anyvox-cli check-model [--model <models/name>]
      Open a session on the real Gemini service with the free key (as
      `run --free-key` does), send no audio, and tell whether the service
      accepts the model (default: the one the client uses).

Examples:
  anyvox-cli speak --input speech.wav --languages fr:en --to file:out.wav
  anyvox-cli two-way --mic mine.wav --call theirs.wav --sent s.wav --heard h.wav --languages fr:en --scope theirs

Example with the virtual cable installed:
  anyvox-cli run --input speech.wav --output heard.wav --languages fr:en --to cable
";
