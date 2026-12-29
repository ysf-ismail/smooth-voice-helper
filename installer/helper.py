"""Two small jobs for setup.ps1, done with the Python copy that the helper of the bar starts from later. So whatever works
here works there too.

    helper.py check [no-sound]   loads every package once. Ends with 0 if all of them are there. The microphone stays closed
    helper.py look <ears.py>     which speech models are missing: one name in a line
    helper.py models <ears.py>   fetches the missing ones from huggingface.co and compares their checksums.
                                 "new base <its folder>" where that folder was not there before

It reads no login and sends none.
"""
import hashlib
import os
import re
import sys

# The two models that ears.py loads by name, in exactly this state: Systran, licence MIT, 23 November 2023.
SAME = {
    'tokenizer.json': 'fb7b63191e9bb045082c79fd742a3106a12c99513ab30df4a0d47fa6cb6fd0ab',
    'vocabulary.txt': '34ce3fe1c5041027b3f8d42912270993f986dbc4bb34cf27f951e34a1e453913',
}
MODELS = {
    'base': ('Systran/faster-whisper-base', 'ebe41f70d5b6dfa9166e2c581c45c9c0cfc57b66', {
        'config.json': '56a6d8110d311f19c8f0471e562832c7527f146b567275bfca59fcf7c184da9a',
        'model.bin': 'd01c3014881c9c6f3133c182f3d2887eb6ca1c789a7538c5c007196857a0a6a9', **SAME}),
    'small': ('Systran/faster-whisper-small', '536b0662742c02347bc0e980a01041f333bce120', {
        'config.json': 'b55496ac7940a7ae47d2c01eab40edfd8701feec1229d9cce3b40014383fb828',
        'model.bin': '3e305921506d8872816023e4c273e75d2419fb89b24da97b4fe7bce14170d671', **SAME}),
}


def wanted(ears):
    """The names that this ears.py asks for. One that is not in the list above stops the setup: it would not be found later."""
    with open(ears, encoding='utf-8') as f:
        g = re.search(r"^MODEL, SECOND = '([\w.-]+)', '([\w.-]+)'", f.read(), re.M)
    if not g or any(n not in MODELS for n in g.groups()):
        sys.exit('ears.py asks for a speech model that this setup does not know')
    return list(dict.fromkeys(g.groups()))


def there(name):
    """The folder of the model, if ears.py would find it: it looks for the state called "main" and never goes online."""
    from huggingface_hub import snapshot_download
    try:
        # Only for these files: a page of the model has others too, and without the list it says that something is missing.
        d = snapshot_download(MODELS[name][0], local_files_only=True, allow_patterns=list(MODELS[name][2]))
    except Exception:
        return None
    return d if all(os.path.isfile(os.path.join(d, f)) for f in MODELS[name][2]) else None


def right(folder, sums):
    for f, want in sums.items():
        h = hashlib.sha256()
        with open(os.path.join(folder, f), 'rb') as o:
            while b := o.read(1 << 20):
                h.update(b)
        if h.hexdigest() != want:
            # Else it would be taken for the right one the next time.
            real = os.path.realpath(os.path.join(folder, f))
            os.remove(os.path.join(folder, f))
            if os.path.isfile(real):
                os.remove(real)
            sys.exit('%s in %s is not the file it should be' % (f, folder))


def fetch(name):
    from huggingface_hub import constants, snapshot_download
    repo, state, sums = MODELS[name]
    # token=False: a login that is kept there is not used.
    folder = os.path.join(constants.HF_HUB_CACHE, 'models--' + repo.replace('/', '--'))
    # Said before it begins: a download that breaks off has to be known to the remover too.
    if not os.path.isdir(folder):
        print('new', name, folder, flush=True)
    d = snapshot_download(repo, revision=state, allow_patterns=list(sums), token=False)
    right(d, sums)
    # Fetched by its number, it is not found by its name yet.
    ref = os.path.join(folder, 'refs', 'main')
    os.makedirs(os.path.dirname(ref), exist_ok=True)
    with open(ref, 'w', encoding='ascii') as f:
        f.write(state)
    if not there(name):
        sys.exit('the speech model %s was fetched, but it is not found' % name)
    print(name, 'is here now', flush=True)


def main():
    os.environ.update(HF_HUB_DISABLE_TELEMETRY='1', HF_HUB_DISABLE_SYMLINKS_WARNING='1', HF_HUB_DISABLE_XET='1')
    job = sys.argv[1:2]
    if job == ['check']:
        import numpy, onnxruntime, ctranslate2, faster_whisper, av, edge_tts, huggingface_hub                # noqa: E401, F401
        if 'no-sound' not in sys.argv:
            import sounddevice                                                                              # noqa: F401
        print('packages : all of them load')
    elif job == ['look'] or job == ['models']:
        for name in wanted(sys.argv[2]):
            if there(name):
                continue
            if job == ['models']:
                fetch(name)
            else:
                print(name)
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()
