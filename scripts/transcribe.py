"""Transcribes WAV files with faster-whisper (CPU, int8), one text file each,
loading the model once. Run with `python -I`:

    python -I transcribe.py --language fr --model small --pair a.wav a.txt --pair b.wav b.txt
"""

import argparse

from faster_whisper import WhisperModel


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--language", required=True)
    parser.add_argument("--model", default="small")
    parser.add_argument(
        "--pair", nargs=2, action="append", metavar=("WAV", "TXT"), required=True
    )
    args = parser.parse_args()

    model = WhisperModel(args.model, device="cpu", compute_type="int8")
    for wav, txt in args.pair:
        segments, _ = model.transcribe(
            wav,
            language=args.language,
            beam_size=5,
            vad_filter=False,
            condition_on_previous_text=False,
        )
        text = " ".join(segment.text.strip() for segment in segments)
        with open(txt, "w", encoding="utf-8") as out:
            out.write(text + "\n")


if __name__ == "__main__":
    main()
