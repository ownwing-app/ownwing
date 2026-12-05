#!/usr/bin/env python3
"""End-to-end test of phone backup (docs/decisions/0006-phone-backup.md) against a throwaway Photos
(scripts/backup-test-server.sh, :8096, its own reflink copy of the test library; never the real share).

It does what the iPhone does: registers a device, checks what the library already has, sends new
photos (a photo, a Live Photo pair, a video in several chunks out of order), stops one halfway and
resumes it, then checks every file on disk, the sorter's filing, the catalogue, a second run that
sends nothing, and that bad names and damaged chunks are refused.
Needs node (eval "$(fnm env)"), ffmpeg, exiftool and python3-PIL on the machine.
Usage: scripts/e2e-backup.py [base-url] [--fixtures DIR] [--gateway]
  --fixtures DIR: write raw answers for packages/contracts/photos
  --gateway: the server is `scripts/backup-test-server.sh gateway`; also checks that another person's
             backup lands in their own library only, and that someone without a library gets 403
"""
import base64, hashlib, json, os, random, shutil, subprocess, sys, tempfile, time, urllib.request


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

args = [a for a in sys.argv[1:] if not a.startswith('--')]
BASE = args[0] if args else 'http://127.0.0.1:8096'
FIX = sys.argv[sys.argv.index('--fixtures') + 1] if '--fixtures' in sys.argv else None
LIB = os.path.join(TEST_ROOT, 'backup-test-library')
USERS = os.path.join(TEST_ROOT, 'backup-test-users')
GATEWAY = '--gateway' in sys.argv
COOKIE = ''
fails = 0


def call(method, path, body=None, raw=None, headers=None):
    data = raw if raw is not None else (json.dumps(body).encode() if body is not None else None)
    h = {'content-type': 'application/json', 'cookie': COOKIE, **(headers or {})}
    req = urllib.request.Request(BASE + path, data=data, method=method, headers=h)
    try:
        with urllib.request.urlopen(req) as r:
            b = r.read()
            return json.loads(b) if b else None
    except urllib.error.HTTPError as e:
        return {'_status': e.code, **json.loads(e.read() or b'{}')}


def check(name, cond, detail=''):
    global fails
    print(('PASS ' if cond else 'FAIL ') + name + (f'  [{detail}]' if detail and not cond else ''))
    if not cond:
        fails += 1


def save(name, v):
    if FIX:
        with open(os.path.join(FIX, name), 'w') as f:
            json.dump(v, f, indent=1, sort_keys=True, ensure_ascii=False)
            f.write('\n')


def sha(b):
    return hashlib.sha256(b).hexdigest()


def put_chunk(upload, i, part):
    dig = 'sha-256=:' + base64.b64encode(hashlib.sha256(part).digest()).decode() + ':'
    return call('PUT', f'/api/backup/uploads/{upload}/{i}', raw=part, headers={'content-digest': dig, 'content-type': 'application/octet-stream'})


def send(begun, files, only=None):
    """Send the missing chunks, newest first; `only` limits how many (to stop halfway)."""
    sent = 0
    last = None
    for r in begun['resources']:
        data = files[r['role']]
        n = r['chunk_size']
        for i in reversed(r['missing']):
            if only is not None and sent >= only:
                return last
            last = put_chunk(r['upload'], i, data[i * n:(i + 1) * n])
            sent += 1
    return last


def wait_state(aid, want, timeout=90):
    t0 = time.time()
    st = None
    while time.time() - t0 < timeout:
        st = call('GET', f'/api/backup/assets/{aid}')
        if st.get('state') in want:
            return st
        time.sleep(1)
    return st


# --- fresh media no library has seen ---
tmp = tempfile.mkdtemp(prefix='photos-e2e-backup-')
rnd = random.Random(20261130)


def photo(name, make=True, date='2026:11:30 09:15:00'):
    from PIL import Image
    im = Image.new('RGB', (64, 48))
    im.putdata([(rnd.randrange(256), rnd.randrange(256), rnd.randrange(256)) for _ in range(64 * 48)])
    p = os.path.join(tmp, name)
    im.save(p, quality=90)
    tags = ['-DateTimeOriginal=' + date, '-OffsetTimeOriginal=-05:00'] + (['-Make=Apple', '-Model=iPhone 17 Pro'] if make else [])
    subprocess.run(['exiftool', '-q', '-overwrite_original', *tags, p], check=True)
    return open(p, 'rb').read()


def video(name, seconds):
    p = os.path.join(tmp, name)
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-f', 'lavfi', '-i', f'testsrc=size=320x240:rate=30:duration={seconds}',
                    '-c:v', 'libx264', '-qp', '0', '-pix_fmt', 'yuv420p', '-metadata', 'creation_time=2026-11-30T14:15:00Z', '-f', 'mov', p], check=True)
    return open(p, 'rb').read()


IMG = photo('IMG_9001.JPG')
LIVE_PHOTO = photo('IMG_9002.JPG')
LIVE_VIDEO = video('IMG_9002.MOV', 1)
VIDEO = video('IMG_9003.MOV', 6)

# --- sign in like the phone (dev key; the throwaway server trusts only it) ---
SIGNIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'dev-signin.mjs')
COOKIE = subprocess.run(['node', SIGNIN, BASE], check=True, capture_output=True, text=True).stdout.strip()
check('signed in', call('GET', '/api/session').get('signed_in'))
COOKIE_SAVED = COOKIE
COOKIE = ''
check('backup needs a session', call('GET', '/api/backup').get('_status') == 401)
COOKIE = COOKIE_SAVED

call('POST', '/api/sorter', {'mode': 'active'})
ov = call('GET', '/api/backup')
check('overview', ov.get('destination') == 'Camera Uploads' and ov.get('chunk_size') == 65536, ov)
dev = call('POST', '/api/backup/devices', {'install_id': 'e2e-install-0001', 'name': 'Test iPhone', 'model': 'iPhone18,1'})
check('device registered', dev.get('folder') == 'Camera Uploads/Test iPhone', dev)
save('backup_device.json', dev)
check('registering again is the same device', call('POST', '/api/backup/devices', {'install_id': 'e2e-install-0001', 'name': 'x'})['id'] == dev['id'])
D = dev['id']

# --- dedupe: a file already in the library (its bytes) ---
lib_file = next(os.path.join(dp, f) for dp, _, fs in os.walk(os.path.join(LIB, 'Camera')) for f in sorted(fs) if f.lower().endswith(('.jpg', '.heic')))
known = open(lib_file, 'rb').read()
time.sleep(2)
for _ in range(60):  # the startup scan stores SHA-256 for every file
    c = call('POST', '/api/backup/check', {'device': D, 'items': [{'key': 'lib', 'sha256': sha(known)}, {'key': 'new', 'sha256': sha(IMG), 'name': 'IMG_9001.JPG', 'taken': 1796030100, 'w': 64, 'h': 48, 'kind': 'photo'}]})
    if c['results'][0]['state'] == 'have':
        break
    time.sleep(2)
check('a library photo is "have"', c['results'][0]['state'] == 'have', c)
check('a new photo is "missing"', c['results'][1]['state'] == 'missing', c)
save('backup_check.json', c)

# --- a photo, in one go ---
b1 = call('POST', '/api/backup/assets', {'device': D, 'key': 'E2E/L0/001', 'taken': 1796030100, 'tz': -300, 'favorite': True,
                                          'resources': [{'role': 'photo', 'name': 'IMG_9001.JPG', 'size': len(IMG), 'sha256': sha(IMG)}]})
check('manifest accepted', b1.get('state') == 'receiving', b1)
save('backup_asset.json', b1)
last = send(b1, {'photo': IMG})
save('backup_chunk.json', last)
check('last chunk starts the check', last.get('state') == 'verifying', last)

# --- a Live Photo pair ---
b2 = call('POST', '/api/backup/assets', {'device': D, 'key': 'E2E/L0/002', 'taken': 1796030200, 'resources': [
    {'role': 'photo', 'name': 'IMG_9002.JPG', 'size': len(LIVE_PHOTO), 'sha256': sha(LIVE_PHOTO)},
    {'role': 'live_video', 'name': 'IMG_9002.MOV', 'size': len(LIVE_VIDEO), 'sha256': sha(LIVE_VIDEO)}]})
send(b2, {'photo': LIVE_PHOTO, 'live_video': LIVE_VIDEO})

# --- a video in several chunks: stop halfway, resume ---
b3 = call('POST', '/api/backup/assets', {'device': D, 'key': 'E2E/L0/003', 'resources': [{'role': 'video', 'name': 'IMG_9003.MOV', 'size': len(VIDEO), 'sha256': sha(VIDEO)}]})
n = b3['resources'][0]['chunks']
check('the video is several chunks', n >= 3, n)
send(b3, {'video': VIDEO}, only=n // 2)
again = call('POST', '/api/backup/assets', {'device': D, 'key': 'E2E/L0/003', 'resources': [{'role': 'video', 'name': 'IMG_9003.MOV', 'size': len(VIDEO), 'sha256': sha(VIDEO)}]})
check('resume answers only the missing chunks', again['id'] == b3['id'] and len(again['resources'][0]['missing']) == n - n // 2, again)
send(again, {'video': VIDEO})

# --- refused ---
r = call('POST', '/api/backup/assets', {'device': D, 'key': 'bad', 'resources': [{'role': 'photo', 'name': '../../escape.jpg', 'size': 10, 'sha256': '0' * 64}]})
check('a path in the name is refused', r.get('_status') == 400, r)
r = call('PUT', '/api/backup/uploads/..%2F..%2Fetc/0', raw=b'x', headers={'content-digest': 'sha-256=:' + base64.b64encode(hashlib.sha256(b'x').digest()).decode() + ':'})
check('a strange upload id is refused', r.get('_status') in (400, 404), r)
b4 = call('POST', '/api/backup/assets', {'device': D, 'key': 'E2E/L0/004', 'resources': [{'role': 'photo', 'name': 'IMG_9004.JPG', 'size': len(IMG) + 1, 'sha256': sha(IMG + b'!')}]})
up = b4['resources'][0]['upload']
r = call('PUT', f'/api/backup/uploads/{up}/0', raw=(IMG + b'!')[:65536], headers={'content-digest': 'sha-256=:' + base64.b64encode(hashlib.sha256(b'other').digest()).decode() + ':'})
check('a damaged chunk is refused (422)', r.get('_status') == 422, r)

# --- where it all went ---
for name, b in [('photo', b1), ('live pair', b2), ('video', b3)]:
    st = wait_state(b['id'], ('done', 'failed'))
    check(f'{name}: filed and catalogued', st.get('state') == 'done' and st.get('asset_id'), st)
st1 = call('GET', f"/api/backup/assets/{b1['id']}")
path1 = st1['resources'][0]['path']
check('the photo was filed into Camera/YYYY/YYYY-MM', path1.startswith('Camera/2026/2026-11/') and os.path.exists(os.path.join(LIB, path1)), path1)
check('bytes on disk are what the phone sent', sha(open(os.path.join(LIB, path1), 'rb').read()) == sha(IMG))
st2 = call('GET', f"/api/backup/assets/{b2['id']}")
p2 = [r['path'] for r in st2['resources']]
check('the Live Photo halves stay together', len({os.path.splitext(p)[0] for p in p2}) == 1, p2)
check('the inbox is empty again', not any(fs for _, _, fs in os.walk(os.path.join(LIB, 'Camera Uploads'))))
check('only the unfinished upload is still staged', len(os.listdir(os.path.join(LIB, '.photos-incoming'))) == 1, os.listdir(os.path.join(LIB, '.photos-incoming')))
asset = call('GET', f"/api/asset/{st1['asset_id']}")
check('Info knows where it came from', (asset.get('backup') or {}).get('device') == 'Test iPhone', asset.get('backup'))
check('a favorite on the phone is a favorite in Photos', asset.get('favorite') is True)

# --- free up space: only what the library holds now ---
f = lambda b, role='photo': {'role': role, 'size': len(b), 'sha256': sha(b)}
v = call('POST', '/api/backup/verify', {'device': D, 'items': [
    {'key': 'E2E/L0/001', 'files': [f(IMG)]},
    {'key': 'E2E/L0/002', 'files': [f(LIVE_PHOTO), f(LIVE_VIDEO, 'live_video')]},
    {'key': 'E2E/L0/004', 'files': [f(IMG + b'!')]}]})
check('verify: a catalogued photo and a whole Live pair are held, an unfinished one is not',
      [r['held'] for r in v.get('results', [])] == [[True], [True, True], [False]], v)
trash = call('POST', '/api/assets/trash', {'ids': [st1['asset_id']]})
v = call('POST', '/api/backup/verify', {'device': D, 'items': [{'key': 'E2E/L0/001', 'files': [f(IMG)]}]})
check('verify: trashed in Photos is not held (check still says have)', v['results'][0]['held'] == [False], v)
call('POST', '/api/ops/undo', {'batch': trash.get('batch')})

# --- a second run sends nothing ---
c = call('POST', '/api/backup/check', {'device': D, 'items': [{'key': 'E2E/L0/001'}, {'key': 'x', 'sha256': sha(VIDEO)}]})
check('second run: everything is "have"', all(x['state'] == 'have' for x in c['results']), c)
r = call('POST', '/api/backup/assets', {'device': D, 'key': 'new-key', 'resources': [{'role': 'photo', 'name': 'IMG_9001.JPG', 'size': len(IMG), 'sha256': sha(IMG)}]})
check('a manifest of known bytes needs nothing', r.get('state') == 'have', r)

# --- the web's view ---
rep = call('POST', f'/api/backup/devices/{D}/report', {'state': 'idle', 'pending': 0, 'pending_bytes': 0, 'issues': 0})
save('backup_report.json', rep)
check('report answers paused', rep == {'paused': False}, rep)
ov = call('GET', '/api/backup')
save('backup.json', ov)
check('overview counts the device', ov['devices'][0]['backed_up'] == 3, ov['devices'][0])
check('pause from the web', call('PATCH', f'/api/backup/devices/{D}', {'paused': True})['paused'] is True)
r = call('POST', '/api/backup/assets', {'device': D, 'key': 'paused', 'resources': [{'role': 'photo', 'name': 'A.JPG', 'size': 10, 'sha256': 'a' * 64}]})
check('a paused device is refused (423)', r.get('_status') == 423, r)
check('forget the device', call('DELETE', f'/api/backup/devices/{D}').get('ok'))
check('its photos stay', os.path.exists(os.path.join(LIB, path1)))

# --- people (behind the gateway): each backs up into their own library, never anyone else's ---
if GATEWAY:
    def signin(sub, usr, scope):
        return subprocess.run(['node', SIGNIN, BASE, '--sub', sub, '--usr', usr, '--scope', scope], check=True, capture_output=True, text=True).stdout.strip()
    COOKIE = signin('u_saratest23', 'sara', 'library shared')
    d = call('POST', '/api/backup/devices', {'install_id': 'e2e-sara-0001', 'name': "Sara's iPhone", 'model': 'iPhone17,3'})
    check("Sara's phone registers in her library", d.get('folder') == "Camera Uploads/Sara's iPhone", d)
    check("Sara's library does not list the owner's phones", [x['name'] for x in call('GET', '/api/backup')['devices']] == ["Sara's iPhone"])
    SARA = photo('IMG_7001.JPG', date='2026:11:29 18:00:00')
    b = call('POST', '/api/backup/assets', {'device': d['id'], 'key': 'SARA/L0/001', 'resources': [{'role': 'photo', 'name': 'IMG_7001.JPG', 'size': len(SARA), 'sha256': sha(SARA)}]})
    send(b, {'photo': SARA})
    st = wait_state(b['id'], ('placed', 'filed', 'done', 'failed'))
    check("Sara's photo is safe", st.get('state') in ('placed', 'filed', 'done'), st)
    found = [os.path.join(dp, f) for dp, _, fs in os.walk(os.path.join(USERS, 'sara', 'Photos')) for f in fs if f.startswith('IMG_7001')]
    check("it is in Sara's own library", len(found) == 1 and sha(open(found[0], 'rb').read()) == sha(SARA), found)
    check("and nowhere in the owner's", not any(f.startswith('IMG_7001') for _, _, fs in os.walk(LIB) for f in fs))
    COOKIE = signin('u_kidtest234', 'kid', 'shared')
    check('someone without a library of their own gets 403', call('GET', '/api/backup').get('_status') == 403)
    check('and cannot send a photo', call('POST', '/api/backup/check', {'device': 1, 'items': []}).get('_status') == 403)

shutil.rmtree(tmp, ignore_errors=True)
print(f'\n{"ALL PASSED" if fails == 0 else f"{fails} FAILED"}')
sys.exit(1 if fails else 0)
