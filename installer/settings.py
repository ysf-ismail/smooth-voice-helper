"""Writes the few settings of Smooth Voice Helper into the settings file of the bar:

    settings.py <config.toml> [first]         what the setup writes. Gemini is left off
    settings.py <config.toml> gemini on|off   switches Gemini, after the check of it

Only while the bar is not running: it reads its settings when it starts and writes them itself. Only the lines below are
changed; everything else stays as it is, or as the program has it by itself. What was there before is kept next to it as
config.before-setup.toml. The first name comes from the environment, HEYGEMINI_NAME, so that no letter of it gets lost.

Without "first" only the maker and Gemini off are written: whatever else was changed in the settings since then stays.
"""
import json
import os
import re
import shutil
import sys
import tomllib


def quoted(name):
    """A name as TOML writes it. No signs that nobody can see, and not a whole novel."""
    name = ' '.join(''.join(c for c in name if c.isprintable()).split())[:40]
    return json.dumps(name, ensure_ascii=False)


def put(text, path, value):
    section, key = path.split('.')
    rows = text.split('\n')
    head = [i for i, r in enumerate(rows) if re.fullmatch(r'\s*\[\s*%s\s*\]\s*(#.*)?' % section, r)]
    if len(head) > 1:
        sys.exit('two sections called ' + section)
    if not head:
        rows = [r for r in '\n'.join(rows).rstrip('\n').split('\n')] + ([''] if text.strip() else []) + ['[%s]' % section, '']
        if not text.strip():
            rows = rows[1:]
        head = [len(rows) - 2]
    a = head[0] + 1
    b = next((i for i in range(a, len(rows)) if re.match(r'\s*\[[A-Za-z_"\[]', rows[i])), len(rows))
    at = [i for i in range(a, b) if re.match(re.escape(key) + r'\s*=', rows[i])]
    if at:
        rows[at[0]] = '%s = %s' % (key, value)
    else:
        while b > a and not rows[b - 1].strip():
            b -= 1
        rows.insert(b, '%s = %s' % (key, value))
    return '\n'.join(rows)


def flat(d, p=''):
    out = {}
    for k, v in d.items():
        out.update(flat(v, p + k + '.') if isinstance(v, dict) else {p + k: v})
    return out


def main():
    config, first = sys.argv[1], sys.argv[2:] == ['first']
    switch = sys.argv[3] if sys.argv[2:3] == ['gemini'] else None
    if switch not in (None, 'on', 'off'):
        sys.exit('gemini on, or gemini off')
    old = ''
    if os.path.isfile(config):
        with open(config, encoding='utf-8-sig') as f:
            old = f.read()
    try:
        before = tomllib.loads(old)
    except tomllib.TOMLDecodeError:
        # The bar would start with its own settings too, and keeps such a file itself.
        shutil.copyfile(config, config.replace('config.toml', 'config.unreadable.toml'))
        old, before, first = '', {}, switch is None
    on = 'true' if switch == 'on' else 'false'
    lines = {'ai.brain': on}
    if switch != 'off':
        lines['ai.maker'] = '"gemini"'
    if first:
        # "Answer anyone" does nothing while Gemini is off. Whoever switches it off later keeps it off, also after a new check.
        lines.update({'ai.anyone': 'true', 'search.wake': 'true', 'speech.on': 'true', 'speech.natural': 'true'})
        # The looks that came with 1.2, for somebody who begins with it. Whoever updates keeps the look there is.
        lines.update({'look.alt_tab': '"stack"', 'bar.island': 'true', 'bar.download_ring': 'true', 'bar.mic_light': 'true', 'looks.todo': 'true', 'looks.away': '5'})
        # These act in the name of the person, so they are off, in plain sight, until that person switches them on.
        lines.update({'ai.pilot': 'false', 'search.whatsapp': 'false', 'home.pulse': 'false'})
        name = quoted(os.environ.get('HEYGEMINI_NAME', ''))
        if name != '""':
            # The greeting takes only the first word of the name; "call_me" it says as it stands.
            lines['general.name'] = lines['speech.call_me'] = name
    new = old
    for path, value in lines.items():
        new = put(new, path, value)
    after = tomllib.loads(new)
    a, b = flat(before), flat(after)
    changed = {k for k in a.keys() | b.keys() if a.get(k) != b.get(k)}
    if not changed <= set(lines) or any(b[k] != tomllib.loads('x = ' + v)['x'] for k, v in lines.items()):
        sys.exit('more would change than was asked for: nothing written')
    # The copy of what was there before the setup: the switch afterwards does not write over it.
    if switch is None and os.path.isfile(config) and new != old:
        shutil.copyfile(config, config.replace('config.toml', 'config.before-setup.toml'))
    if new != old:
        os.makedirs(os.path.dirname(config), exist_ok=True)
        with open(config + '.new', 'w', encoding='utf-8', newline='\n') as f:
            f.write(new)
        os.replace(config + '.new', config)
    print('settings : ' + (', '.join(sorted(changed)) or 'as they were'))


if __name__ == '__main__':
    main()
