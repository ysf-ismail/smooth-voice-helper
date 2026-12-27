# The greeting and the two names, tried on main() of ears.py with made-up ears: no model, no microphone, no sound. The time is
# the number of blocks that were heard, so it takes a second.
# test_greet.py [ears.py]     without a file: the one beside this
import array
import contextlib
import importlib.util
import os
import queue
import sys
import threading
import types

sys.dont_write_bytecode = True      # no cache next to the source of the bar

HERE = os.path.dirname(os.path.abspath(__file__)).replace(os.sep, '/')
FILE = sys.argv[1] if len(sys.argv) > 1 else HERE + '/ears.py'
# A block of 32 ms: nobody speaks, he speaks, the moment in which the name is recognised, and the bar itself.
STILL, VOICE, NAME, BAR = (array.array('h', [v] * 512).tobytes() for v in (0, 1000, 7777, 3000))


class Over(BaseException):
    """The helper is done. It would end its process here."""


def ears():
    spec = importlib.util.spec_from_file_location('ears', FILE)
    e = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(e)
    return e


def seconds(kind, s):
    return [kind] * round(s / 0.032)


def scene(*parts, like=None, texts=('open Brave',), near=1.0, whose=True, slow=0, behind=0, args=('--greet',)):
    """What the helper says, with the second in which it says it, and what it reads. `parts`: blocks, and in between what the bar
    says to it. `near`: how much the name is like him. `whose`: his voice was learned. `slow`: reading takes so many looks.
    `behind`: so many blocks are waiting that nobody has looked at."""
    e = ears()
    todo = [x for p in parts for x in ([p] if isinstance(p, str) else p)]
    texts, lines, read, limits = list(texts), [], [], []
    clock = types.SimpleNamespace(blocks=0, reached=False)
    now = lambda: clock.blocks * e.STEP

    class Blocks(queue.Queue):
        """Hands out the scene, one block at each look."""

        def get(self, timeout=None):
            while todo and isinstance(todo[0], str):
                e.orders.append(todo.pop(0))
            clock.blocks += 1
            if limits and now() > limits[0][0]:
                clock.reached = True
            return todo.pop(0) if todo else None

        def qsize(self):
            return behind

    class Name:
        line = 0.5

        def __init__(self, folder, file='hey_claude.npz'):
            lines.append((0, 'file ' + file))

        def __call__(self, b):
            return float(b == NAME)

    class Whose:
        line = {'word': 0.36, 'talk': 0.4}
        there = staticmethod(lambda folder: whose)

        def __init__(self, folder):
            pass

        def like(self, sound, kind):
            return near if kind == 'word' else like(sound) if like else 1.0

    class Reader:
        def __init__(self, card=None):
            self.ready, self.hint, self.looks = threading.Event(), None, 0
            self.ready.set()

        def eyes(self):
            return self

        def peek(self, sound, bare):
            pass

        def ask(self, n, sound, bare):
            read.append(sound)
            self.looks = slow

        def answer(self, n, wait):
            self.looks -= 1
            if wait == 0 and self.looks >= 0:
                return False
            t = texts.pop(0) if len(texts) > 1 else texts[0]
            return [t] if t else [], False

    class Thread:
        """Nothing runs beside it. Of its clock only the moment is kept at which it would ring."""

        def __init__(self, target, args=(), daemon=None):
            self.target = target

        def start(self):
            if self.target.__name__ == 'clock':
                with contextlib.suppress(Over):
                    self.target()

    def keep(until):
        limits.append(until)
        raise Over

    def over():
        raise Over

    e.Name, e.Whose, e.Reader, e.Voice, e.runs_out = Name, Whose, Reader, lambda: lambda b: float(b != STILL), keep
    e.threading = types.SimpleNamespace(Lock=threading.Lock, Event=threading.Event, Condition=threading.Condition, Thread=Thread)
    e.queue = types.SimpleNamespace(Queue=Blocks, Empty=queue.Empty)
    e.time = types.SimpleNamespace(monotonic=now, sleep=lambda s: None, strftime=lambda f: '')
    e.die, e.ahead, e.say = over, lambda: None, lambda l: lines.append((now(), l))
    sys.argv = ['ears.py', '--wake', 'x', '--file', 'x', *args]
    try:
        e.main()
    except Over:
        pass
    scene.lines = [(t, l) for t, l in lines if not l.startswith(('level', 'file'))]
    scene.file, scene.read, scene.limit, scene.reached = next((l for _, l in lines if l.startswith('file')), None), read, limits[0][0] if limits else None, clock.reached
    return [l for _, l in scene.lines if l not in ('ready', 'on')]


def when(line):
    return next(t for t, l in scene.lines if l == line)


bad = []


def check(what, got, want=True):
    if got != want:
        bad.append(what)
    print('ok ' if got == want else 'BAD', what, '' if got == want else '\n    got  %s\n    want %s' % (got, want))


CALLED = seconds(STILL, 1) + seconds(VOICE, 0.6) + [NAME]
AT = 1.6 + 0.032
SAYS = ['his', 'said open Brave']
order = seconds(VOICE, 1.5)
end = seconds(STILL, 3)

# When.
check('only the name: it says so', scene(CALLED, seconds(STILL, 2)), ['wake', 'alone', 'end quiet'])
check('after 0.9 seconds', 0.88 < when('alone') - AT < 1.0)
check('without --greet nothing is new', scene(CALLED, seconds(STILL, 2), args=()), ['wake', 'end quiet'])
check('in one breath: never', scene(CALLED, order, end), ['wake', 'words open Brave'] + SAYS)
check('he goes on after 0.8 seconds: never', scene(CALLED, seconds(STILL, 0.8), order, end), ['wake', 'words open Brave'] + SAYS)
without = scene(CALLED, seconds(STILL, 0.8), order, end, args=()), when('said open Brave')
check('and nothing is slower for it', (scene(CALLED, seconds(STILL, 0.8), order, end), when('said open Brave')), without)
check('a click is no sentence, and it waits 0.9 seconds from there', (scene(CALLED, seconds(STILL, 0.5), [VOICE], seconds(STILL, 1.5)), 1.4 < when('alone') - AT < 1.5), (['wake', 'alone', 'end quiet'], True))
check('the end of the name is still to be heard', scene(CALLED, seconds(VOICE, 0.16), seconds(STILL, 2)), ['wake', 'alone', 'end quiet'])
check('he says the name once more and waits', scene(CALLED, seconds(VOICE, 0.6), seconds(STILL, 2), texts=['Hey Claude.']), ['wake', 'alone', 'end quiet'])
check('what he said was not understood: he is not asked', scene(CALLED, seconds(STILL, 0.4), seconds(VOICE, 0.6), seconds(STILL, 4), texts=['']), ['wake', 'missed', 'end quiet'])
check('there is sound that nobody has looked at', scene(CALLED, seconds(STILL, 2), behind=5), ['wake', 'end quiet'])
check('only once', scene(CALLED, seconds(STILL, 6)).count('alone'), 1)

# Who.
check('somebody else is not greeted', scene(CALLED, seconds(STILL, 2), near=0.3), ['maybe 30', 'end quiet'])
check('and his sentence goes the way it went', scene(CALLED, order, end, near=0.3), scene(CALLED, order, end, near=0.3, args=()))
check('no voice was learned: everybody is', scene(CALLED, seconds(STILL, 2), whose=False), ['wake', 'alone', 'end quiet'])

# The bar speaks. Its own voice is no sentence.
wait, greeting = seconds(STILL, 1), seconds(BAR, 2) + seconds(STILL, 0.2)
all_of_it = scene(CALLED, wait, 'hold', greeting, 'go on', seconds(STILL, 0.5), order, end)
check('its own voice is thrown away', all_of_it, ['wake', 'alone', 'held', 'words open Brave'] + SAYS)
check('and is in no sentence', len(scene.read) == 1 and BAR not in [scene.read[0][i:i + 1024] for i in range(0, len(scene.read[0]), 1024)])
check('without "go on" it goes on after 6 seconds', (scene(CALLED, wait, 'hold', seconds(STILL, 6.1), order, end), 'said open Brave' in [l for _, l in scene.lines]), (['wake', 'alone', 'held', 'words open Brave'] + SAYS, True))
check('and not before', scene(CALLED, wait, 'hold', seconds(STILL, 3), order, seconds(STILL, 1)), ['wake', 'alone', 'held', 'end quiet'])
check('he begins in the very moment', scene(CALLED, wait, seconds(VOICE, 0.064), 'hold', order, end), ['wake', 'alone', 'busy', 'words open Brave'] + SAYS)
check('nothing of that is lost', len(scene.read[0]) // 1024 >= round(1.5 / 0.032) + 2)
check('"hold" without "alone" is nothing', scene(CALLED, seconds(STILL, 0.3), 'hold', order, end), ['wake', 'words open Brave'] + SAYS)
check('"hold" and "go on" at once: the bar has given up', scene(CALLED, wait, 'hold', 'go on', seconds(STILL, 0.3), order, end), ['wake', 'alone', 'held', 'words open Brave'] + SAYS)
check('"go on" alone is nothing', scene(CALLED, wait, 'go on', order, end), ['wake', 'alone', 'words open Brave'] + SAYS)
check('he answers before it has quite ended', scene(CALLED, wait, 'hold', greeting, seconds(VOICE, 0.1), 'go on', order, end), ['wake', 'alone', 'held', 'words open Brave'] + SAYS)
check('and that beginning is kept', len(scene.read[0]) // 1024 >= round(1.6 / 0.032))
check('its last word comes late', scene(CALLED, wait, 'hold', seconds(BAR, 2), 'go on', seconds(BAR, 0.3), seconds(STILL, 0.6), order, end), ['wake', 'alone', 'held', 'words open Brave'] + SAYS)
check('nor is that in the sentence', len(scene.read) == 1 and BAR not in [scene.read[0][i:i + 1024] for i in range(0, len(scene.read[0]), 1024)])
check('he talks into it: half a sentence is none', scene(CALLED, wait, 'hold', greeting, seconds(VOICE, 0.6), 'go on', seconds(VOICE, 0.8), seconds(STILL, 2)), ['wake', 'alone', 'held', 'end quiet'])

# The clocks begin anew.
scene(CALLED, wait, 'hold', seconds(STILL, 5.9), 'go on', seconds(STILL, 9))
check('8 seconds without a word, from there', scene.lines[-1][1] == 'end quiet' and 7.9 < scene.lines[-1][0] - (AT + 1 + 5.9) < 8.2)
check('and 20 in all, from there', 19.9 < scene.limit - (AT + 1 + 5.9) < 20.2)
scene(CALLED, seconds(STILL, 9))
check('nobody has greeted: as ever', scene.lines[-1][1] == 'end quiet' and 7.9 < scene.lines[-1][0] - AT < 8.2 and 19.9 < scene.limit - AT < 20.2)
check('the clock never rings while the bar speaks', (scene(CALLED, wait, 'hold', seconds(STILL, 6)), scene.reached), (['wake', 'alone', 'held', 'end quiet'], False))
e = ears()
at, until = [0.0], [20.0]


def sleep(s):
    at[0] += s
    # The greeting comes in the meantime.
    if 5 <= at[0] < 5.5:
        until[0] = 27.0


e.runs_out(until, lambda: at[0], sleep)
check('it waits for the later moment', 27.0 <= at[0] < 27.6)

# He speaks into it. The sounds are made up: syllables of two voices, the one of the bar coming back quieter and later.
import tempfile
import wave
import numpy as np


def talk(seed, secs, base):
    r = np.random.default_rng(seed)
    out, at = np.zeros(int(secs * 16000)), 0
    while at < len(out):
        n = int(r.uniform(0.09, 0.24) * 16000)
        t, f0, f1, f2 = np.arange(n) / 16000, base * r.uniform(0.85, 1.2), r.uniform(300, 900), r.uniform(1000, 2600)
        s = sum((np.exp(-((k * f0 - f1) / 200) ** 2) + 0.6 * np.exp(-((k * f0 - f2) / 300) ** 2) + 0.03) * np.sin(2 * np.pi * k * f0 * t + r.uniform(0, 6)) for k in range(1, int(3800 / f0)))
        s *= np.hanning(n) ** 0.5
        out[at:at + n] += s[:len(out) - at]
        at += n + int(r.uniform(0.0, 0.07) * 16000)
    return out / np.sqrt((out ** 2).mean())


def blocks(a):
    return [np.clip(a[i:i + 512], -32767, 32767).astype(np.int16).tobytes() for i in range(0, len(a) - 511, 512)]


ref = talk(1, 1.92, 120) * 3000
SOUND = tempfile.gettempdir() + '/smooth_test_greet_%d.wav' % os.getpid()
with wave.open(SOUND, 'w') as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(16000)
    w.writeframes(ref.astype(np.int16).tobytes())
SAID = 'Hey Ada, how may I help you?'
HOLD = 'hold\t%s\t%s' % (SOUND, SAID)
LATE = 2400                                             # 150 ms from the loudspeaker to the microphone


def mic(his=0.0, begins=0.0, lasts=1.5, loud=1500):
    """The greeting as the microphone has it, and him: from `begins` seconds, `lasts` long, so loud."""
    a = np.zeros(max(len(ref) + LATE, int((begins + lasts) * 16000) if his else 0) // 512 * 512 + 512)
    a[LATE:LATE + len(ref)] += ref / 3000 * loud
    if his:
        s = talk(7, lasts, 190) * his
        at = int(begins * 16000)
        a[at:at + len(s)] += s[:len(a) - at]
    return blocks(a)


def in_sentence(block):
    return any(block == s[i:i + 1024] for s in scene.read for i in range(0, len(s), 1024))


HEARD = ['Hey Ada, how may open Brave']
check('its own voice alone is not him', scene(CALLED, wait, HOLD, mic(), 'go on', seconds(STILL, 0.3), order, end), ['wake', 'alone', 'held', 'words open Brave'] + SAYS)
m = mic(3000, 0.9)
check('he speaks into it: the bar is told', scene(CALLED, wait, HOLD, m, 'go on', end, texts=HEARD), ['wake', 'alone', 'held', 'over', 'words open Brave'] + SAYS)
check('before the greeting has ended', when('over') < AT + 1 + len(ref) / 16000)
check('and from his first word on it is in the sentence', in_sentence(m[int(0.9 * 16000) // 512]))
check('and the greeting before that is not', not in_sentence(m[8]))
m = mic(3000, 0.4)
check('also when he begins early', scene(CALLED, wait, HOLD, mic(3000, 0.4, 2.2), 'go on', end, texts=HEARD), ['wake', 'alone', 'held', 'over', 'words open Brave'] + SAYS)
scene(CALLED, wait, HOLD, m, 'go on', end, texts=HEARD)
check('and then too', in_sentence(m[int(0.4 * 16000) // 512]))
m = mic(350, 0.9, 2.2)
check('too quiet to be told apart, but he goes on: nothing is lost, and it waits for a click', scene(CALLED, wait, HOLD, m, 'go on', end, texts=HEARD)[-2:], ['words open Brave', 'said open Brave'])
check('from where it was', in_sentence(m[int(0.9 * 16000) // 512]))
# A third voice. What the check is given is asked: how much of it is not the stranger.
OTHER = blocks(talk(11, 1.6, 150) * 3000)
share = lambda sound: sum(sound[i:i + 1024] not in OTHER for i in range(0, len(sound), 1024)) / (len(sound) // 1024)
like = lambda sound: 0.9 if share(sound) > 0.9 else 0.6 if share(sound) > 0.6 else 0.1
quiet_after = seconds(STILL, 0.3)
got = scene(CALLED, wait, HOLD, OTHER, 'go on', quiet_after, order, end, like=like)
check('a stranger speaks into the greeting and he goes on: not his', 'his' not in got and 'over' in got)
got = scene(CALLED, wait, HOLD, mic(), 'go on', OTHER[:19], order, end, like=like)
check('a stranger behind the greeting who is not heard over it, and he goes on: not his', 'his' not in got)
got = scene(CALLED, wait, HOLD, mic(3000, 0.4, 2.6), 'go on', end, like=like, texts=HEARD)
check('he speaks into it at once and goes on: his', got[-2:], ['his', 'said open Brave'])
got = scene(CALLED, wait, HOLD, mic(3000, 0.9, 0.7, loud=0), 'go on', end, like=lambda s: 1.0, texts=HEARD)
check('next to nothing left after the greeting: not his, and not sent away', (got[-1], 'his' in got), ('said open Brave', False))
check('where no voice was learned nothing changes', scene(CALLED, wait, HOLD, mic(3000, 0.9), 'go on', end, texts=HEARD, whose=False)[-2:], ['words open Brave', 'said open Brave'])
check('there the sentence is all that was heard', in_sentence(mic(3000, 0.9)[8]))
check('only its own words: no order, and no "not understood"', scene(CALLED, wait, HOLD, mic(3000, 0.9, 0.6), 'go on', end, texts=['Hey Ada, how may I help you?']), ['wake', 'alone', 'held', 'over', 'end quiet'])
check('a file that is not there: it hears the greeting out', scene(CALLED, wait, 'hold\t/nowhere.wav\t' + SAID, mic(), 'go on', seconds(STILL, 0.3), order, end), ['wake', 'alone', 'held', 'words open Brave'] + SAYS)
late = np.zeros(len(ref) + 8000)
late[7200:7200 + len(ref)] += ref / 3000 * 1500
late = blocks(late)
n = len(ref) // 512
for name, w in (('his voice was learned', True), ('it was not', False)):
    check('its last word comes when it has said that it is quiet, ' + name, scene(CALLED, wait, HOLD, late[:n], 'go on', late[n:], seconds(STILL, 9), texts=['You?', 'view.'], whose=w), ['wake', 'alone', 'held', 'end quiet'])
    check('and he is heard right behind it, ' + name, scene(CALLED, wait, HOLD, late[:n], 'go on', late[n:], order, end, whose=w)[:4], ['wake', 'alone', 'held', 'words open Brave'])
m = mic() + seconds(STILL, 0.1)
check('he answers in the very moment in which it ends', scene(CALLED, wait, HOLD, m, 'go on', blocks(talk(7, 1.5, 190) * 3000), end)[-3:], ['words open Brave'] + SAYS)
check('a question into the greeting stays one', scene(CALLED, wait, HOLD, mic(3000, 0.9), 'go on', end, texts=['How do I mute the sound?'])[-1], 'said How do I mute the sound?')
check('the next sentence keeps its words', scene(CALLED, wait, HOLD, mic(), 'go on', seconds(STILL, 0.3), order, end, texts=['how may I help you'])[-1], 'said how may I help you')
os.remove(SOUND)

strip = ears().without_greeting
for heard, left in (('Hey Ada, how may I help you? Open Spotify.', 'Open Spotify.'), ('Hey Ada how may open Brave', 'open Brave'), ('how may I help you', ''), ('help you', ''), ('Hey, Ada. Turn it down', 'Turn it down'), ('Hey Other, how may I help you? Open Spotify.', 'Open Spotify.'), ('how may I help you open the door', 'open the door'),
                    ('I want the news', 'I want the news'), ('help me with this', 'help me with this'), ('open Brave', 'open Brave')):
    check('greeting off: ' + heard, strip(heard, SAID), left)
for his in ('How do I mute the sound?', 'How can I turn off the laptop?', 'how do I close Spotify', 'How is your day', 'How are you?', 'Hey Claude, how are you?', 'May I ask something?', 'Hey, how do I open Chrome',
            'How may I open Brave', 'How?', 'Help', 'you know what, open Brave', 'help me'):
    check('all his: ' + his, strip(his, SAID), his)
for heard, left in (('Hey Ada, How do I mute the sound?', 'How do I mute the sound?'), ('Hey Ida, how can I help you? Open Brave', 'Open Brave'), ('Hey, how may I help you? Open Brave', 'Open Brave'),
                    ('I help you open Brave', 'open Brave'), ('You?', ''), ('Hey Ada', ''), ('Hey Ada, open Brave', 'open Brave'), ('Hey Ada, how may I help you? How do I mute it?', 'How do I mute it?')):
    check('greeting off, too: ' + heard, strip(heard, SAID), left)
check('no name in it', strip('Hey, how may I help you? Open Brave', 'Hey, how may I help you?'), 'Open Brave')
check('without a greeting nothing goes', strip('how may I help you', ''), 'how may I help you')

# Which name.
check('without --name it is the file from before', (scene(CALLED, order, end), scene.file)[1], 'file hey_claude.npz')
check('the other one', (scene(CALLED, order, end, args=('--name', 'hey_gemini.npz')), scene.file)[1], 'file hey_gemini.npz')
check('no other file is opened', (scene(CALLED, order, end, args=('--name', '../his.npz')), scene.file), (['end engine'], None))
gemini = ('--name', 'hey_gemini.npz', '--greet')
for heard, left in (('Hey Gemini, open Brave.', 'open Brave.'), ('hey jiminy open Brave', 'open Brave'), ('Hey Gemeni, open Brave', 'open Brave'), ('Hi Gemini open Brave', 'open Brave'), ('OK Gemini, open Brave', 'open Brave'),
                    ('okay gemini open Brave', 'open Brave'), ('Hey Jimmy, open Brave', 'open Brave'), ('يا جيميناي افتح كروم', 'افتح كروم'), ('هاي جيميناي، افتح كروم', 'افتح كروم'), ('هاي جيمني افتح كروم', 'افتح كروم'),
                    ('open gemini', 'open gemini'), ('Hey Gemini, open Gemini', 'open Gemini'), ('افتح جيميناي', 'افتح جيميناي'), ("I'll do it tomorrow. Hey Gemini, open Spotify.", 'open Spotify.'), ('hey Claude open Brave', 'hey Claude open Brave'),
                    ('tell Jimmy that I am late', 'tell Jimmy that I am late')):
    check('gemini: ' + heard, scene(CALLED, order, end, texts=[heard], args=gemini)[-1], 'said ' + left)
for heard, left in (('Hey Claude, open Brave.', 'open Brave.'), ('hey gemini open Brave', 'hey gemini open Brave')):
    check('claude: ' + heard, scene(CALLED, order, end, texts=[heard])[-1], 'said ' + left)
check('gemini: only the name', scene(CALLED, seconds(VOICE, 0.6), seconds(STILL, 2), texts=['Hey Gemini.'], args=gemini), ['wake', 'alone', 'end quiet'])

print('%d wrong' % len(bad) if bad else 'all right')
sys.exit(bool(bad))
