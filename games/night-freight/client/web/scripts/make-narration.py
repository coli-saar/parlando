#!/usr/bin/env python3
"""Renders the Night Freight intro narration with ElevenLabs.

Reads the sentences from src/briefing/narration.json, speaks them as one text
and writes src/briefing/narration.mp3, which the client bundles (see
src/briefing/Intro.tsx). Run it again whenever the narration text changes.

The API key and voice come from a Parlando experiment configuration with a
`tts` section (the same key and voice the server uses for agent speech), or
from the environment variables ELEVENLABS_API_KEY and ELEVENLABS_VOICE_ID.

    python3 scripts/make-narration.py --config ../../../../rust-server/config/experiment.voice.private.yaml

The key is only sent to ElevenLabs; it is never written anywhere.
"""
from __future__ import annotations

import argparse
import json
import os
import pathlib
import sys
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent.parent
TEXT = HERE / "src" / "briefing" / "narration.json"
OUT = HERE / "src" / "briefing" / "narration.mp3"
# A fixed asset is rendered once, so use the higher-quality model rather than the low-latency one the server streams with.
MODEL = "eleven_multilingual_v2"


def credentials(config: str | None) -> tuple[str, str]:
    """The API key and voice id, from the configuration file or the environment."""
    key, voice = os.environ.get("ELEVENLABS_API_KEY"), os.environ.get("ELEVENLABS_VOICE_ID")
    if config:
        import yaml  # only needed with --config

        tts = (yaml.safe_load(open(config)) or {}).get("tts") or {}
        key, voice = tts.get("api_key") or key, tts.get("voice_id") or voice
    if not key or not voice:
        sys.exit("No ElevenLabs api_key and voice_id: pass --config or set ELEVENLABS_API_KEY and ELEVENLABS_VOICE_ID.")
    return key, voice


def main() -> None:
    """Synthesizes the narration and writes the MP3."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--config", help="Parlando experiment YAML with a tts section")
    args = parser.parse_args()
    key, voice = credentials(args.config)
    text = " ".join(json.loads(TEXT.read_text()))
    request = urllib.request.Request(
        f"https://api.elevenlabs.io/v1/text-to-speech/{voice}?output_format=mp3_44100_128",
        data=json.dumps({"text": text, "model_id": MODEL, "voice_settings": {"stability": 0.5, "similarity_boost": 0.75}}).encode(),
        headers={"xi-api-key": key, "Content-Type": "application/json", "Accept": "audio/mpeg"},
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            OUT.write_bytes(response.read())
    except urllib.error.HTTPError as error:
        sys.exit(f"ElevenLabs refused the request: HTTP {error.code} {error.read()[:300]!r}")
    print(f"Wrote {OUT.relative_to(HERE)} ({OUT.stat().st_size // 1024} KB). Rebuild the game to bundle it.")


if __name__ == "__main__":
    main()
