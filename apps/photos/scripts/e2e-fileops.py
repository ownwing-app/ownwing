#!/usr/bin/env python3
"""End-to-end test of file operations against the scratch test library (scripts/test-server.sh).

Every action goes through the API, and every result is checked on disk (and with exiftool where
metadata is involved). Outside changes are made directly on disk to exercise the watcher.
Signs in with a dev OwnWing token (scripts/dev-signin.mjs, needs node on PATH: eval "$(fnm env)").
Usage: scripts/e2e-fileops.py [base-url]
"""
import http.cookiejar, json, os, shutil, subprocess, sys, time, urllib.request


def setting(key, default):
    """This machine's setting (scripts/env.sh): the environment, else the repo-root local/env/photos.env."""
    if os.environ.get(key):
        return os.environ[key]
    here = os.path.dirname(os.path.abspath(__file__))
    path = os.path.join(here, '../../../local/env/photos.env')
    try:
        with open(path) as f:
            for line in f:
                k, _, v = line.strip().partition('=')
                if k == key and v:
                    return v.strip('"\'')
    except OSError:
        pass
    return default


DEV_HOME = setting('PHOTOS_DEV_HOME', os.path.join(os.environ.get('XDG_CACHE_HOME') or os.path.expanduser('~/.cache'), 'ownwing/photos-dev'))
TEST_ROOT = setting('PHOTOS_TEST_ROOT', os.path.join(DEV_HOME, 'test'))

BASE = sys.argv[1] if len(sys.argv) > 1 else 'http://127.0.0.1:8097'
LIB = os.path.join(TEST_ROOT, 'test-library')
APPDATA = os.path.join(TEST_ROOT, 'test-appdata')
jar = http.cookiejar.CookieJar()
op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
fails = 0


def call(method, path, body=None, raw=False):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data=data, method=method, headers={'content-type': 'application/json'})
    try:
        with op.open(req) as r:
            b = r.read()
            return b if raw else (json.loads(b) if b else None)
    except urllib.error.HTTPError as e:
        return {'_status': e.code, **json.loads(e.read() or b'{}')}


def check(name, cond, detail=''):
    global fails
    print(('PASS ' if cond else 'FAIL ') + name + (f'  [{detail}]' if detail and not cond else ''))
    if not cond:
        fails += 1


def exif(path, *tags):
    out = subprocess.run(['docker', 'run', '--rm', '-v', f'{LIB}:/l:ro', 'photos-dev:1', 'exiftool', '-j', '-n', *[f'-{t}' for t in tags],
                          '/l/' + os.path.relpath(path, LIB)], capture_output=True, text=True).stdout
    return json.loads(out)[0]


def wait_for(fn, timeout=60):
    t0 = time.time()
    while time.time() - t0 < timeout:
        v = fn()
        if v:
            return v
        time.sleep(1.5)
    return None


def timeline_ids(view='library'):
    b = call('GET', f'/api/timeline?view={view}', raw=True)
    return [int.from_bytes(b[i:i + 4], 'little') for i in range(0, len(b), 32)]


# OwnWing ID: a device token minted with the dev key (the test server trusts only that key)
SIGNIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'dev-signin.mjs')
token = subprocess.run(['node', SIGNIN, '--mint'], check=True, capture_output=True, text=True).stdout.strip()
call('POST', '/api/auth/phone', {'token': token, 'deviceName': 'e2e-fileops'})
check('signed in', call('GET', '/api/session')['signed_in'])
ids = timeline_ids()
check('timeline lists assets', len(ids) > 100, len(ids))
assets = {i: call('GET', f'/api/asset/{i}') for i in ids}

# --- rename a Live Photo: both halves follow ---
live = next((a for a in assets.values() if a['kind'] == 'live'), None)
check('a Live Photo pair was detected', live is not None)
if live:
    main = live['files'][0]['path']
    folder = os.path.dirname(main)
    r = call('POST', f"/api/asset/{live['id']}/rename", {'name': 'Plage à Rabat — test'})
    check('rename returns new path', r.get('path', '').endswith('Plage à Rabat — test.heic') or r.get('path', '').lower().endswith('.heic'), r)
    check('renamed still exists on disk', os.path.exists(os.path.join(LIB, folder, 'Plage à Rabat — test.heic')), os.listdir(os.path.join(LIB, folder))[:5])
    check('motion part renamed too', os.path.exists(os.path.join(LIB, folder, 'Plage à Rabat — test.mov')))
    check('old name gone', not os.path.exists(os.path.join(LIB, main)))
    r2 = call('POST', '/api/ops/undo', {'batch': r['batch']})
    check('undo rename', os.path.exists(os.path.join(LIB, main)) and r2.get('undone') == 2, r2)

# --- rename conflict is refused ---
pics = [a for a in assets.values() if a['kind'] == 'photo' and a['files']]
a, b = pics[0], pics[1]
same_folder = next((x for x in pics[1:] if os.path.dirname(x['files'][0]['path']) == os.path.dirname(a['files'][0]['path'])), None)
if same_folder:
    taken = os.path.splitext(os.path.basename(same_folder['files'][0]['path']))[0]
    r = call('POST', f"/api/asset/{a['id']}/rename", {'name': taken})
    check('rename onto an existing name is refused', r.get('_status') == 400 and os.path.exists(os.path.join(LIB, a['files'][0]['path'])), r)
r = call('POST', f"/api/asset/{a['id']}/rename", {'name': '../escape'})
check('rename with a slash is refused', r.get('_status') == 400, r)

# --- move to a new folder, favorite survives ---
call('POST', '/api/assets/flags', {'ids': [a['id']], 'favorite': True})
r = call('POST', '/api/assets/move', {'ids': [a['id']], 'folder': 'Test moves/Nouveau dossier'})
moved = call('GET', f"/api/asset/{a['id']}")
check('moved file on disk', os.path.exists(os.path.join(LIB, moved['files'][0]['path'])) and moved['files'][0]['path'].startswith('Test moves/Nouveau dossier/'), moved['files'])
check('favorite kept after move', moved['favorite'])
r2 = call('POST', '/api/assets/move', {'ids': [a['id']], 'folder': 'Camera Uploads'})
check('moving into Camera Uploads is refused', r2.get('_status') == 400, r2)
call('POST', '/api/ops/undo', {'batch': r['batch']})
back = call('GET', f"/api/asset/{a['id']}")
check('undo move', back['files'][0]['path'] == a['files'][0]['path'], back['files'])

# --- metadata into the file: date, Arabic caption, place ---
path = os.path.join(LIB, a['files'][0]['path'])
before = exif(path, 'ImageDataHash', 'DateTimeOriginal')
r = call('POST', '/api/assets/meta', {'ids': [a['id']], 'taken_local': '2021-07-14T18:30:00', 'tz': '+01:00',
                                     'description': 'غروب الشمس على البحر — coucher de soleil', 'gps': [34.0209, -6.8416]})
after = exif(path, 'DateTimeOriginal', 'OffsetTimeOriginal', 'Description', 'ImageDescription', 'GPSLatitude', 'GPSLongitude')
check('date written into the file', after.get('DateTimeOriginal') == '2021:07:14 18:30:00', after)
check('offset written', after.get('OffsetTimeOriginal') == '+01:00', after)
check('Arabic caption written', 'غروب' in str(after.get('Description', '')), after)
check('GPS written', abs(after.get('GPSLatitude', 0) - 34.0209) < 1e-3 and abs(after.get('GPSLongitude', 0) + 6.8416) < 1e-3, after)
d = call('GET', f"/api/asset/{a['id']}")
check('catalogue shows new date', time.strftime('%Y-%m-%d %H:%M', time.gmtime(d['taken_at'])) == '2021-07-14 18:30', d['taken_at'])
check('picture hash unchanged by metadata', exif(path, 'ImageDataHash')['ImageDataHash'] == before['ImageDataHash'])
check('no temp files left', not any(n.endswith('.part') for n in os.listdir(os.path.dirname(path))))
call('POST', '/api/ops/undo', {'batch': r['batch']})
check('undo metadata restores the date', exif(path, 'DateTimeOriginal').get('DateTimeOriginal') == before.get('DateTimeOriginal'))

# --- rotate (lossless orientation) ---
o0 = exif(path, 'Orientation').get('Orientation', 1)
r = call('POST', '/api/assets/meta', {'ids': [a['id']], 'rotate': 1})
o1 = exif(path, 'Orientation').get('Orientation')
check('rotate writes a new orientation', o1 != o0, (o0, o1))
call('POST', '/api/ops/undo', {'batch': r['batch']})

# --- trash and restore ---
tpath = os.path.join(LIB, b['files'][0]['path'])
r = call('POST', '/api/assets/trash', {'ids': [b['id']]})
check('trashed file left the library', not os.path.exists(tpath))
check('trashed file is in appdata', os.path.exists(os.path.join(APPDATA, 'trash', str(b['id']), os.path.basename(tpath))))
check('asset listed in trash', b['id'] in timeline_ids('trash') and b['id'] not in timeline_ids())
call('POST', '/api/assets/restore', {'ids': [b['id']]})
check('restored to its folder', os.path.exists(tpath))
check('restored asset back in library', b['id'] in timeline_ids())

# --- outside changes (watcher) ---
c = pics[2]
cpath = os.path.join(LIB, c['files'][0]['path'])
call('POST', '/api/assets/flags', {'ids': [c['id']], 'favorite': True})
os.makedirs(os.path.join(LIB, 'Outside'), exist_ok=True)
dst = os.path.join(LIB, 'Outside', 'moved by terminal' + os.path.splitext(cpath)[1])
os.rename(cpath, dst)
ok = wait_for(lambda: call('GET', f"/api/asset/{c['id']}")['files'][0]['path'].startswith('Outside/'))
check('watcher: a terminal mv keeps the same asset (and its favorite)', ok and call('GET', f"/api/asset/{c['id']}")['favorite'])
# copy then delete (another tool's "move" across file systems)
copy = os.path.join(LIB, 'Outside', 'copied then deleted' + os.path.splitext(cpath)[1])
shutil.copy2(dst, copy)
os.remove(dst)
ok = wait_for(lambda: call('GET', f"/api/asset/{c['id']}")['files'][0]['path'].endswith(os.path.basename(copy)), timeout=90)
check('watcher: copy + delete re-attaches the same asset', ok, call('GET', f"/api/asset/{c['id']}")['files'])
# a brand-new file
newf = os.path.join(LIB, 'Outside', 'brand new copy.jpg')
src_jpg = next(os.path.join(LIB, x['files'][0]['path']) for x in pics[3:] if x['files'][0]['path'].lower().endswith('.jpg'))
shutil.copy2(src_jpg, newf)
n0 = len(timeline_ids())
ok = wait_for(lambda: len(timeline_ids()) == n0 + 1)
check('watcher: a new file appears', ok)
os.remove(newf)
ok = wait_for(lambda: len(timeline_ids()) == n0, timeout=90)
check('watcher: a deleted file disappears (after the hold)', ok)
# put the moved file back where it was
os.rename(copy, cpath)
wait_for(lambda: call('GET', f"/api/asset/{c['id']}")['files'][0]['path'] == c['files'][0]['path'])
shutil.rmtree(os.path.join(LIB, 'Outside'), ignore_errors=True)
shutil.rmtree(os.path.join(LIB, 'Test moves'), ignore_errors=True)

print(f'\n{"ALL PASSED" if fails == 0 else f"{fails} FAILED"}')
sys.exit(1 if fails else 0)
