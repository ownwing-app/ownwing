import re, sys
src=open(sys.argv[1]).read()
G={gid: re.findall(r' d="([^"]*)"', body) for gid, body in re.findall(r'<g id="([^"]+)"[^>]*>(.*?)</g>', src, re.S)}
x0,y0,x1,y1=282.4,302.23,983.41,768.66
s=84/(x1-x0); tx=60-(x0+x1)/2*s; ty=60-(y0+y1)/2*s
def pts(d):
    t=re.findall(r'[MLCZ]|-?\d*\.?\d+', d); out=[]; i=0; last=None
    while i<len(t):
        if t[i] in 'MLCZ': c=t[i]; i+=1
        else: c='L' if last=='M' else last   # an implicit repeat of the last command
        last=c
        n={'M':2,'L':2,'C':6,'Z':0}[c]
        v=[float(x) for x in t[i:i+n]]; i+=n
        v=[(round(v[j]*s+tx,3) if j%2==0 else round(v[j]*s+ty,3)) for j in range(n)]
        out.append((c,v))
    return out
def swift(d):
    f=lambda a,b: f"pt({a:g}, {b:g})"; L=[]
    for c,v in pts(d):
        if c=='M': L.append(f"p.move(to: {f(*v)})")
        elif c=='L': L.append(f"p.addLine(to: {f(*v)})")
        elif c=='C': L.append(f"p.addCurve(to: {f(v[4],v[5])}, control1: {f(v[0],v[1])}, control2: {f(v[2],v[3])})")
        else: L.append("p.closeSubpath()")
    return "\n        ".join(L)
def svgd(d):
    return " ".join(c+" ".join(f"{x:g}" for x in v) for c,v in pts(d))
mode=sys.argv[2]
if mode=="swift":
    for name,g in (("cloud","cloud-and-folder"),("wing","wing")):
        body="\n        ".join(swift(d) for d in G[g])
        print(f"    nonisolated static func {name}(_ k: CGFloat) -> Path {{\n        let pt = {{ (x: CGFloat, y: CGFloat) in CGPoint(x: x * k, y: y * k) }}\n        var p = Path()\n        {body}\n        return p\n    }}\n")
else:
    print("const OW_CLOUD = " + repr(" ".join(svgd(d) for d in G["cloud-and-folder"])).replace("'",'"') + ";")
    print("const OW_WING = " + repr(" ".join(svgd(d) for d in G["wing"])).replace("'",'"') + ";")
