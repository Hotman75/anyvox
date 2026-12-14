"""Prepares an input WAV for the quality bench: mono, 16-bit, resampled, with
silence added before and after. Standard library plus numpy (installed with
faster-whisper). Run with `python -I`."""

import argparse
import wave

import numpy as np


def read_mono(path):
    with wave.open(path, "rb") as wav:
        if wav.getsampwidth() != 2:
            raise SystemExit("only 16-bit PCM WAV files are supported")
        rate = wav.getframerate()
        channels = wav.getnchannels()
        data = np.frombuffer(wav.readframes(wav.getnframes()), dtype="<i2")
    samples = data.reshape(-1, channels).astype(np.float32).mean(axis=1)
    return samples, rate


def resample(samples, source, target):
    if source == target or samples.size == 0:
        return samples
    count = int(round(samples.size * target / source))
    positions = np.arange(count) * (source / target)
    return np.interp(positions, np.arange(samples.size), samples).astype(np.float32)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--rate", type=int, default=48000)
    parser.add_argument("--lead", type=float, default=0.0, help="silence before, seconds")
    parser.add_argument("--tail", type=float, default=0.0, help="silence after, seconds")
    args = parser.parse_args()

    samples, rate = read_mono(args.input)
    samples = resample(samples, rate, args.rate)
    lead = np.zeros(int(args.lead * args.rate), dtype=np.float32)
    tail = np.zeros(int(args.tail * args.rate), dtype=np.float32)
    out = np.clip(np.concatenate([lead, samples, tail]), -32768, 32767).astype("<i2")
    with wave.open(args.output, "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(args.rate)
        wav.writeframes(out.tobytes())


if __name__ == "__main__":
    main()
