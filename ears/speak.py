"""The voice of the bar: says one text, and ends.

The bar starts this file when `ears.txt` lies next to the program, says where Python is, and the voice of the helper is chosen in
the settings (see crates/platform/src/speak.rs). It plays nothing: it hands over the sound.

    in    one line of JSON: {"text": "...", "voice": "en-GB-RyanNeural", "rate": "-8%", "pitch": "-12Hz"}
    out   a WAV, 16 bit, one channel. Or a single line instead:
          missing         the package edge_tts, or the one that reads its sound, is not there
          failed          no internet, no answer, or a line that makes no sense

THE TEXT GOES TO THE SPEECH SERVICE OF MICROSOFT, over the internet, and the sound comes back. Nothing is kept here.

    speak.py                         as above
    speak.py --tone                  for checks: half a second of a fixed tone for any text. Nothing goes out
"""
import json
import os
import re
import struct
import sys
import threading
import time

LIMIT = 25.0        # after that the bar has given up, and nothing is said
WAITS = 120.0       # so long it waits for a sentence, if it was started before there was one
MOST = 2000         # characters. The bar sends about 200
RATE = 24000        # what the service sends
SLOW = 2.5          # seconds. By then it is there nearly always, so it is asked again, twice, and the first answer is taken
# The sound: warm below, soft above, even, in a very small room.
FILM = (('equalizer', 'f=140:t=q:w=1:g=3'), ('equalizer', 'f=3200:t=q:w=1.2:g=1.5'), ('highshelf', 'f=8500:g=-2'),
        ('acompressor', 'threshold=-20dB:ratio=2.5:attack=8:release=120'), ('aecho', '0.9:0.5:18|31:0.10|0.06'),
        ('volume', '1.5'), ('alimiter', 'limit=0.9'))


def put(data):
    """The one thing that is said, and the end. At once: a connection that hangs must not hold it up."""
    try:
        sys.stdout.buffer.write(data)
        sys.stdout.buffer.flush()
    except OSError:
        pass
    os._exit(0)


def wav(sound, rate):
    return b'RIFF' + struct.pack('<I', 36 + len(sound)) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 1, rate, 2 * rate, 2, 16) + b'data' + struct.pack('<I', len(sound)) + sound


def tone():
    import math
    return b''.join(struct.pack('<h', round(8000 * math.sin(2 * math.pi * 440 * i / RATE))) for i in range(RATE // 2))


def film(sound):
    """The same sound, as in a film. If that cannot be done, as it was."""
    try:
        from fractions import Fraction
        import av
        g = av.filter.Graph()
        way = [g.add_abuffer(format='s16', sample_rate=RATE, layout='mono', time_base=Fraction(1, RATE))]
        way += [g.add(name, how) for name, how in FILM]
        way += [g.add('aformat', 'sample_fmts=s16:sample_rates=%d:channel_layouts=mono' % RATE), g.add('abuffersink')]
        for a, b in zip(way, way[1:]):
            a.link_to(b)
        g.configure()
        f = av.AudioFrame(format='s16', layout='mono', samples=len(sound) // 2)
        f.planes[0].update(sound.ljust(f.planes[0].buffer_size, b'\0'))
        f.sample_rate, f.pts, f.time_base = RATE, 0, Fraction(1, RATE)
        way[0].push(f)
        way[0].push(None)
        out = []
        while True:
            try:
                o = way[-1].pull()
            except (av.EOFError, av.BlockingIOError):
                break
            out.append(bytes(o.planes[0])[:2 * o.samples])
        return b''.join(out) or sound
    except Exception as e:
        print(type(e).__name__, e, file=sys.stderr)
        return sound


def decode(mp3):
    """16 bit, one channel."""
    import io
    import av
    out = []
    with av.open(io.BytesIO(mp3), format='mp3') as f:
        plain = av.AudioResampler(format='s16', layout='mono', rate=RATE)
        for frame in f.decode(audio=0):
            out += plain.resample(frame)
        out += plain.resample(None)
    # A plane is longer than what is in it.
    return b''.join(bytes(o.planes[0])[:2 * o.samples] for o in out)


def fetch(q):
    import asyncio
    import edge_tts

    async def all_of_it(voice, pitch):
        return b''.join([c['data'] async for c in edge_tts.Communicate(q['text'], voice, rate=q['rate'], pitch=pitch).stream() if c['type'] == 'audio'])

    async def first_of_two(voice, pitch):
        """Now and then an answer takes nine seconds, or none comes, and the next one is there in two."""
        running, again, wrong = {asyncio.ensure_future(all_of_it(voice, pitch))}, [SLOW, 2 * SLOW], None
        while running:
            done, running = await asyncio.wait(running, timeout=again[0] if again else None, return_when=asyncio.FIRST_COMPLETED)
            for t in done:
                if not t.exception() and t.result():
                    return t.result()
                wrong = t.exception() or wrong
            if again and not isinstance(wrong, edge_tts.exceptions.NoAudioReceived):
                again.pop(0)
                running = running | {asyncio.ensure_future(all_of_it(voice, pitch))}
        if wrong:
            raise wrong
        return b''

    try:
        return asyncio.run(first_of_two(q['voice'], q['pitch']))
    except edge_tts.exceptions.NoAudioReceived:
        # The service has a voice in its list and no sound for it: so it was seen with Shakir.
        if q['voice'] != 'ar-EG-ShakirNeural':
            raise
        return asyncio.run(all_of_it('ar-EG-SalmaNeural', '+0Hz'))


def right(q):
    """Only what the bar can have written. The name of the voice and the two numbers go into the request as they are."""
    forms = {'voice': r'[a-z]{2,3}(-[A-Za-z]{2,40}){1,4}', 'rate': r'[+-][0-9]{1,2}%', 'pitch': r'[+-][0-9]{1,2}Hz'}
    texts = isinstance(q, dict) and all(isinstance(q.get(k), str) for k in ('text', *forms))
    return texts and 0 < len(q['text'].strip()) <= MOST and all(re.fullmatch(p, q[k]) for k, p in forms.items())


def main():
    def clock():
        # It may be started long before there is a sentence, and then it waits, but not for ever.
        if asked.wait(WAITS):
            time.sleep(LIMIT)
        put(b'failed\n')

    asked, lacks = threading.Event(), None
    threading.Thread(target=clock, daemon=True).start()
    if '--tone' not in sys.argv[1:]:
        # The two take seconds, so they come first. Nothing goes out here.
        try:
            import av                                                                       # noqa: F401
            import edge_tts                                                                 # noqa: F401
        except ImportError as e:
            lacks = e
    try:
        line = sys.stdin.buffer.readline(8 * MOST)
        asked.set()
        q = json.loads(line.decode('utf-8'))
        if not right(q):
            put(b'failed\n')
        if '--tone' in sys.argv[1:]:
            put(wav(tone(), RATE))
    except Exception as e:
        print(type(e).__name__, e, file=sys.stderr)
        put(b'failed\n')
    if lacks:
        print(type(lacks).__name__, lacks, file=sys.stderr)
        put(b'missing\n')
    try:
        sound = decode(fetch(q))
        sound = film(sound) if sound else sound
    except Exception as e:
        print(type(e).__name__, e, file=sys.stderr)
        sound = b''
    put(wav(sound, RATE) if sound else b'failed\n')


if __name__ == '__main__':
    main()
