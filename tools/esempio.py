"""Crea la foto di esempio: una facciata disegnata in scala e fotografata da una fotocamera
simulata, quindi con misure vere note. Uso: python3 tools/esempio.py
Facciata 12,00 x 9,00 m; finestre 1,20 x 1,50; portone 1,60 x 2,60; porta 0,90 x 2,20;
porte-finestre 1,20 x 2,30; balcone 3,20 x 1,00 m che sporge di 1,20 m; scatto da 15 m."""
import json, zipfile, cv2, numpy as np
from PIL import Image
S = 160; W, H = 2400, 1800; F = 1500.0
yaw, pitch, pos = np.radians(-19), np.radians(8), np.array([10.6, 7.4, -15.0])
cy, sy, cp, sp = np.cos(yaw), np.sin(yaw), np.cos(pitch), np.sin(pitch)
R = np.array([[1,0,0],[0,cp,sp],[0,-sp,cp]]) @ np.array([[cy,0,-sy],[0,1,0],[sy,0,cy]])
def shot(x, y, z=0.0):
    v = R @ (np.array([x, y, z]) - pos); return [W/2 + F*v[0]/v[2], H/2 + F*v[1]/v[2]]
def warp(img, x0, y0, z):
    h, w = img.shape[:2]
    a = np.float32([[0,0],[w,0],[w,h],[0,h]])
    b = np.float32([shot(x0+p[0]/S, y0+p[1]/S, z) for p in a])
    return cv2.warpPerspective(img, cv2.getPerspectiveTransform(a, b), (W, H), flags=cv2.INTER_AREA)
rng = np.random.default_rng(4)
def paste(dst, src):
    a = src[..., 3:].astype(np.float32)/255; dst[:] = (dst*(1-a) + src[..., :3]*a).astype(np.uint8)
def layer(w, h): return np.zeros((int(h*S), int(w*S), 4), np.uint8)
def box(l, x, y, w, h, c): cv2.rectangle(l, (int(x*S), int(y*S)), (int((x+w)*S)-1, int((y+h)*S)-1), (*c, 255), -1)
def grain(l, x, y, w, h, n, blur=0):
    s = l[int(y*S):int((y+h)*S), int(x*S):int((x+w)*S), :3]
    g = rng.normal(0, n, s.shape[:2]).astype(np.float32)
    if blur: g = cv2.GaussianBlur(g, (0,0), blur)*blur*2
    s[:] = np.clip(s + g[..., None], 0, 255).astype(np.uint8)
# cielo
t = np.linspace(0, 1, H)[:, None, None]
photo = np.broadcast_to((np.array([112,160,214])*(1-t) + np.array([226,234,240])*t), (H, W, 3)).astype(np.uint8).copy()
# strada e marciapiede (piano orizzontale y=9)
g = np.zeros((40*S//4, 40*S//4, 4), np.uint8); q = S//4
g[:] = (92,94,98,255); g[-3*q:] = (170,166,158,255)
g[..., :3] = np.clip(g[..., :3] + rng.normal(0, 7, g.shape[:2])[..., None], 0, 255)
for i in range(0, g.shape[1], 2*q): g[-3*q:, i:i+2] = (140,136,130,255)
a = np.float32([[0,g.shape[0]-9*q],[g.shape[1],g.shape[0]-9*q],[g.shape[1],g.shape[0]],[0,g.shape[0]]])
b = np.float32([shot(x, 9.0, z) for x, z in ((-20,-9),(20,-9),(20,0),(-20,0))])
ground = cv2.warpPerspective(g, cv2.getPerspectiveTransform(a, b), (W, H), flags=cv2.INTER_AREA)
ground[:1150] = 0  # sopra l'orizzonte
paste(photo, ground)
# edifici vicini e facciata
X, Y = 9.0, 1.2
l = layer(30, 10.2)
box(l, 0, 2.6, 9, 7.6, (196,188,176)); grain(l, 0, 2.6, 9, 7.6, 4)
box(l, 21, 1.9, 9, 8.3, (178,120,96)); grain(l, 21, 1.9, 9, 8.3, 5)
for x in (1.4, 4.0, 6.6, 22.6, 25.2, 27.8):
    for y in (3.9, 7.0): box(l, x, y, 1.1, 1.5, (72,84,92))
box(l, X, Y, 12, 9, (232,205,160)); grain(l, X, Y, 12, 9, 3); grain(l, X, Y, 12, 9, 3, 9)
box(l, X, Y+8.1, 12, .9, (150,142,132)); grain(l, X, Y+8.1, 12, .9, 6)
box(l, X, Y+3.05, 12, .14, (246,232,206)); box(l, X, Y+6.05, 12, .14, (246,232,206))
def window(x, y, w, h, glass=(58,74,88), frame=(248,246,240)):
    for m, c in ((.12,(250,240,220)),(0,(60,48,40)),(-.035,frame)): box(l, X+x-m, Y+y-m, w+2*m, h+2*m, c)
    n = 2; gw = (w-.035*2-.07*(n+1))/n
    for i in range(n): box(l, X+x+.035+.07+i*(gw+.07), Y+y+.105, gw, h-.21, glass)
WIN = [(1.0,.9),(3.4,.9),(7.4,.9),(9.8,.9),(1.0,3.9),(9.8,3.9),(1.0,6.4)]
for x, y in WIN: window(x, y, 1.2, 1.5); box(l, X+x-.15, Y+y+1.5, 1.5, .08, (214,206,194))
window(4.6, 3.45, 1.2, 2.3); window(6.6, 3.45, 1.2, 2.3)
box(l, X+4.6-.14, Y+6.4-.14, 1.88, 2.74, (206,196,180)); box(l, X+4.6, Y+6.4, 1.6, 2.6, (54,34,24))
for i in range(2):
    box(l, X+4.65+i*.76, Y+6.45, .74, 2.55, (112,68,42))
    for yy, hh in ((6.6,.9),(7.65,1.1)): box(l, X+4.77+i*.76, Y+yy, .5, hh, (90,52,32))
box(l, X+9.9, Y+6.8, .9, 2.2, (40,62,58)); box(l, X+9.94, Y+6.84, .82, 2.16, (62,104,96))
paste(photo, warp(l, -X, -Y, 0.0))
c = layer(12.8, .3); box(c, 0, 0, 12.8, .3, (150,98,72)); paste(photo, warp(c, -.4, -.14, -.4))   # gronda
s = layer(3.2, 1.35); s[:] = (0,0,0,70); paste(photo, warp(cv2.GaussianBlur(s,(0,0),6), 4.45, 5.95, 0.0))  # ombra
# balcone: soletta a z=-1.2 e parapetto
u = np.zeros((200, 512, 4), np.uint8); u[:] = (150,142,130,255)
b = np.float32([shot(x, 5.95, z) for x, z in ((4.6,-1.2),(7.8,-1.2),(7.8,0),(4.6,0))])
paste(photo, cv2.warpPerspective(u, cv2.getPerspectiveTransform(np.float32([[0,0],[512,0],[512,200],[0,200]]), b), (W, H)))
p = layer(3.2, 1.0); box(p, 0, .8, 3.2, .2, (206,196,180)); box(p, 0, 0, 3.2, .05, (38,40,44))
for i in range(28): box(p, i*(3.2-.025)/27, 0, .025, .8, (38,40,44))
paste(photo, warp(p, 4.6, 4.95, -1.2))
img = photo.astype(np.float32)
yy, xx = np.mgrid[0:H, 0:W]; r2 = ((xx-W/2)**2+(yy-H/2)**2)/(W*W/4+H*H/4)
img *= (1-.16*r2)[..., None]; img += rng.normal(0, 2.2, img.shape)
im = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8))
ex = Image.Exif(); f35 = round(F/np.hypot(W, H)*43.2666); ex.get_ifd(0x8769)[41989] = f35
im.save("assets/esempio.jpg", quality=80, exif=ex)
rect = lambda x, y, w, h, z=0.0: [shot(x,y,z), shot(x+w,y,z), shot(x+w,y+h,z), shot(x,y+h,z)]
it = lambda k, n, *a, d=0.0: dict(kind=k, name=n, shape="rect", pts=[[round(v,2) for v in q] for q in rect(*a, -d)], depth=d)
items = [it("facade","Facciata 1",0,0,12,9)] + [it("window",f"Finestra {i+1}",x,y,1.2,1.5) for i,(x,y) in enumerate(WIN)]
items += [it("door","Porta-finestra 1",4.6,3.45,1.2,2.3), it("door","Porta-finestra 2",6.6,3.45,1.2,2.3), it("door","Portone",4.6,6.4,1.6,2.6), it("door","Porta 1",9.9,6.8,.9,2.2), it("balcony","Balcone 1",4.6,4.95,3.2,1.0,d=1.2)]
P = rect(4.6,6.4,1.6,2.6)
pr = dict(format=1, name="Facciata di esempio", photo="photo.jpg", width=W, height=H, focal35=float(f35), lens=0.0, distance=15.0, min_opening=0.0,
          plane=rect(0,0,12,9), refs=[dict(a=P[3],b=P[2],len=1.6), dict(a=P[0],b=P[3],len=2.6)], items=items)
with zipfile.ZipFile("assets/esempio.boxmisura", "w") as z:
    z.writestr("project.json", json.dumps(pr, indent=1), zipfile.ZIP_DEFLATED); z.write("assets/esempio.jpg", "photo.jpg")
