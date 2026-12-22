"""Draws Lockin's pixel-art pets: a sprite sheet (PNG) per pet, the accessories and pets.json.

Run from the repo root: python3 tools/gen_pets.py   (needs Pillow, writes app/src/lib/assets/pets/)

Every pet uses the same grid, so the app needs no code per pet: one row per
animation, one column per frame, every frame FW x FH pixels, facing right.
A new pet: a head in HEADS and a palette in P, then its line in shop.json.
"""
import json, math, os, sys
from PIL import Image

FW, FH, COLS = 40, 32, 6
GROUND = 29                       # the row the feet stand on; the outline and one empty row sit below it
ANIMS = {                         # name: (row, frames, milliseconds per frame)
    "idle": (0, 6, 220), "walk": (1, 4, 140), "run": (2, 6, 80),
    "sit": (3, 6, 260), "sleep": (4, 4, 520), "happy": (5, 6, 110)}

def rgb(h): return tuple(int(h[i:i+2], 16) for i in (1, 3, 5))
def mix(a, b, t): return tuple(round(x + (y - x) * t) for x, y in zip(a, b))

class Frame:
    def __init__(s, pal): s.px = {}; s.pal = pal
    def col(s, k): return s.pal[k] if isinstance(k, str) else k
    def dot(s, x, y, k): s.px[(round(x), round(y))] = s.col(k)
    def layer(s, part, edge=True):
        """Puts a part on top; where it covers something, a darker edge keeps them apart."""
        if edge:
            for (x, y) in part:
                for n in ((x-1, y), (x+1, y), (x, y+1), (x, y-1)):
                    if n not in part and n in s.px: s.px[n] = mix(s.px[n], s.pal['o'], .55)
        s.px.update(part)
    def art(s, rows, x, y, flip=False, eyes='open'):
        out = {}
        for j, r in enumerate(rows):
            for i, ch in enumerate(r):
                if ch in '. ': continue
                c = ch
                if ch in 'ew' and eyes != 'open':
                    below = j+1 < len(rows) and rows[j+1][i] in 'ew'
                    c = 'E' if below else 'e'       # E: the fur around the eye
                    if eyes == 'happy' and any('w' in q for q in rows): c = 'e' if below and j and rows[j-1][i] in 'ew' else 'E'
                    if c == 'E': c = s.pal.get('eyefur', 'a')
                out[(x + (len(r)-1-i if flip else i), y + j)] = s.pal['shut'] if c == 'e' and eyes != 'open' else s.col(c)
        return out
    def ell(s, cx, cy, rx, ry, k, belly=None, shade=None):
        out = {}
        for y in range(int(cy-ry)-1, int(cy+ry)+2):
            for x in range(int(cx-rx)-1, int(cx+rx)+2):
                d = (abs((x-cx)/rx))**2.4 + (abs((y-cy)/ry))**2.4
                if d <= 1:
                    v = (y-cy)/ry
                    c = k
                    if shade and v > .45: c = shade
                    if belly and v > .3: c = belly
                    out[(x, y)] = s.col(c)
        return out
    def tube(s, pts, rad, cols):
        """A thick line through pts; rad and cols run from the first point to the last."""
        out = {}; n = 40
        for i in range(n+1):
            t = i/n; f = t*(len(pts)-1); a = min(int(f), len(pts)-2); u = f-a
            x = pts[a][0]+(pts[a+1][0]-pts[a][0])*u; y = pts[a][1]+(pts[a+1][1]-pts[a][1])*u
            r = rad[0]+(rad[1]-rad[0])*t if len(rad) == 2 else rad[min(int(t*len(rad)), len(rad)-1)]
            c = s.col(cols[min(int(t*len(cols)), len(cols)-1)])
            for yy in range(int(y-r)-1, int(y+r)+2):
                for xx in range(int(x-r)-1, int(x+r)+2):
                    if (xx-x)**2+(yy-y)**2 <= r*r+.3: out[(xx, yy)] = c
        return out
    def leg(s, x, top, foot, dx, w, k, paw):
        """A leg from the body (x, top) to its foot, dx forward or back."""
        out = {}; h = max(1, foot-top)
        for i in range(h+1):
            cx = x + dx*i/h
            for q in range(w): out[(round(cx)+q, top+i)] = s.col(k)
        for q in range(w + (1 if w > 2 else 0)): out[(round(x+dx)+q, foot)] = s.col(paw)
        return out
    def image(s):
        im = Image.new('RGBA', (FW, FH)); o = s.pal['o']
        s.px = {(x+1, y): c for (x, y), c in s.px.items()}      # one empty column on the left
        for (x, y) in list(s.px):
            for n in ((x-1, y), (x+1, y), (x, y-1), (x, y+1)):
                if n not in s.px and 0 <= n[0] < FW and 0 <= n[1] < FH: im.putpixel(n, o+(255,))
        for (x, y), c in s.px.items():
            if 0 <= x < FW and 0 <= y < FH: im.putpixel((x, y), c+(255,))
            elif not s.pal.get('_quiet'): print('  clipped', s.pal['_name'], x, y, file=sys.stderr); s.pal['_quiet'] = 1
        return im

# ------------------------------------------------------------------ heads (facing right)
# a fur  b darker fur  c light fur  d marking  e eye  w glint  n nose  p pink  g extra
HEADS = {
'cat': """
.a.........a..
.aa.......aa..
.apa.....apa..
.apaaaaaaapa..
.aaaadadaaaaa.
aaaaadadaaaaaa
aaaaaaaaaaaaaa
aaawe.aaaawe.a
aaaee.aaaaee.a
aabaaccncccaba
.aaacccccccaa.
..aaaccccaaa..""",
'shiba': """
..a........a..
.aaa......aaa.
.apaa....aapa.
.apaaaaaaaapa.
aaaaaaaaaaaaaa
aaaccaaaaaccaa
aaaaaaaaaaaaaa
aaaweaaaaaweaa
aacee.cccceeca
accccccnnccccc
.ccccccncccccc
..cccccpccccc.""",
'corgi': """
.a..........a.
.aa........aa.
.apa......apa.
.appa....appa.
.aaaaaccaaaaa.
aaaaaaccaaaaaa
aaaaaaccaaaaaa
aaaweaccaaweaa
aaaeecccaaeeaa
acccccnnnccccc
.ccccccncccccc
...cccpppccc..""",
'otter': """
....aaaaaa....
bbaaaaaaaaaabb
bbaaaaaaaaaabb
.aaaaaaaaaaaa.
aaaaaaaaaaaaaa
aaaweaaaaaweaa
aaaeeaannaeeaa
accccccnnccccc
cocccccocccocc
.ccccccccccccc
...ccccccccc..""",
'redpanda': """
.cc........cc.
ccac......cacc
ccaacaaaacaacc
.caaaaaaaaaac.
.aaaaaaaaaaaa.
aaaccaaaaaccaa
aaaccaaaaaccaa
caaweaaaaaweac
caaeedcccaeeac
ccddccnnccddcc
.cddccccccddc.
..ddcccccccd..""",
'fox': """
.d..........d.
.dd........dd.
.dpa......apd.
.apaa....aapa.
.aaaaaaaaaaaa.
aaaaaaaaaaaaaa
aaaaaaaaaaaaaa
aaaweaaaaaweaa
ccaeeaaaaaeeac
ccccaaaaaacccc
.ccccccnnccccc
...ccccnnccc..""",
'raccoon': """
..a........a..
.aca......aca.
.accaaaaaacca.
.aaaaaddaaaaa.
aaaaaaddaaaaaa
aaccccddccccaa
acddddccddddca
addweddcddwedd
addeeddcddeedd
.cddcccnncccd.
..ccccnnncccc.
....ccccccc...""",
'rabbit': """
...aa....aa...
...apa..apa...
...apa..apa...
...apa..apa...
...apa..apa...
...aaa..aaa...
..aaaaaaaaaa..
.aaaaaaaaaaaa.
aaaaaaaaaaaaaa
aaaweaaaaaweaa
aaaeeaapaaeeaa
apaaccccccccpa
.aaacccccccaa.
...aaccccaa...""",
'capybara': """
..bb.......bb..
..bbaaaaaaabb..
.aaaaaaaaaaaa..
.aaaaaaaaaaaaa.
aaaaaaaaaaaaaaa
aaaweaaaaaweaaa
aaaeeaaaaaeeaaa
aaaabbbbbbbbaaa
aaabbbnbbnbbbaa
.aabbbbbbbbbbba
.aaabbbbbbbbba.
...aabbbbbbba..""",
'hedgehog': """
.d.d.d.d.d....
ddddddddddd.d.
dddddddddddddd
dddddddcccdddd
gddddcccccccdd
gadcccccccccca
aaccweccccwecc
.acceecccceec.
.ccccccccccccn
.cpcccccccccpn
..ccccccccccc.""",
}
HEADS = {k: v.strip('\n').split('\n') for k, v in HEADS.items()}
for k, rows in HEADS.items():          # eyes are 2 x 2; a dot beside an eye is fur
    HEADS[k] = [''.join('a' if ch == '.' and 0 < i < len(r)-1 and (r[i-1] in 'ew') else ch for i, ch in enumerate(r)) for r in rows]

for k, rows in HEADS.items():          # then a row taller, with the glint on top
    rows = [list(r) for r in rows]; j = next(j for j, r in enumerate(rows) if 'w' in r)
    for i, ch in enumerate(rows[j]):
        if ch in 'we': rows[j-1][i] = ch; rows[j][i] = 'e'
    HEADS[k] = [''.join(r) for r in rows]
SKULL = {k: next(j for j, r in enumerate(v) if r[len(r)//2-1] != '.' and r[len(r)//2] != '.') for k, v in HEADS.items()}

P = {   # palettes: fur, darker, light, marking, outline …  and the build of each pet
'cat':      dict(name='Cat', a='#e8964a', b='#c97530', c='#fbe3c0', d='#b9601f', p='#f2a7a0', n='#c9574f', head='cat', tail='thin'),
'cat-black':dict(name='Black cat', a='#4a4d5c', b='#363845', c='#6a6d80', d='#3d404e', p='#a9788a', n='#d08a98', e='#ffd75e', w='#fff3bf', o='#15151c', head='cat', tail='thin'),
'cat-grey': dict(name='Grey cat', a='#9aa3b3', b='#7a8394', c='#eef0f4', d='#6b7486', p='#eab0b4', n='#b8656f', head='cat', tail='thin'),
'shiba':    dict(name='Shiba', a='#e0984f', b='#bf7a37', c='#fdf0dc', d='#fdf0dc', p='#e58a86', n='#2c2024', head='shiba', tail='curl'),
'corgi':    dict(name='Corgi', a='#e6a04e', b='#c67f34', c='#fff6e8', d='#fff6e8', p='#e98a8a', n='#2c2024', head='corgi', tail='stub', leg=3, long=2),
'otter':    dict(name='Otter', a='#a8774f', b='#7d5438', c='#efd9b8', d='#7d5438', p='#d99', n='#33221f', head='otter', tail='thick', leg=3, long=3, slim=1),
'redpanda': dict(name='Red panda', a='#cf5f2e', b='#a8451f', c='#fff0dc', d='#e58a52', p='#e8a', n='#2a1a1a', legc='#74392f', head='redpanda', tail='rings', eyefur='a'),
'fox':      dict(name='Fox', a='#ee7a33', b='#cb5c1d', c='#fff3e4', d='#6d3a34', p='#6b3b36', n='#2a1a1e', legc='#6d3a34', head='fox', tail='brush'),
'raccoon':  dict(name='Raccoon', a='#8f97a6', b='#6f7787', c='#e9edf2', d='#3b3f4c', p='#c99', n='#1d1e26', w='#ffffff', e='#0d0e13', legc='#5a6070', eyefur='d', head='raccoon', tail='bands'),
'rabbit':   dict(name='Rabbit', a='#efe6dc', b='#cfc2b6', c='#ffffff', d='#cfc2b6', p='#f3aeb4', n='#e08a94', head='rabbit', tail='puff', hop=1),
'capybara': dict(name='Capybara', a='#b07b4c', b='#8b5d38', c='#c99a68', d='#8b5d38', p='#c99', n='#3a251c', head='capybara', tail='none', leg=4, long=2, big=1),
'hedgehog': dict(name='Hedgehog', a='#d9b58c', b='#b8926a', c='#f6e2c6', d='#7a5a48', g='#5f4538', p='#f0a8a0', n='#2c2024', eyefur='c', head='hedgehog', tail='none', leg=2, spikes=1),
'penguin':  dict(name='Penguin', a='#3d4a63', b='#2c364a', c='#f5f7fa', d='#f2a33c', p='#f3b0a8', n='#f2a33c', kind='bird', o='#161b27'),
'owl':      dict(name='Night owl', a='#7d6a9c', b='#5f4f7c', c='#d9cdec', d='#f0b04a', p='#c9b', n='#f0b04a', kind='bird', owl=1),
}
def palette(q, key):
    pal = {}
    for k in 'abcdgpnewo':
        d = dict(e='#1e1a22', w='#ffffff', g=q['a'])
        h = q.get(k) or d.get(k)
        if k == 'o' and not h: pal['o'] = mix(rgb(q['b']), (22, 16, 24), .72); continue
        if len(h) == 4: h = '#' + ''.join(c*2 for c in h[1:])
        pal[k] = rgb(h)
    pal['l'] = rgb(q['legc']) if q.get('legc') else pal['a']
    pal['L'] = mix(pal['l'], pal['o'], .38)
    pal['f'] = pal['l'] if q.get('legc') else (pal['c'] if q['b'] != q.get('c') else pal['a'])
    pal['shut'] = mix(pal['e'], pal['o'], .4) if q.get('e', '#1')[1] != 'f' else pal['o']; pal['eyefur'] = q.get('eyefur', 'a'); pal['_name'] = key
    return pal

def tail(f, q, bx, by, sw, up=0, lift=0):
    """The tail, from the back of the body (bx, by). sw swings it, up lifts the tip (running)."""
    t = q['tail']
    if t == 'thin':
        pts = [(bx, by), (bx-3, by-1), (bx-5, by-4+up), (bx-5+sw, by-8+up*2), (bx-3+sw*1.6, by-10+up*2.4)]
        return f.tube(pts, [1.2, 1.0], ['a', 'a', 'd', 'a', 'd', 'a', 'd'])
    if t == 'curl':
        pts = [(bx+1, by), (bx-2, by-3), (bx-1, by-7+sw*.4), (bx+3, by-6+sw*.4), (bx+2, by-4)]
        return f.tube(pts, [1.8, 1.3], ['a', 'a', 'a', 'c', 'c'])
    if t == 'stub': return f.tube([(bx+1, by), (bx-1, by-1+sw*.7)], [1.7, 1.4], ['a', 'c'])
    if t == 'thick':
        return f.tube([(bx+2, by+1), (bx-3, by+2+up*.3), (bx-5, by+4-up-abs(sw)*.8)], [2.6, .9], ['a', 'a', 'b'])
    if t in ('rings', 'bands', 'brush'):
        c = dict(rings=['a', 'd', 'a', 'd', 'a', 'd', 'b'], bands=['a', 'd', 'a', 'd', 'a', 'd', 'd'], brush=['a', 'a', 'a', 'a', 'c', 'c'])[t]
        pts = [(bx+1, by), (bx-3, by), (bx-6, by-3+up), (bx-7+sw, by-7+up*1.8)]
        return f.tube(pts, [1.4, 2.5, 3.0, 2.9, 2.4, 1.5], c)
    if t == 'puff': return f.ell(bx-1, by-1, 2.4, 2.4, 'c')
    return {}

def spikes(f, part):
    """Turns the top of a body part into a hedgehog's spines."""
    out = {}
    for (x, y), c in part.items():
        ys = [yy for (xx, yy) in part if xx == x]
        cut = min(ys) + (max(ys)-min(ys))*.72
        out[(x, y)] = (f.col('g') if (x*2+y) % 5 == 0 else f.col('d')) if y <= cut else c
    for (x, y) in list(part):
        if (x, y-1) not in part and x % 2 == 0: out[(x, y-1)] = f.col('d')
        if (x-1, y) not in part and y % 2 == 0 and y < GROUND-4: out[(x-1, y)] = f.col('d')
    return out

def standing(q, pal, legs, bob=0, hx=0, hy=0, sw=0, up=0, eyes='open', stretch=0, air=0, tilt=0):
    """A pet on its four legs. legs: (forward shift, lift) for back-far, front-far, back-near, front-near."""
    f = Frame(pal); L = q.get('leg', 5); long = q.get('long', 0); big = q.get('big', 0); slim = q.get('slim', 0)
    ry = 4.6 - slim*.6 + big*1.1; rx = 8 + long*.8 + big*.4 + stretch*.5
    cy = GROUND - L - ry + 1 + bob - air; cx = 17 - long*.4
    top = round(cy + ry - 2)
    back, front = cx - rx + 2.4, cx + rx - 4.2
    w = 3 if big or q.get('leg') != 2 else 2
    for i, (x, k) in enumerate(((back+2, 'L'), (front+2, 'L'))):
        d, l = legs[i]; f.layer(f.leg(x, top, GROUND-l-air, d, w, k, k), False)
    f.layer(tail(f, q, cx-rx+1, cy-1, sw, up), False)
    body = f.ell(cx, cy, rx, ry, 'a', None if q.get('spikes') else 'c', None)
    if q['head'] == 'otter': pass
    if q.get('big') or q['head'] in ('rabbit',): body = f.ell(cx, cy, rx, ry, 'a', None, 'b')
    if q['head'] == 'redpanda': body = f.ell(cx, cy, rx, ry, 'a', None, 'l')
    if q['head'] == 'cat':
        for sx in (-4, -1, 2):
            for yy in range(3): 
                p = (round(cx+sx), round(cy-ry+.6)+yy)
                if p in body: body[p] = pal['d']
    if q.get('spikes'): body = spikes(f, body)
    f.layer(body)
    for i, x in enumerate((back, front)):
        d, l = legs[i+2]; f.layer(f.leg(x, top, GROUND-l-air, d, w, 'l', 'f'))
        for xx in range(round(x), round(x)+w):       # the leg grows out of the body: no edge on top
            if q['head'] != 'redpanda' and not q.get('legc'): f.px[(xx, top-1)] = pal['c'] if not (q.get('big') or q['head'] == 'rabbit') else pal['b']
    H = HEADS[q['head']]; hh = len(H)
    x0 = round(cx + rx - 6.5 + hx); y0 = round(cy + ry*.45 - hh + 1 + hy)
    f.layer(f.art(H, x0, y0, eyes=eyes))
    return f, (x0+len(H[0])//2, y0+SKULL[q['head']])

def sitting(q, pal, sw=0, bob=0, eyes='open', hx=0):
    f = Frame(pal); big = q.get('big', 0); H = HEADS[q['head']]; hh = len(H)
    cx, h = 17, 6.6 if q.get('leg', 5) >= 4 else 5.6
    t = q['tail']
    if t in ('thin', 'rings', 'bands', 'brush', 'thick'):
        cols = dict(thin=['a', 'd', 'a', 'd'], thick=['a', 'a', 'b'], rings=['a', 'd', 'a', 'd', 'a', 'b'], bands=['a', 'd', 'a', 'd', 'a', 'd'], brush=['a', 'a', 'a', 'c'])[t]
        r = [1.2, 1.0] if t == 'thin' else [2.4, 1.0] if t == 'thick' else [1.6, 2.4, 2.7, 2.4, 1.6]
        base = GROUND - (1 if t == 'thin' else 2)
        f.layer(f.tube([(cx-3, base), (cx-8, base), (cx-11, base-1-abs(sw)*.6), (cx-12+sw*.5, base-3-abs(sw)*1.4)], r, cols), False)
    elif t != 'none': f.layer(tail(f, q, cx-5, GROUND-4, sw), False)
    chest = 'c' if not big and q['head'] not in ('redpanda', 'rabbit') else ('l' if q['head'] == 'redpanda' else 'b')
    body = f.ell(cx, GROUND-h+1+bob*.5, 6.2+big, h, 'a', None, None)
    if q.get('spikes'): body = spikes(f, body)
    f.layer(body)
    if not q.get('spikes'): f.layer(f.ell(cx-2.5, GROUND-3, 4.4, 3.4, 'a', None, 'b'))                     # haunch
    f.layer(f.leg(cx-3, GROUND-1, GROUND, 0, 4, 'l', 'f'), False)
    f.layer({**f.ell(cx+3, GROUND-h+1.5+bob*.5, 3, h-1.5, chest)}, False)
    f.layer(f.leg(cx+4, GROUND-4, GROUND, 0, 2, 'L', 'L'))
    f.layer(f.leg(cx+1, GROUND-5, GROUND, 0, 2, 'l', 'f'))
    f.px = {p: c for p, c in f.px.items() if p[1] <= GROUND}
    x0 = cx - 4 + hx; y0 = round(GROUND - h*2 + 3.6 - hh + bob)
    f.layer(f.art(H, x0, y0, eyes=eyes))
    return f, (x0+len(H[0])//2, y0+SKULL[q['head']])

def sleeping(q, pal, br=0):
    f = Frame(pal); H = HEADS[q['head']]; big = q.get('big', 0)
    ears = 6 if q['head'] == 'rabbit' else 0
    cx, ry = 15, 5 + br*.55 + big
    body = f.ell(cx, GROUND-ry+.6, 10+big*.6, ry, 'a', None, 'b')
    if q['head'] == 'cat':
        for sx in (-5, -2, 1):
            for yy in range(3):
                p = (cx+sx, round(GROUND-ry*2+1.4)+yy)
                if p in body: body[p] = pal['d']
    if q.get('spikes'): body = spikes(f, body)
    f.layer(body)
    head = f.art(H, 17, GROUND-len(H)+1+(1 if br else 0)*0, eyes='shut')
    f.layer(head)
    t = q['tail']
    if t in ('thin', 'rings', 'bands', 'brush', 'thick'):
        cols = dict(thin=['a', 'd', 'a', 'd', 'a'], thick=['a', 'a', 'b'], rings=['a', 'd', 'a', 'd', 'a', 'b'], bands=['a', 'd', 'a', 'd', 'a', 'd'], brush=['a', 'a', 'a', 'c', 'c'])[t]
        r = [1.3, 1.1] if t == 'thin' else [2.2, 1.2] if t == 'thick' else [1.8, 2.4, 2.5, 2.2, 1.5]
        f.layer(f.tube([(6, GROUND-3), (9, GROUND-1.4), (14, GROUND-1.2), (19, GROUND-1.4)], r, cols))
    elif t == 'curl': f.layer(f.tube([(5, GROUND-6), (6, GROUND-2.5), (10, GROUND-1.6), (14, GROUND-2)], [2.0, 1.7], ['a', 'a', 'c', 'c']))
    elif t == 'puff': f.layer(f.ell(5, GROUND-4, 2.4, 2.4, 'c'), False)
    f.px = {p: c for p, c in f.px.items() if p[1] <= GROUND}
    return f, (17+len(H[0])//2, GROUND-len(H)+1+SKULL[q['head']])

# ------------------------------------------------------------------ birds
def bird(q, pal, bob=0, lean=0, feet=((0, 0), (0, 0)), wing=0, eyes='open', squash=0, air=0):
    f = Frame(pal); cx = 19; own = q.get('owl')
    rx, ry = 7.6+squash*.6, 10.4-squash*1.3
    cy = GROUND-1-ry+bob-air
    for i, x in enumerate((cx-4, cx+1)):
        d, l = feet[i]
        for p in range(4): f.dot(x+d+p, GROUND-l-air, 'd')
        f.dot(x+d+1, GROUND-1-l-air, 'd'); f.dot(x+d+2, GROUND-1-l-air, 'd')
    if not own: f.layer(f.tube([(cx-5, cy+ry-2), (cx-8, cy+ry-.6)], [1.4, .8], ['b']), False)
    body = {}
    for (x, y), c in f.ell(cx, cy, rx, ry, 'a').items(): body[(x + round(lean*(cy+ry-y)/ry/2), y)] = c
    f.layer(body, False)
    lx = lambda y: round(lean*(cy+ry-y)/ry/2)
    for (x, y), c in f.ell(cx+1.5, cy+4.2, 5.2, 5.6, 'c').items():
        if (x+lx(y), y) in body: f.px[(x+lx(y), y)] = c
    if own:
        for (x, y) in ((-1, 3), (2, 3), (4, 3), (0, 5), (3, 5), (-1, 7), (2, 7), (4, 7)): f.dot(cx+x+lx(cy+y), cy+y, 'b')
        for x in (-6, 7):
            for j in range(3): f.dot(cx+x+(0 if x < 0 else -0)+lx(cy-ry)+(1 if x < 0 else -1)*(2-j)*0, cy-ry+j-1, 'b')
            f.dot(cx+x+(1 if x < 0 else -1)+lx(cy-ry), cy-ry+1, 'b'); f.dot(cx+x+(1 if x < 0 else -1)+lx(cy-ry), cy-ry, 'b')
    fy = round(cy-ry*.42); fx = cx+1+lx(fy)
    for side in (-3, 4):                                       # face
        for (x, y), c in f.ell(fx+side-.5, fy+.5, 3.4, 3.2, 'c').items():
            if (x, y) in body or own: f.px[(x, y)] = c
    for side in (-4, 3):
        E = f.art(['ee', 'ee', 'ee'], fx+side, fy-1, eyes=eyes) if not own or eyes != 'open' else f.art(['.ee.', 'ewee', 'eeee', '.ee.'], fx+side-1, fy-1)
        E = {p: (pal['c'] if c == pal['a'] else c) for p, c in E.items()}
        f.px.update(E)
    for p in ((0, 2), (1, 2), (2, 2)) if not own else ((0, 2), (1, 2)): f.dot(fx-1+p[0], fy+p[1], 'n')
    f.dot(fx if not own else fx, fy+3, 'd')
    if not own: f.dot(fx-5, fy+3, 'p'); f.dot(fx+5, fy+3, 'p')
    wy = cy+.5
    a = [(cx-6+lx(wy), wy-1), (cx-7.5-wing*1.1+lx(wy), wy+5-wing*2.6)]
    f.layer(f.tube(a, [2.1, 1.5], ['b']))
    b = [(cx+7+lx(wy), wy), (cx+8+wing*1.0+lx(wy), wy+5-wing*2.4)]
    f.layer(f.tube(b, [1.3, 1.2], ['b']))
    return f, (cx+lx(cy-ry), math.ceil(cy-ry))

def frames(q, pal):
    A = {}
    if q.get('kind') == 'bird':
        A['idle'] = [bird(q, pal, 0), bird(q, pal, 0, squash=.4), bird(q, pal, 0, squash=.4, eyes='shut'), bird(q, pal, 0), bird(q, pal, 0, wing=.8), bird(q, pal, 0)]
        A['walk'] = [bird(q, pal, 0, 2, ((0, 0), (1, 2))), bird(q, pal, 0, 0), bird(q, pal, 0, -2, ((1, 2), (0, 0))), bird(q, pal, 0, 0)]
        if q.get('owl'):
            w = [2.6, 1.6, 0, -.4, .8, 2.0]; h = [2, 3, 4, 4, 3, 2]
            A['run'] = [bird(q, pal, 0, 2, ((-1, 0), (-1, 0)), wing=w[i], air=h[i]) for i in range(6)]
        else:
            A['run'] = [bird(q, pal, 0, 3+(i % 3 == 1), ((-2+2*(i//3 == 0), 2*(i in (1, 2))), (1-2*(i//3 == 0), 2*(i in (4, 5)))), wing=1.2+.8*(i % 2), air=int(i in (1, 4))) for i in range(6)]
        A['sit'] = [bird(q, pal, 0, squash=2, eyes='shut' if i == 3 else 'open', wing=.5*(i == 5)) for i in range(6)]
        A['sleep'] = [bird(q, pal, 0, squash=2.4+.6*(i in (1, 2)), eyes='shut') for i in range(4)]
        A['happy'] = [bird(q, pal, 0, squash=[2, 0, 0, 0, 0, 1.6][i], air=[0, 2, 4, 4, 2, 0][i] - (1 if q.get('owl') and i in (2, 3) else 0), wing=[0, 1.6, 2.4, 2.6, 1.6, 0][i], eyes='happy') for i in range(6)]
        return A
    S = lambda legs, **k: standing(q, pal, legs, **k)
    z = [(0, 0)]*4
    if q['head'] == 'rabbit': maxair = 1
    A['idle'] = [S(z, sw=0), S(z, sw=1, hy=1), S(z, sw=1.6, hy=1), S(z, sw=1, hy=1, eyes='shut'), S(z, sw=0), S(z, sw=-1)]
    st = 2 if q.get('leg', 5) > 2 else 1
    A['walk'] = [
        S([(-st, 0), (st, 0), (st, 0), (-st, 0)], sw=1), S([(0, 1), (0, 0), (0, 0), (0, 1)], sw=0, hy=0, bob=0),
        S([(st, 0), (-st, 0), (-st, 0), (st, 0)], sw=-1), S([(0, 0), (0, 1), (0, 1), (0, 0)], sw=0)]
    k = min(1, q.get('leg', 5)/4.5); g = lambda v: round(v*k*1.0, 1); big = q.get('big', 0)
    air = 0 if big else 1
    # gallop: reach, land, gather, push, stretch, float
    A['run'] = [
        S([(g(-4), 1), (g(4), 1), (g(-5), 0), (g(5), 1)], up=3, stretch=2, air=air, hx=1),
        S([(g(-3), 1), (g(2), 0), (g(-4), 1), (g(3), 0)], up=2.4, stretch=1, hy=1, hx=1),
        S([(g(1), 1), (g(-2), 0), (g(2), 1), (g(-1), 0)], up=1.4, hy=1),
        S([(g(3), 0), (g(-3), 1), (g(4), 0), (g(-4), 1)], up=.8, stretch=-1, air=0, hy=0),
        S([(g(1), 0), (g(-1), 1), (g(2), 0), (g(0), 2)], up=1.4, bob=-1*air),
        S([(g(-3), 0), (g(3), 2), (g(-4), 0), (g(4), 2)], up=2.4, stretch=1, bob=-1*air, hx=1)]
    A['sit'] = [sitting(q, pal, 0), sitting(q, pal, 1), sitting(q, pal, 2), sitting(q, pal, 1, eyes='shut'), sitting(q, pal, 0, bob=1), sitting(q, pal, 0, bob=1)]
    A['sleep'] = [sleeping(q, pal, 0), sleeping(q, pal, 1), sleeping(q, pal, 1), sleeping(q, pal, 0)]
    room = 1 if q['head'] == 'rabbit' else 4
    hop = [0, min(2, room), min(4, room), min(4, room), min(2, room), 0]
    A['happy'] = [S([(-1 if h else 0, 0), (1 if h else 0, 0), (-1 if h else 0, 0), (2 if h else 0, 1 if h else 0)], air=h, sw=[0, 1, 2, 2, 1, 0][i], hy=0 if h else 1, eyes='happy') for i, h in enumerate(hop)]
    return A

out = sys.argv[1] if len(sys.argv) > 1 else 'app/src/lib/assets/pets'
os.makedirs(out, exist_ok=True)
meta = {"frame": [FW, FH], "ground": GROUND+2, "columns": COLS, "animations": {k: {"row": r, "frames": n, "ms": ms} for k, (r, n, ms) in ANIMS.items()}, "pets": {}}
sheets = {}
for key, q in P.items():
    pal = palette(q, key); sheet = Image.new('RGBA', (FW*COLS, FH*len(ANIMS))); heads = {}
    for an, fr in frames(q, pal).items():
        r, n, _ = ANIMS[an]; assert len(fr) == n, (key, an, len(fr)); heads[an] = []
        for i, (f, h) in enumerate(fr): sheet.paste(f.image(), (i*FW, r*FH)); heads[an].append([h[0]+1, h[1]])
    sheet.save(f'{out}/{key}.png'); sheets[key] = sheet
    meta["pets"][key] = {"name": q['name'], "sheet": key + ".png", "head": heads}
# ------------------------------------------------------------------ accessories
# drawn once; pets.json says where the head is in every frame ("x": centre, "y": top row on the skull)
HATS = {
 'beanie':  dict(name='Beanie', x=6, y=5, rows=['.....ww.....', '.....ww.....', '...rrrrrr...', '..rrRrrRrr..', '.rrrRrrRrrr.', '.wwwwwwwwww.'], pal=dict(r='#d2564f', R='#ab3d3b', w='#f3ece2')),
 'party':   dict(name='Party hat', x=4, y=6, rows=['...yy...', '...yy...', '...bb...', '..bbyb..', '..ybbb..', '.bbbybb.', '.ybbbby.'], pal=dict(y='#ffd45e', b='#4f8fe0')),
 'crown':   dict(name='Crown', x=5, y=4, rows=['.y..yy..y.', '.yy.yy.yy.', '.yyyyyyyy.', '.yryybbyr.', '.YYYYYYYY.'], pal=dict(y='#ffd45e', Y='#d99e2b', r='#e0564f', b='#4f8fe0')),
 'scarf':   dict(name='Scarf', x=5, y=-9, rows=['rrrrrrrrrr', 'rRrrRrrRrr', '..rRr.....', '..rrr.....', '..wRw.....'], pal=dict(r='#4f9f86', R='#3a7a67', w='#e9f3ee')),
 'helmet':  dict(name='Astronaut helmet', x=10, y=4, glass=1),
}
meta["accessories"] = {}
for key, h in HATS.items():
    if h.get('glass'):
        im = Image.new('RGBA', (20, 19)); 
        for y in range(19):
            for x in range(20):
                d = ((x-9.5)/9.8)**2 + ((y-9)/9.3)**2
                if d <= 1: im.putpixel((x, y), (214, 224, 238, 255) if d > .8 else (160, 200, 255, 46))
        for x, y in ((4, 5), (4, 6), (5, 4), (5, 5), (6, 3), (4, 7)): im.putpixel((x, y), (255, 255, 255, 210))
        for x in range(4, 16): im.putpixel((x, 17), (138, 150, 170, 255)); im.putpixel((x, 18), (214, 224, 238, 255))
    else:
        f = {(x+1, y+1): rgb(h['pal'][c]) for y, r in enumerate(h['rows']) for x, c in enumerate(r) if c != '.'}
        im = Image.new('RGBA', (len(h['rows'][0])+2, len(h['rows'])+2))
        for (x, y) in f:
            for n in ((x-1, y), (x+1, y), (x, y-1), (x, y+1)):
                if n not in f: im.putpixel(n, (34, 24, 30, 255))
        for p, c in f.items(): im.putpixel(p, c+(255,))
        h['x'] += 1; h['y'] += 1
    im.save(f'{out}/hat-{key}.png'); meta["accessories"][key] = {"name": h['name'], "image": f"hat-{key}.png", "size": list(im.size), "anchor": [h['x'], h['y']]}
with open(f'{out}/pets.json', 'w') as file:
    json.dump(meta, file)
    file.write('\n')
