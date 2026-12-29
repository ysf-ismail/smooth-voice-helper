"""The free ears of the Ask panel: any sentence, in English or Arabic, understood on this laptop.

The bar starts this file instead of the speech engine of Windows when `ears.txt` lies next to the program. The two talk in the
same short lines (see crates/platform/src/voice.rs):

    in    names of programs, one in a line, up to an empty line. When the input closes, this ends.
          hold F T        after "alone": the bar is about to say something. The answer is "held" or "busy". F, T (each behind
                          a tab, both may be missing): the sound file it plays and what is said in it
          go on           it is quiet again. What is said now counts
    out   ready           it waits for the wake word (only with --wake)
          wake            somebody said "Hey Claude" (only with --wake)
          maybe N         the same, but it does not sound like the owner of this laptop; N, 0-100, is how much it does. Music
                          that plays at the same time does that too. The bar decides whether it goes on
          his             the sentence that follows was said by the owner of this laptop. Comes before "else" and "said",
                          and only where his voice was learned (his.npz and voice.onnx next to the wake word). Where it is
                          missing there, it may have been him or not: the bar waits for a click
          alone           only the name was said, and nobody has gone on (only with --greet, once at the most, and not after
                          "maybe"). It goes on listening
          held            what it hears is not a sentence from now on, until "go on" and no longer than 6 seconds. Then all
                          clocks begin anew
          over            he speaks while the bar does: the bar is to be still, and what he says is heard. Only with F
          busy            somebody has begun to speak in this very moment: it goes on listening, and the bar says nothing
          on              the microphone is open
          level N         how loud it is, 0-100
          wait            the microphone is closed, and what was said is being read
          words T         what it sounds like so far
          missed          somebody spoke, but nothing could be made of it
          else T          it may also have been this, in the other language. Comes before "said"
          said T          what was said. Nothing comes after it
          perhaps T       the same, but the end of it is missing: not to be done without asking
          end W           quiet | time | microphone | engine | other (the voice of somebody else)

The sound is neither kept nor sent: it lives in the memory of this process and goes with it. Nothing is downloaded.

    ears.py                          listen once
    ears.py --wake <folder>          wait for "Hey Claude" first; the folder holds the three files of the wake word
    ears.py --anybody ...            the same without asking whose voice it is
    ears.py --whose <folder>         no wake word, but what somebody else says ends it as "other"
    ears.py --name <file> ...        the file of the wake word in that folder: hey_claude.npz, or hey_gemini.npz for whoever has
                                     Gemini as a helper. Without this it is the first one
    ears.py --greet ...              say "alone", so that whoever only says the name can be greeted
    ears.py --card <folder> ...      read on the graphics card where it has room and nothing else to do; the folder holds
                                     the libraries of NVIDIA (bin) and the best model (best)
    ears.py --file <sound.wav> ...   the same with a sound file, for checks. The microphone stays closed
"""
import collections
import os
import queue
import re
import sys
import threading
import time

# One thread for sums is enough here, and for each one more some 30 MB are put aside.
os.environ.setdefault('OPENBLAS_NUM_THREADS', '1')

RATE, BLOCK = 16000, 512
STEP = BLOCK / RATE
LIMIT = 20.0        # the microphone is open no longer than this
READING = 20.0      # and what was said until then is read for no longer than this
QUIET = 8.0         # no longer than this without a word
PATIENCE = 4.0      # a microphone that has not begun by then is not going to
BEFORE = 0.45       # kept from before the voice began
LOOK = 0.42         # so much silence, and reading begins, just in case
DONE = 0.85         # so much silence, and it was the end of the sentence, if it can be one
PAUSE = 2.0         # "open Spotify and play ...": somebody is still thinking. And no longer than this for the reading
SHORT = 0.22        # a shorter sound is a cough
PEEK = 1.0          # so much speech, and it can tell which language it is
# The first is quick and good at English. The second takes three times as long and is only asked where the first is not
# enough: for Arabic, and for what does not look like English after all.
MODEL, SECOND = 'base', 'small'
# On a graphics card of NVIDIA the best one there is reads a sentence in a second, in both languages. But a game comes first:
# so much has to be free on the card and in memory, and no more than so much of the card may be in use.
CARD_ROOM, HOME_ROOM, CARD_BUSY = 1.5e9, 3.5e9, 50
CARD_WAIT = 12.0    # it is loaded within this, or the others begin without it
SURE = -0.45        # how certain a reading has to be, to be believed alone
SURE_ORDER = -1.0   # and when it is English and begins like an order
ROOM = 300          # pieces of words for one sentence. Half of them come out
MODELS = 'hey_claude.npz', 'hey_gemini.npz'
GREET = 0.9         # so much silence behind the name, and he waits to be asked. Whoever goes on speaking does it sooner
HELD = 6.0          # no longer than this it hears nothing while the bar speaks
LOUDER = 4, 5       # so many blocks of so many hold more than the bar's own voice explains: he speaks into the greeting
STOP = 8            # blocks until the bar is still once it was told: the message, its loudspeaker, the way back in
BARGE = 0.6         # no more voice than this from before the bar was still may be in a sentence that is called his
REST = 1.0          # and at least this much of it after: less says too little about a voice
# And no break of this length in it, near its beginning: a very short piece says too little about whose it is.
BREAK, WITHIN = 0.2, 3.0
WAKE, ROW = 0.6, 2  # how certain the wake word has to be, and so often in a row, where its file does not say it
TURNED = 1.2        # so much of what was said last is kept: the name takes half a second to 0.7, and little before it
# So much a sentence has to be like the learned voice to be called his: what comes later than the name alone, or, where that is
# too short, the two together and the sentence itself a little.
ALONE, SOME, BOTH = 0.45, 0.35, 0.5
# A sentence that ends like this goes on.
OPEN_END = set("""and then also by for to on in at from with of the a an my play open search find put start launch timer
    و وبعدين بعدين ثم علي على في من ل عن بتاع شغل تشغل افتح تفتح ابحث دور تايمر""".split())

# How "Hey Claude" comes out when it is written down: in English, and by somebody who listens in Arabic.
NAMES = 'claude|claud|clawed|clawd|clode|clod|cloud|clouded|cloude|klaud|klaude|klod|claw|glaude|glowed|kloud|clout|quad'
NAMES_AR = 'كلود|كلاود|كلاوت|كلاد|كلوود|كلوض|كلوت|كلوط|كلودي|قلود|قلاود|كلاوض|جلود|كنود'
# These are the name only where somebody is greeted in front of them.
MAYBE = 'closed|cloth|clothe|clothes'
# The same three for "Hey Gemini".
GEMINI = ('gemini|gemeni|gemenai|geminai|geminy|gemmini|gemni|gimini|jemini|jemeni|jeminy|jimini|jiminy|jimminy',
          'جيميناي|جيمناي|جمناي|جميناي|جيميناى|جيميني|جيمينى|جيمني|جيمنى|جميني|جمينى|جمني|چيميناي|چيميني',
          'geminis|jimmy|jimny|jimmie|germany|gemma')
# A sentence that begins like this is English, whatever his accent sounds like.
STARTS = set("""open play what whats when where who whose which why how is are am do does did can could will would should set
    turn volume mute unmute pause stop resume continue next previous skip start launch timer remind reminder add search google
    find take show hide close minimize maximize put tell ask check read write call message send lock switch go give make
    bring move screenshot weather note remember cancel delete please hello thanks thank""".split())
# What was said right before the name. There somebody has to be greeted, so that "open Cloud ..." stays whole; a greeting that
# was heard wrongly ("the cloud") counts only with an order behind it. And it has to be near the front: more than this cannot be
# said in TURNED, and what comes later belongs to the order.
def called(names, names_ar, maybe):
    """What takes this name off the front of a sentence: in English, in Arabic, and with what was said before it."""
    greeted = '|'.join((
        r"(?:hey|hei|hay|here|hi|ok|okay|yo)\W+(?:" + names + r")(?:'?s)?(?=\W|$)",
        r'(?:he|a|the|and|day|air)\W+(?:' + names + r')\W+(?=(?:' + '|'.join(sorted(STARTS)) + r')s?\b)',
        r'(?:هاي|هاى|هي|هى|هيي|هيا|يا|اي|أي|أهاي|اهاي|هه)\s*(?:' + names_ar + r')(?=\W|$)'))
    return (re.compile(r'''^\W*(?:(?:hey|hei|hay|here|hi|he|a|ok|okay|yo|and|day|the|air)\W+|hey|hay|he|air|e|i)?
                       (?:(?<=\W)(?:''' + maybe + ''')|''' + names + r''')(?:'?s)?(?=\W|$)\W*''', re.I | re.X),
            re.compile(r'''^\W*(?:(?:هاي|هاى|هي|هى|هيي|هيا|يا|ي|اي|أي|أهاي|اهاي|هه)\s*)?(?:''' + names_ar + r''')(?=\W|$)\W*''', re.X),
            re.compile(r'^(?!\W*(?:' + greeted + r')).{1,40}?\b(?=' + greeted + ')', re.I))


CALL, CALL_AR, TALK = called(NAMES, NAMES_AR, MAYBE)
AT_ONCE = 0.25      # a voice at the very end of the greeting that is no longer than this is somebody who answers at once
ONE_BREATH = 0.35   # who speaks again so soon after his name was heard has not stopped at all

out = threading.Lock()
# What the bar has said since "alone": "hold" and "go on".
orders = collections.deque()


def say(line):
    with out:
        try:
            sys.stdout.buffer.write((line + '\n').encode('utf-8'))
            sys.stdout.buffer.flush()
        except OSError:
            die()


def note(folder, line):
    """For whoever wants to know why it did not hear him: how sure it was, where he has put an empty numbers.txt next to the
    model of the name. Numbers only, never a word or a sound, and no more than fits on a few pages."""
    f = os.path.join(folder, 'numbers.txt')
    try:
        if os.path.getsize(f) < 200000:
            with open(f, 'a', encoding='utf-8') as o:
                o.write(time.strftime('%d %H:%M:%S ') + line + '\n')
    except OSError:
        pass


def goes_on(text):
    words = ''.join(c if c.isalnum() else ' ' for c in text.lower()).split()
    return bool(words) and words[-1] in OPEN_END


def without_call(text, more=False):
    """The sentence without "Hey Claude" in front of it. Said twice, it goes twice. With `more`, the sound began before the
    name did: what was said to somebody else until then goes with it."""
    whole = text
    if more:
        text = TALK.sub('', text, 1)
    for _ in range(2):
        text = CALL_AR.sub('', CALL.sub('', text, 1), 1)
    # "The cloud opens Spotify": whoever hears a name before an order makes a story of it.
    first, _, rest = text.partition(' ')
    if text != whole and first.lower() not in STARTS and first[-1:] == 's' and first[:-1].lower() in STARTS:
        text = first[:-1] + ' ' + rest
    return text


def die():
    # At once: neither a device nor a driver that hangs may keep the microphone open.
    os._exit(0)


def end(why):
    say('end ' + why)
    die()


def card_free():
    """Whether the graphics card has room for the best model and nothing better to do."""
    import ctypes as c

    class Room(c.Structure):
        _fields_ = [(f, c.c_ulonglong) for f in ('all', 'free', 'used')]

    class Busy(c.Structure):
        _fields_ = [('card', c.c_uint), ('memory', c.c_uint)]

    class Home(c.Structure):
        _fields_ = [('size', c.c_ulong), ('load', c.c_ulong)] + [(f, c.c_ulonglong) for f in ('all', 'free', 'most', 'room', 'a', 'b', 'c')]

    home = Home(size=c.sizeof(Home))
    if not c.windll.kernel32.GlobalMemoryStatusEx(c.byref(home)) or home.room < HOME_ROOM:
        return False
    try:
        nv = c.WinDLL(os.path.join(os.environ.get('SystemRoot', 'C:/Windows'), 'System32', 'nvml.dll'))
    except OSError:
        return False
    if nv.nvmlInit_v2():
        return False
    one, room, busy = c.c_void_p(), Room(), Busy()
    good = (not nv.nvmlDeviceGetHandleByIndex_v2(0, c.byref(one)) and not nv.nvmlDeviceGetMemoryInfo(one, c.byref(room))
            and not nv.nvmlDeviceGetUtilizationRates(one, c.byref(busy)) and room.free >= CARD_ROOM and busy.card <= CARD_BUSY)
    nv.nvmlShutdown()
    return good


class Reader:
    """Loads while somebody is still talking, and reads one sentence at a time."""

    def __init__(self, card=None):
        # `best` is on the graphics card. Where it is not there, the two others do it.
        self.card, self.best = card, None
        self.ready, self.model, self.second, self.jobs, self.done = threading.Event(), None, None, queue.Queue(), {}
        self.news = threading.Condition()
        self.hint, self.frames, self.latest, self.now, self.seen = None, 3000, 0, None, {}
        threading.Thread(target=self.run, daemon=True).start()

    def run(self):
        try:
            import types
            # Only for reading video files, and slow to load.
            sys.modules.setdefault('av', types.ModuleType('av'))
            os.environ['HF_HUB_OFFLINE'] = '1'
            self.short_look()
            if self.card and card_free():
                t = threading.Thread(target=self.bring_best, daemon=True)
                t.start()
                # Longer than this only when the computer was just started: then it comes to the help of the others later.
                t.join(CARD_WAIT)
            if self.best is None:
                self.model = self.load(MODEL)
        except Exception as e:
            print(type(e).__name__, e, file=sys.stderr)
            self.model = None
        self.ready.set()
        while True:
            n, sound, bare = self.jobs.get()
            try:
                if n is None and self.best:
                    # It tells the language in the same look with which it reads.
                    continue
                if n is None:
                    self.hint = self.arabic(sound, bare) if self.eyes() else None
                    # The slower one is not even loaded for somebody who speaks English.
                    if self.hint is not None and self.hint > 0.3:
                        self.bring_second()
                    continue
                if n < self.latest:
                    continue
                t = self.read(sound, bare) if self.eyes() else None
            except Exception as e:
                print(type(e).__name__, e, file=sys.stderr)
                t = self.without_card(sound, bare) if n is not None else None
            if n is None:
                continue
            with self.news:
                self.done[n] = t
                self.news.notify_all()

    def eyes(self):
        return self.best or self.model

    def bring_best(self):
        try:
            libraries = os.path.join(self.card, 'bin')
            os.add_dll_directory(libraries)
            os.environ['PATH'] = libraries + os.pathsep + os.environ.get('PATH', '')
            import numpy as np
            from faster_whisper import WhisperModel
            m = WhisperModel(os.path.join(self.card, 'best'), device='cuda', compute_type='int8_float16', local_files_only=True)
            # The very first look takes a second longer than all that follow.
            m.detect_language(np.zeros(RATE, np.float32))
            look = m.encode

            def once(features):
                # Nearly all of the time goes into looking, and the language and both texts come out of the same look.
                if self.now not in self.seen:
                    self.seen = {self.now: look(features)}
                return self.seen[self.now]
            m.encode = once
            self.best = m
        except Exception as e:
            print(type(e).__name__, e, file=sys.stderr)

    def without_card(self, sound, bare):
        """A game has begun in the meantime and taken the room on the card: the sentence is not lost for that."""
        if self.best is None:
            return None
        try:
            self.model = self.model or self.load(MODEL)
            self.best = None
            return self.read(sound, bare)
        except Exception as e:
            print(type(e).__name__, e, file=sys.stderr)
            return None

    def short_look(self):
        """Usually it looks at 30 seconds, most of which are silence here. With 10 it writes the same in a third of the time."""
        import faster_whisper.transcribe as t
        usual = getattr(t, 'pad_or_trim', None)
        if usual:
            t.pad_or_trim = lambda array, length=3000, *, axis=-1: usual(array, min(length, self.frames), axis=axis)

    def load(self, name):
        from faster_whisper import WhisperModel
        return WhisperModel(name, device='cpu', compute_type='int8', cpu_threads=max(4, (os.cpu_count() or 8) // 2), local_files_only=True)

    def bring_second(self):
        if self.second is None:
            try:
                self.second = self.load(SECOND)
            except Exception as e:
                print(type(e).__name__, e, file=sys.stderr)
                self.second = self.model

    def wave(self, sound):
        import numpy as np
        a = np.frombuffer(sound, np.int16).astype(np.float32) / 32768
        long = len(a) / RATE
        # The best one needs more of it to see clearly, and has the time for it.
        self.frames = 1000 if long < 8 and not self.best else 1500 if long < 13 and not self.best else 2000 if long < 18 else 3000
        self.now = hash(sound), self.frames
        # A quiet voice is made louder, as far as it goes.
        top = float(np.abs(a).max()) if len(a) else 0
        return a * (0.5 / top) if 0.005 < top < 0.5 else a

    def arabic(self, sound, bare):
        """0: it is English for certain. 1: it is Arabic for certain. "Hey Claude" is English, whatever comes after it: so
        `bare`, the same without the name, is asked too, and where the two do not agree it is not certain."""
        def one(s):
            chance = dict(self.eyes().detect_language(self.wave(s))[2])
            ar, en = chance.get('ar', 0), chance.get('en', 0)
            # Of a very short sentence it often knows neither, and then the two numbers say nothing.
            return ar / (ar + en) if ar + en > 0.1 else 0.5
        a = one(sound)
        if self.best or len(bare) == len(sound) or len(bare) < RATE:
            return a
        b = one(bare)
        return (a + b) / 2 if (a > 0.5) == (b > 0.5) else min(max((a + b) / 2, 0.2), 0.8)

    def read(self, sound, bare):
        """What it may have been, and whether the end of the first one is missing."""
        if self.best:
            arabic, a = self.arabic(sound, bare), self.wave(sound)
            order = ['ar', 'en'] if arabic > 0.5 else ['en', 'ar']
            got = [self.write(self.best, a, order[0])]
            if 0.1 < arabic < 0.9 or got[0][1] < SURE_ORDER:
                got.append(self.write(self.best, a, order[1]))
            got = [(t, cut) for t, _, cut in got if t]
            return list(dict.fromkeys(t for i, (t, cut) in enumerate(got) if i == 0 or not cut)), bool(got) and got[0][1]
        arabic = self.hint
        # What was only half certain after the first second is easier to tell at the end.
        if arabic is None or 0.1 < arabic < 0.9:
            arabic = self.arabic(sound, bare)
        a = self.wave(sound)
        if arabic <= 0.5 or arabic <= 0.8 and len(bare) < len(sound):
            text, sure, cut = self.write(self.model, a, 'en')
            first = without_call(text, len(bare) < len(sound)).lower().replace("'", '').split()[:1]
            order = bool(first) and re.sub(r'\W', '', first[0]) in STARTS
            if sure > SURE and (arabic <= 0.5 and len(bare) == len(sound) or not first or order) or order and sure > SURE_ORDER and arabic < 0.5:
                return [text], cut
        self.bring_second()
        # Where it is not certain, both are written down, and the bar takes the one that is an order.
        order = ['ar', 'en'] if arabic > 0.5 else ['en', 'ar']
        got = [self.write(self.second, a, l) for l in (order if arabic < 0.9 else order[:1])]
        got = [(t, cut) for t, _, cut in got if t]
        # Another one without its end is of no use beside the first.
        return list(dict.fromkeys(t for i, (t, cut) in enumerate(got) if i == 0 or not cut)), bool(got) and got[0][1]

    def write(self, model, a, language):
        # Nothing is put into its mouth: with an example to go by, it wrote the example when it did not understand.
        parts = list(model.transcribe(a, language=language, beam_size=3, without_timestamps=True, condition_on_previous_text=False, temperature=0.0, max_new_tokens=ROOM)[0])
        text = ' '.join(p.text.strip() for p in parts).strip()
        if not any(c.isalnum() for c in text):
            return '', -9.0, False
        sure = min(p.avg_logprob for p in parts)
        # Out of noise it makes sentences of its own.
        if max(p.no_speech_prob for p in parts) > 0.6 and sure < -0.7 or max(p.compression_ratio for p in parts) > 2.4:
            return '', -9.0, False
        # The library stops at half of what it was given. What has reached that has no end.
        return ' '.join(text.split())[:300], sure, max(len(p.tokens) for p in parts) >= ROOM // 2

    def ask(self, n, sound, bare):
        self.latest = n
        self.jobs.put((n, sound, bare))

    def peek(self, sound, bare):
        self.hint = None
        self.jobs.put((None, sound, bare))

    def answer(self, n, wait):
        """False: not yet. None: it cannot. Otherwise what it may have been, and whether the end is missing."""
        with self.news:
            self.news.wait_for(lambda: n in self.done, wait)
            return self.done.get(n, False)


class Voice:
    """Whether somebody is speaking: one number for each 32 ms."""

    def __init__(self):
        import importlib.util
        import numpy as np
        import onnxruntime as ort
        here = os.path.join(os.path.dirname(importlib.util.find_spec('faster_whisper').origin), 'assets', 'silero_vad_v6.onnx')
        o = ort.SessionOptions()
        o.inter_op_num_threads = o.intra_op_num_threads = 1
        o.log_severity_level = 4
        self.np, self.net = np, ort.InferenceSession(here, providers=['CPUExecutionProvider'], sess_options=o)
        self.h = self.c = np.zeros((1, 1, 128), np.float32)
        self.last = np.zeros(64, np.float32)

    def __call__(self, block):
        a = self.np.frombuffer(block, self.np.int16).astype(self.np.float32) / 32768
        x = self.np.concatenate([self.last, a])[None]
        self.last = a[-64:]
        p, self.h, self.c = self.net.run(None, {'input': x, 'h': self.h, 'c': self.c})
        return float(p.reshape(-1)[0])


class Word:
    """Our own last piece of the wake word, taught on this laptop: from 16 pictures of 96 numbers to one answer. Three small
    sums, so it needs nothing but numpy. There can be several of them, each taught in another order: where one slips, the
    others do not, and what counts is what they think together."""

    def __init__(self, path):
        import numpy as np
        self.np = np
        with np.load(path) as d:
            w = {k: d[k] for k in d.files}
        self.line, self.row = float(w.pop('line', WAKE)), int(w.pop('row', ROW))
        if w['mean'].ndim == 1:
            w = {k: v[None] for k, v in w.items()}
        self.nets = [{k: v[i] for k, v in w.items()} for i in range(len(w['mean']))]

    def __call__(self, heard):
        np = self.np
        z = sum(self.one(w, heard) for w in self.nets) / len(self.nets)
        return float(1 / (1 + np.exp(-min(max(z, -30.0), 30.0))))

    def one(self, w, heard):
        np = self.np
        x = ((heard - w['mean']) / w['std']).reshape(-1)
        for a, n in (('a', 'n1'), ('b', 'n2')):
            x = w[a + '_weight'] @ x + w[a + '_bias']
            x = (x - x.mean()) / np.sqrt(x.var() + 1e-5) * w[n + '_weight'] + w[n + '_bias']
            x = np.maximum(x, 0)
        return float((w['c_weight'] @ x + w['c_bias'])[0])


class Whose:
    """Whose voice it is. A voice becomes 256 numbers, and two sentences of one person point in nearly the same direction. The
    model is WeSpeaker's (ResNet34, CC-BY-4.0); what it is compared with is a file that somebody adds (none comes along).
    It is loaded when somebody has said the wake word, and not before: at rest it costs nothing."""

    def __init__(self, folder):
        import numpy as np
        import onnxruntime as ort
        o = ort.SessionOptions()
        o.inter_op_num_threads, o.intra_op_num_threads = 1, 2
        o.log_severity_level = 4
        o.enable_cpu_mem_arena = False
        self.np = np
        with np.load(os.path.join(folder, 'his.npz')) as d:
            self.word, self.talk = d['word'], d['talk']
            self.line = {'word': float(d['line_word']), 'talk': float(d['line_talk'])}
        self.net = ort.InferenceSession(os.path.join(folder, 'voice.onnx'), providers=['CPUExecutionProvider'], sess_options=o)
        self.window = (0.54 - 0.46 * np.cos(2 * np.pi * np.arange(400) / 399)).astype(np.float32)
        # 80 triangles on the mel scale, from 20 to 8000 Hz, the way the model was taught.
        mel = lambda f: 1127.0 * np.log(1 + f / 700.0)
        low, step = mel(20.0), (mel(8000.0) - mel(20.0)) / 81
        m, self.ladder = mel(np.arange(256) * RATE / 512), np.zeros((257, 80), np.float32)
        for i in range(80):
            a = low + i * step
            self.ladder[:256, i] = np.maximum(0, np.minimum((m - a) / step, (a + 2 * step - m) / step))

    @staticmethod
    def there(folder):
        return all(os.path.isfile(os.path.join(folder, f)) for f in ('his.npz', 'voice.onnx'))

    def spoken(self, a):
        """Only where somebody speaks: pauses and a quiet room say nothing about a voice."""
        np, n = self.np, len(a) // 320
        f = a[:n * 320].reshape(n, 320).astype(np.float32)
        v = np.sqrt((f ** 2).mean(1))
        on = np.convolve(v > max(np.percentile(v, 95) * 0.12, 40), np.ones(5), 'same') > 0
        b = f[on].reshape(-1)
        return b if len(b) > RATE // 4 else f.reshape(-1)

    def bands(self, a):
        np = self.np
        n = 1 + (len(a) - 400) // 160
        x = a[np.arange(400)[None] + 160 * np.arange(n)[:, None]]
        x = x - x.mean(1, keepdims=True)
        x = np.concatenate([x[:, :1] * 0.03, x[:, 1:] - 0.97 * x[:, :-1]], 1) * self.window
        b = np.log(np.maximum((np.abs(np.fft.rfft(x, 512)) ** 2) @ self.ladder, 1.1920929e-07)).astype(np.float32)
        return b - b.mean(0, keepdims=True)

    def like(self, sound, kind):
        """How much this is like him, -1 to 1: the nearest of the ways he speaks (near, quiet, across the room)."""
        a = self.np.frombuffer(sound, self.np.int16)
        if len(a) < RATE // 2:
            return -1.0
        e = self.net.run(None, {self.net.get_inputs()[0].name: self.bands(self.spoken(a))[None]})[0].reshape(-1)
        return float((getattr(self, kind) @ (e / (self.np.linalg.norm(e) + 1e-9))).max())


class Name:
    """Waits for "Hey Claude" and understands nothing else. The two files for the sound are those of openWakeWord, which are run
    here without the rest of it: it stays in memory all day, and that would make it four times as big."""

    def __init__(self, folder, file=MODELS[0]):
        import numpy as np
        import onnxruntime as ort
        o = ort.SessionOptions()
        o.inter_op_num_threads = o.intra_op_num_threads = 1
        o.log_severity_level = 4
        o.enable_cpu_mem_arena = False
        # Asleep between two looks, not going round and round.
        o.add_session_config_entry('session.intra_op.allow_spinning', '0')
        self.np = np
        self.mel, self.ear = (ort.InferenceSession(os.path.join(folder, n + '.onnx'), providers=['CPUExecutionProvider'], sess_options=o) for n in ('melspectrogram', 'embedding_model'))
        self.word = Word(os.path.join(folder, file))
        self.line, self.last = self.word.line, collections.deque([0.0] * self.word.row, self.word.row)
        self.rest, self.sound = b'', np.zeros(480, np.float32)
        self.bands, self.heard = np.ones((76, 32), np.float32), np.zeros((16, 96), np.float32)
        self.floor, self.awake = 0.01, 0
        # What it knows of a quiet room, to compare with.
        noise = np.random.default_rng(1).integers(-300, 300, 1280 * 26).astype(np.int16).tobytes()
        self.look(noise)

    def __call__(self, block):
        """0 to 1. In a quiet room it only measures how loud it is: the rest costs a hundred times as much. As soon as
        something is louder than the room usually is, it looks at that, at the second and a half before, and at what follows."""
        a = self.np.frombuffer(block, self.np.int16).astype(self.np.float32)
        v = float(self.np.sqrt(a.dot(a) / len(a))) / 32768
        # A fan or a street is soon taken for quiet; a voice comes and goes too fast for that.
        self.floor = min(v, self.floor * 1.004) if v > 1e-5 else self.floor
        self.awake = int(2 / STEP) if v > max(0.0012, 2.2 * self.floor) else self.awake - 1
        if self.awake > 0:
            return self.look(block)
        self.rest = (self.rest + block)[-48000:]
        return 0.0

    def look(self, block):
        """How much the last second and a half sounded like it. A look each 80 ms."""
        np, best = self.np, 0.0
        self.rest += block
        while len(self.rest) >= 2560:
            a, self.rest = np.frombuffer(self.rest[:2560], np.int16).astype(np.float32), self.rest[2560:]
            x = np.concatenate([self.sound, a])
            self.sound = x[-480:]
            new = self.mel.run(None, {self.mel.get_inputs()[0].name: x[None]})[0].reshape(-1, 32) / 10 + 2
            self.bands = np.concatenate([self.bands, new])[-76:]
            e = self.ear.run(None, {self.ear.get_inputs()[0].name: self.bands[None, :, :, None]})[0].reshape(1, 96)
            self.heard = np.concatenate([self.heard, e])[-16:]
            # Some moments in a row: a single one is a slip.
            self.last.append(self.word(self.heard))
            best = max(best, min(self.last))
        return best

    def forget(self):
        """Somebody else said it: it is not to be heard a second time out of the same sound."""
        self.heard[:] = 0
        self.last.extend([0.0] * self.word.row)


class Echo:
    """The bar's own voice comes back out of the loudspeaker into the microphone. The bar has said which sound it plays, so a
    block that holds much more than that sound can explain is somebody else. How loud it comes back and how late is learned
    while it plays. Where nothing comes back (headphones), any voice is more."""
    EDGES = 4, 10, 18, 28, 42, 60, 86, 128     # seven bands from 125 to 4000 Hz
    LATE = 16           # in blocks: no echo is later than this
    MARGIN = 4.0        # so much over what was to be expected, 6 dB
    SURE = 6            # blocks of its own voice heard, before it trusts what it knows
    FLOOR = 150 ** 2    # quieter than this is nobody
    # How loud it comes back is taken from the blocks in the lower part: where he speaks early, his voice is in the upper ones.
    # Measured with made-up sound: with 70 he was missed when he began in the first half second, with 25 it heard itself.
    PART = 40

    def __init__(self, path, before):
        import wave
        import numpy as np
        self.np, self.window = np, np.hanning(BLOCK)
        with wave.open(path) as w:
            if w.getsampwidth() != 2 or w.getnchannels() != 1:
                raise ValueError('not a sound of ours')
            rate, a = w.getframerate(), np.frombuffer(w.readframes(w.getnframes()), np.int16)
        a = np.interp(np.arange(int(len(a) * RATE / rate)) * rate / RATE, np.arange(len(a)), a)
        self.ref = np.array([self.bands(a[i:i + BLOCK]) for i in range(0, len(a) - BLOCK + 1, BLOCK)])
        if not len(self.ref):
            raise ValueError('no sound')
        quiet = [self.of(b) for b in before]
        self.noise = np.median(quiet, 0) if quiet else np.zeros(len(self.EDGES) - 1)
        self.heard = []

    def bands(self, a):
        np = self.np
        x = np.abs(np.fft.rfft(a * self.window)) ** 2 / (BLOCK * BLOCK * 0.1875)
        return np.array([x[i:j].sum() for i, j in zip(self.EDGES, self.EDGES[1:])])

    def of(self, block):
        return self.bands(self.np.frombuffer(block, self.np.int16).astype(self.np.float64))

    def __call__(self, block):
        """Whether this block, the next one since "held", holds more than the echo."""
        np = self.np
        m = self.of(block)
        self.heard.append(m)
        n = len(self.heard)
        heard = np.array(self.heard)
        ref = np.zeros((n + self.LATE, len(m)))
        ref[:min(len(ref), len(self.ref))] = self.ref[:len(ref)]
        # How late it comes: where the two get loud and quiet together.
        level = lambda x: np.log(x.sum(1) + self.FLOOR)
        loud, best, late = level(heard), 0.0, 3
        for d in range(self.LATE):
            r = level(np.concatenate([np.zeros((d, len(m))), ref])[:n])
            if n > 3 and r.std() and loud.std():
                c = float(np.corrcoef(loud, r)[0, 1])
                if c > best:
                    best, late = c, d
        # What was to be expected: the sound so late, a block more or less, and what still rings in the room.
        expect, ring = np.zeros_like(heard), 0
        for t in range(n):
            near = ref[max(0, t - late - 1):max(0, t - late + 2)]
            ring = np.maximum(near.max(0) if len(near) else 0, 0.5 * ring)
            expect[t] = ring
        there = expect.sum(1) > 0.02 * self.ref.sum(1).max()
        if there.sum() < self.SURE:
            return False
        back = np.percentile(heard[there] / (expect[there] + 1), self.PART, axis=0)
        left = np.maximum(m - self.MARGIN * back * expect[-1] - 4 * self.noise, 0).sum()
        return bool(left > 0.5 * m.sum() and m.sum() > self.FLOOR)


def without_greeting(text, greeting):
    """The sentence without the words of the bar in front of it, where he has spoken into them. They go only where they are
    surely the greeting: one behind the other, from its first word on or up to its last. A single one that was heard wrongly,
    or not at all, is forgiven if the next two are right, or most of those behind it. So "How do I mute the sound?" and "May I ask something?" are his."""
    import difflib
    bare = lambda w: re.sub(r'\W', '', w.lower())
    ours, words = [w for w in map(bare, greeting.split()) if w], text.split()
    same = lambda i, k: i < len(words) and k < len(ours) and difflib.SequenceMatcher(None, bare(words[i]), ours[k]).ratio() >= 0.75
    first = next((k for k in range(len(ours)) if same(0, k)), None)
    if first is None:
        return text
    i, k = 1, first + 1
    while i < len(words) and k < len(ours):
        if same(i, k):
            i, k = i + 1, k + 1
        elif same(i + 1, k + 1) and same(i + 2, k + 2) or sum(same(i + j, k + j) for j in range(1, 6)) >= 3:
            i, k = i + 1, k + 1
        elif same(i, k + 1) and same(i + 1, k + 2):
            k += 1
        else:
            break
    whole = i == len(words)
    if first and k < len(ours) or i < 2 and not whole:
        return text
    if not whole and ours[k - 1] == 'how':
        # It was still at "Hey Ada, ..." when he said "How do I ...", or it had just said it itself: then a word too many is
        # better than an order out of a question.
        i -= 1
    return ' '.join(words[i:])


def runs_out(until, now=time.monotonic, sleep=time.sleep):
    """Waits for the moment in that list. The greeting puts it off in the meantime."""
    while (left := until[0] - now()) > 0:
        sleep(min(left, 0.5))


def loud(block):
    import array
    import math
    a = array.array('h', block)
    v = math.sqrt(sum(x * x for x in a[::4]) / (len(a) // 4)) / 32768
    return max(0, min(100, round((20 * math.log10(max(v, 1e-6)) + 55) * 2.2)))


def microphone(put):
    """The one that is chosen in Windows."""
    import sounddevice as sd
    s = sd.RawInputStream(samplerate=RATE, blocksize=BLOCK, channels=1, dtype='int16', callback=lambda data, n, at, flags: put(bytes(data)))
    s.start()
    return s


def from_file(path, put, fast):
    import wave
    w = wave.open(path)
    rate, wide = w.getframerate(), w.getnchannels()
    raw = w.readframes(w.getnframes())
    if rate != RATE or wide != 1:
        import numpy as np
        a = np.frombuffer(raw, np.int16).reshape(-1, wide)[:, 0].astype(np.float32)
        n = int(len(a) * RATE / rate)
        raw = np.interp(np.arange(n) * rate / RATE, np.arange(len(a)), a).astype(np.int16).tobytes()
    raw += bytes(2 * RATE * 12)
    t = time.monotonic()
    for i in range(0, len(raw) - 2 * BLOCK + 1, 2 * BLOCK):
        put(raw[i:i + 2 * BLOCK])
        if not fast:
            t += STEP
            time.sleep(max(0, t - time.monotonic()))
    put(None)


class Nothing:
    def start(self):
        pass

    def stop(self):
        pass


def ahead():
    """Somebody is waiting for this one, while videos and the like can wait."""
    import ctypes
    k = ctypes.windll.kernel32
    k.GetCurrentProcess.restype = ctypes.c_void_p
    k.SetPriorityClass(ctypes.c_void_p(k.GetCurrentProcess()), 0x8000)


def main():
    global CALL, CALL_AR, TALK
    args = sys.argv[1:]
    option = lambda name: args[args.index(name) + 1] if name in args else None
    file, wake, model = option('--file'), option('--wake'), option('--name')
    if model not in (None, *MODELS):
        # Another file is none that anybody has taught.
        end('engine')
    if model == MODELS[1]:
        CALL, CALL_AR, TALK = called(*GEMINI)
    whose, last = None, []
    mine = option('--whose')
    if mine and not wake:
        # For a yes and for what follows a reply. Without the learned voice nothing may listen like that.
        if not Whose.there(mine):
            end('engine')
        try:
            whose = Whose(mine)
        except Exception as e:
            print(type(e).__name__, e, file=sys.stderr)
            end('engine')
    greets, told_alone = False, threading.Event()

    def owner():
        # Never a read that waits: while one does, no library that asks for the input can be loaded.
        import ctypes
        import msvcrt
        pipe, left, rest = msvcrt.get_osfhandle(0), ctypes.c_ulong(), b''
        peek = ctypes.windll.kernel32.PeekNamedPipe
        while peek(ctypes.c_void_p(pipe), None, 0, None, ctypes.byref(left), None):
            if left.value:
                *lines, rest = (rest + os.read(0, left.value)).split(b'\n')
                # Before that there is nothing but the names.
                orders.extend(l for l in (l.strip().decode('utf-8', 'replace') for l in lines) if told_alone.is_set() and (l in ('hold', 'go on') or l.startswith('hold\t')))
            # The bar waits for an answer then.
            time.sleep(0.02 if told_alone.is_set() else 0.1)
        die()

    threading.Thread(target=owner, daemon=True).start()
    blocks, opened = queue.Queue(), threading.Event()
    if file:
        mic = Nothing()
        threading.Thread(target=from_file, args=(file, blocks.put, False), daemon=True).start()
    else:
        # A driver that hangs says nothing, and the first of them is asked by the import already.
        threading.Thread(target=lambda: opened.wait(12) or end('microphone'), daemon=True).start()
        try:
            import sounddevice                                                              # noqa: F401
        except Exception as e:
            # Not the fault of the microphone: somebody else can listen.
            print(type(e).__name__, e, file=sys.stderr)
            end('engine')
        try:
            mic = microphone(blocks.put)
        except Exception as e:
            print(type(e).__name__, e, file=sys.stderr)
            end('microphone')
        opened.set()

    if wake:
        # The model of the sentences is not even loaded until somebody says the word.
        name, last, near = Name(wake, model) if model else Name(wake), collections.deque(maxlen=int(TURNED / STEP)), None
        most, since = 0.0, 0
        say('ready')
        while True:
            try:
                b = blocks.get(timeout=PATIENCE)
            except queue.Empty:
                end('microphone')
            if b is None:
                end('quiet')
            last.append(b)
            v = name(b)
            if v < name.line:
                # It was nearly the name, and that is over since half a second.
                most, since = (v, 0) if v > most else (most, since + 1)
                if since * STEP > 0.5:
                    if most > 0.1:
                        note(wake, 'nearly the name %.2f' % most)
                    most, since = 0.0, 0
                continue
            if '--anybody' in args or not Whose.there(wake):
                break
            try:
                whose = Whose(wake)
            except Exception as e:
                # He is not locked out by a broken file. The bar is not told that it was him, and so does nothing by itself
                # that needs him.
                print(type(e).__name__, e, file=sys.stderr)
                break
            near = whose.like(b''.join(last), 'word')
            break
        note(wake, 'the name %.2f, voice %.2f' % (v, -1 if near is None else near))
        # "Hey Claude, open ..." may be said in one breath: what follows is already on its way. A visitor, a film, or he
        # himself with music around him: whoever turns the music down can wait for the sentence, which says much more.
        known = near is None or near >= whose.line['word']
        say('wake' if known else 'maybe %d' % max(0, round(near * 100)))
        # Somebody it does not know is not greeted, least of all by the name of somebody else.
        greets = known and '--greet' in args

    # reading: the microphone is closed for it. talking: there is something to be read. over: no more sound comes.
    reading, talking, over = threading.Event(), threading.Event(), threading.Event()

    until = [time.monotonic() + LIMIT]

    def clock():
        runs_out(until)
        over.set()
        if not reading.is_set() and not talking.is_set():
            end('time')
        # Not from here: a driver may hang in it, and then nobody would look at the clock.
        threading.Thread(target=mic.stop, daemon=True).start()
        blocks.put(bytes(2 * BLOCK))
        time.sleep(READING)
        end('time')

    def more():
        try:
            return blocks.get(timeout=PATIENCE)
        except queue.Empty:
            end('time' if over.is_set() else 'microphone')

    def tell(texts, whole):
        if whose:
            # The wake word is short. The whole sentence says much more about a voice, so it is asked again: with the wake
            # word in front there is more of it, and without it there is nothing of the music that played until then.
            s = b''.join(sound[led:])
            # Behind a greeting that he has spoken into, only what came after the bar was still is compared, and only that
            # can make it his. What is before, nobody has compared: so there may be next to nothing of it.
            enough, ours, head = True, True, None
            if echoed:
                after = [i for i in range(echoed, len(sound)) if talked[i]]
                enough = len(after) * STEP >= REST
                ours = sum(talked[:echoed]) * STEP <= BARGE
                at = [i for i in range(len(sound)) if talked[i]]
                ours = ours and all((b - a - 1) * STEP < BREAK or a * STEP > WITHIN for a, b in zip(at, at[1:]))
                if enough:
                    s = b''.join(sound[echoed:])
                    # And the first second of it by itself: somebody else who went on a little longer is not outweighed by him.
                    head = b''.join(sound[echoed:after[int(REST / STEP) - 1] + 1])
            own, both = whose.like(s, 'talk'), whose.like(b''.join(last) + s, 'talk')
            note(wake, 'sentence %.1f s, alone %.2f, with the name %.2f, one breath %s' % (len(s) / 2 / RATE, own, both, led > 0))
            # Where too little came after the greeting to judge by, nobody is sent away either: the row waits for a click.
            if enough and max(own, both) < whose.line['talk']:
                end('other')
            # In between, the bar is told nothing: then it waits for a click, and Claude is not asked.
            note(wake, 'enough %d, his words only %d, first second %.2f' % (enough, ours, -1 if head is None else whose.like(head, 'talk')))
            if enough and ours and (head is None or whose.like(head, 'talk') >= SOME) and (own >= ALONE or led and own >= SOME and both >= BOTH):
                say('his')
        if len(texts) > 1:
            say('else ' + texts[1])
        say(('said ' if whole else 'perhaps ') + texts[0])
        # This closes the microphone too.
        die()

    threading.Thread(target=clock, daemon=True).start()
    ahead()
    b = more()
    say('on')
    try:
        voice = Voice()
    except Exception as e:
        print(type(e).__name__, e, file=sys.stderr)
        end('engine')
    # Not at the same time as the one above: two threads that load the same libraries wait for each other for ever.
    reader = Reader(option('--card'))

    before, sound = int(BEFORE / STEP), []
    speaking, still, spoken, quiet, n, asked, told, count, peeked = False, 0, 0, 0, 0, None, None, 0, False
    # led: so many blocks at the start of `sound` are from before the name was recognised.
    # deaf: so many seconds of silence it takes before anything counts again.
    again, fresh, deaf, named, led = 0, 0, 0, False, 0
    # The greeting. silent: blocks in a row without a voice, whatever becomes of the sentence. held: since so many blocks
    # the bar speaks. alone: the bar knows that he waits. ends: the voice at the very end of the greeting.
    silent, held, alone, ends = 0, 0, False, []
    # Speaking into it. kept: all that was heard since "held". voiced, more: for each of these blocks whether somebody
    # speaks, and whether it is more than the echo. says: the words of the bar, to be taken off `into` which he has spoken.
    # echoed: so many blocks at the start of `sound` have the bar in them.
    # talked: as voiced, for the blocks of `sound`.
    kept, voiced, louder, echo, says, into, echoed, talked = [], [], [], None, '', '', 0, []
    # tail: the echo of a greeting that has just ended, for the next `tails` blocks.
    tail, tails = None, 0
    while True:
        if b is None:
            end('quiet')
        if reader.ready.is_set() and reader.eyes() is None:
            end('engine')
        order = orders.popleft() if orders else None
        if held:
            # The bar is speaking, and that is no sentence of anybody.
            held += 1
            v = voice(b) >= 0.5
            ends = ends + [b] if v else []
            kept.append(b)
            voiced.append(v)
            louder.append(bool(echo) and echo(b) and v)
            fired = sum(louder[-LOUDER[1]:]) >= LOUDER[0]
            if fired or order == 'go on' or held * STEP > HELD:
                # He speaks: either into it, or he still does when it has ended. Then nothing of him is thrown away.
                if fired or sum(louder[-8:]) >= 3:
                    # All of it, so that nothing of him is cut off: he may have begun long before he was loud enough to be
                    # told apart. The words of the bar are taken off what is written down. Where his voice was learned and
                    # he was heard over the bar, it begins a moment before that: else nothing of it could be called his.
                    # Where the bar had finished anyway, there is nothing to stop and nothing is cut off.
                    start, over_it = 0, fired and held <= len(echo.ref)
                    if over_it and whose:
                        start = len(louder) - 1
                        for j in range(start, -1, -1):
                            if louder[j]:
                                start = j
                            elif start - j > 6:
                                break
                        start = max(0, start - 3)
                    speaking, sound, talked = True, kept[start:], voiced[start:]
                    spoken, deaf = sum(talked), 0
                    into, echoed = says, len(sound) + (STOP if over_it else 0)
                    if order != 'go on':
                        say('over')
                    tail = None
                else:
                    # He answers before its last word has quite died away. A longer one is that word itself, which came late
                    # out of the loudspeaker, or somebody who has talked into it unheard: half a sentence is none.
                    short = 0 < len(ends) * STEP <= AT_ONCE
                    # And a short one is only his if it is more than the greeting explains.
                    early = short and (echo is None or any(louder[-len(ends):]))
                    speaking, sound, spoken, deaf = early, ends if early else [], len(ends) if early else 0, BEFORE if ends and not short else 0
                    # What the loudspeaker still has comes in the next moments.
                    tail, tails = None if early else echo, Echo.LATE
                held, still, silent, quiet, fresh, again, ends, kept, voiced, louder, echo = 0, 0, 0, 0, 0, 0, [], [], [], [], None
                until[0] = time.monotonic() + LIMIT
            b = more()
            continue
        if order and order.startswith('hold') and alone:
            alone = False
            if speaking or silent < 2 or over.is_set():
                say('busy')
            else:
                # What he says after it is a sentence of its own.
                held, named = 1, True
                _, path, says = (order.split('\t') + ['', ''])[:3]
                try:
                    echo = Echo(path, sound) if path else None
                except Exception as e:
                    print(type(e).__name__, e, file=sys.stderr)
                until[0] = time.monotonic() + HELD + LIMIT
                say('held')
                b = more()
                continue
        count += 1
        if count % 2 == 0 and blocks.qsize() < 4:
            say('level %d' % loud(b))
        p = voice(b)
        if tail:
            # The last of the greeting may only come now, and that is nobody.
            tails -= 1
            if not tail(b):
                p = min(p, 0.1)
            if not tails or p >= 0.5:
                tail = None
        silent = 0 if p >= 0.4 else silent + 1
        sound.append(b)
        quiet += 1
        if not speaking:
            sound = sound[-before:]
            # The microphone was closed for a moment, and somebody was speaking when it opened again: that is the end of a
            # sentence, not the beginning of one.
            if fresh > 0:
                fresh -= 1
                deaf = DONE if p >= 0.5 else deaf
            still = 0 if p >= 0.4 else still + 1
            if still * STEP >= deaf:
                deaf = 0
            if p >= 0.5 and not deaf:
                speaking, still, spoken, again = True, 0, 1, 0
                if wake and not named and count * STEP <= ONE_BREATH:
                    # "Hey Claude, what time is it?": the first word is older than the news that somebody said the name.
                    sound, led = list(last) + sound, len(last)
                named = True
            elif quiet * STEP > QUIET or over.is_set():
                end('time' if over.is_set() else 'quiet')
            elif greets and silent * STEP >= GREET and blocks.qsize() < 3:
                # And there is no more sound that nobody has looked at: he may be speaking in it.
                greets, alone = False, True
                told_alone.set()
                say('alone')
            b = more()
            continue
        spoken += p >= 0.5
        talked.append(p >= 0.5)
        again = again + 1 if p >= 0.4 else 0
        # After the end of a sentence it takes more than a click to go on with it.
        if again >= (1 if still * STEP < DONE else 3):
            still, asked = 0, None
        else:
            still += 1
        enough = spoken * STEP >= SHORT
        if enough:
            talking.set()
        if spoken * STEP >= PEEK and not peeked:
            peeked = True
            reader.peek(b''.join(sound), b''.join(sound[led:]))
        out_of_time = over.is_set()
        if asked is None and enough and (still * STEP >= LOOK or out_of_time):
            n += 1
            asked = n
            reader.ask(n, b''.join(sound), b''.join(sound[led:]))
        if still * STEP < DONE and not out_of_time:
            if asked is not None and told != asked:
                t = reader.answer(asked, 0)
                first = without_call(without_greeting(t[0][0], into), led > 0) if t and t[0] else ''
                if first:
                    told = asked
                    say('words ' + first)
            b = more()
            continue
        # It may have been the end of the sentence.
        if enough:
            closed = False
            t = reader.answer(asked, 0)
            if t is False:
                if still * STEP < PAUSE and not out_of_time:
                    b = more()
                    continue
                # The screen says that the microphone is closed now, and so it is.
                closed = True
                reading.set()
                mic.stop()
                say('wait')
                t = reader.answer(asked, None)
            if t is None:
                end('engine')
            texts, cut = t
            only = False
            if wake:
                bare = [x for x in (without_call(without_greeting(t, into), led > 0) for t in texts) if x]
                # His name and nothing else: it goes on listening, and does not say that it did not understand.
                texts, only = bare, bool(texts) and not bare
            if texts:
                if goes_on(texts[0]) and still * STEP < PAUSE and not closed and not out_of_time:
                    if told != asked:
                        told = asked
                        say('words ' + texts[0])
                    b = more()
                    continue
                # Whoever was still speaking when the time was over has not said all of it.
                tell(texts, not cut and still * STEP >= LOOK)
            if over.is_set():
                end('time')
            if closed:
                while not file and not blocks.empty():
                    blocks.get()
                try:
                    mic.start()
                except Exception as e:
                    print(type(e).__name__, e, file=sys.stderr)
                    end('microphone')
                # In this order: the clock may have looked in between.
                reading.clear()
                fresh = int(0.25 / STEP)
            talking.clear()
            if over.is_set():
                end('time')
            if not only:
                # He has said something, so he need not be asked.
                greets = False
                say('missed')
            elif closed:
                # The microphone is open again, and that is to be seen.
                say('on')
            # Only somebody who speaks gets another eight seconds, not a cough or a door.
            quiet = 0
        elif out_of_time:
            end('time')
        speaking, sound, led, asked, peeked, still, deaf = False, [], 0, None, False, 0, 0
        into, echoed, talked = '', 0, []
        reader.hint = None
        b = more()


if __name__ == '__main__':
    main()
