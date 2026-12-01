"""Draws the Windows installer (NSIS) images: the 164x314 sidebar and the 150x57 header.

Writes src-tauri/installer/nsis-sidebar.bmp and nsis-header.bmp, which tauri.conf.json points at.
Needs Pillow and the Inter font (the paths below are Linux defaults; edit them at the top).
Run from anywhere: python3 branding/installer/nsis-images.py
"""
import math, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
S=4
OUT=Path(__file__).resolve().parents[2]/"src-tauri"/"installer"
def oklch(L,C,h):
    a=C*math.cos(math.radians(h)); b=C*math.sin(math.radians(h))
    l_=L+0.3963377774*a+0.2158037573*b; m_=L-0.1055613458*a-0.0638541728*b; s_=L-0.0894841775*a-1.2914855480*b
    l,m,s=l_**3,m_**3,s_**3
    r=4.0767416621*l-3.3077115913*m+0.2309699292*s
    g=-1.2684380046*l+2.6097574011*m-0.3413193965*s
    bb=-0.0041960863*l-0.7034186147*m+1.7076147010*s
    f=lambda x: round(255*max(0,min(1,(1.055*x**(1/2.4)-0.055) if x>0.0031308 else 12.92*x)))
    return (f(r),f(g),f(bb))
SCREEN=oklch(0.175,0.024,205); MINOR=oklch(0.255,0.032,205); MAJOR=oklch(0.36,0.05,205)
GHOST=oklch(0.235,0.03,205)
MINOR=tuple((a+b)//2 for a,b in zip(MINOR,SCREEN))
MAJOR=oklch(0.255,0.032,205)
PH=(0xB4,0xE9,0x66); PHD=oklch(0.6,0.12,128); INK=oklch(0.93,0.012,85); FAINT=oklch(0.6,0.016,85)
BOLD="/usr/share/fonts/opentype/inter/Inter-Bold.otf"; MED="/usr/share/fonts/opentype/inter/Inter-Medium.otf"
POLYS=[[(4,8),(21,8),(45,45),(28,45)],[(88,8),(71,8),(47,45),(64,45)],[(36,55),(53,55),(29,92),(12,92)],[(72,55),(55,55),(79,92),(96,92)]]
def symbol(d,x,y,size,col):  # symbol box 0..100, art spans x4..96 y8..92
    k=size/100
    for p in POLYS: d.polygon([((x+px*k)*S,(y+py*k)*S) for px,py in p],fill=col)
def tracked(d,x,y,text,font,col,track,anchor_center=None):
    ws=[d.textlength(c,font=font) for c in text]; total=sum(ws)+track*S*(len(text)-1)
    if anchor_center is not None: x=anchor_center*S-total/2
    else: x*=S
    for c,w in zip(text,ws):
        d.text((x,y*S),c,font=font,fill=col); x+=w+track*S
    return total/S
def grid(d,W,H,step,ox,oy,majors=()):
    for gx in range(ox,W,step):
        d.rectangle([gx*S,0,gx*S+S-1,H*S],fill=MAJOR if gx in majors else MINOR)
    for gy in range(oy,H,step):
        d.rectangle([0,gy*S,W*S,gy*S+S-1],fill=MAJOR if gy in majors else MINOR)
def dotmatrix(d,x,y,text,cell,gap,on,off):
    # 3x5 digits for compactness
    F={'0':["111","101","101","101","111"],'1':["010","110","010","010","111"],'2':["111","001","111","100","111"],
       '3':["111","001","111","001","111"],'4':["101","101","111","001","001"],'5':["111","100","111","001","111"],
       '6':["111","100","111","101","111"],'7':["111","001","010","010","010"],'8':["111","101","111","101","111"],
       '9':["111","101","111","001","111"],':':["0","1","0","1","0"]}
    for ch in text:
        g=F[ch]
        for r,row in enumerate(g):
            for c,v in enumerate(row):
                px=x+c*(cell+gap); py=y+r*(cell+gap)
                d.rectangle([px*S,py*S,(px+cell)*S-1,(py+cell)*S-1],fill=on if v=='1' else off)
        x+=len(g[0])*(cell+gap)+gap+ (0 if ch==':' else 1)
    return x
def sidebar():
    W,H=164,314; im=Image.new("RGB",(W*S,H*S),SCREEN); d=ImageDraw.Draw(im)
    grid(d,W,H,20,2,7,majors=())
    # symbol
    sz=92; symbol(d,(W-sz)/2,58,sz,PH)
    f=ImageFont.truetype(BOLD,17*S)
    tracked(d,0,166,"XHAPE",f,INK,0.16*17,anchor_center=W/2)
    f2=ImageFont.truetype(MED,9*S)
    tracked(d,0,192,"TIMECODE · SHOW · VJ",f2,FAINT,1.2,anchor_center=W/2)
    # biphase-mark trace, like an LTC signal on the scope
    import random; random.seed(7)
    x0,x1,yb,amp,bit=18,146,272,8,8
    lvl=0; pts=[(x0,yb)]; x=x0
    while x<x1:
        lvl^=1; pts.append((x,yb-lvl*amp))
        if random.random()<0.5 and x+bit//2<x1:
            x+=bit//2; pts.append((x,yb-lvl*amp)); lvl^=1; pts.append((x,yb-lvl*amp)); x+=bit//2
        else: x+=bit
        pts.append((min(x,x1),yb-lvl*amp))
    for (ax,ay),(bx,by) in zip(pts,pts[1:]):
        d.rectangle([min(ax,bx)*S,min(ay,by)*S,max(ax,bx)*S+S-1,max(ay,by)*S+S-1],fill=PHD)
    return im.reduce(S)
def header():
    W,H=150,57; im=Image.new("RGB",(W*S,H*S),SCREEN); d=ImageDraw.Draw(im)
    grid(d,W,H,19,9,-2)
    sz=40; symbol(d,12,(H-sz)/2,sz,PH)
    f=ImageFont.truetype(BOLD,15*S)
    bb=d.textbbox((0,0),"X",font=f)
    capH=(bb[3]-bb[1])/S
    tracked(d,62,(H-capH)/2-bb[1]/S,"XHAPE",f,INK,0.16*15)
    return im.reduce(S)
sb=sidebar(); hd=header()
OUT.mkdir(parents=True,exist_ok=True)
sb.save(OUT/"nsis-sidebar.bmp"); hd.save(OUT/"nsis-header.bmp")
