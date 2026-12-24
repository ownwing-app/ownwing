# python3 index.py <system folder> <uploads.json>: writes design-system.json, naming every uploaded picture by its content
import json,sys,hashlib,datetime
d,u=sys.argv[1:];up=json.load(open(u));A=json.load(open(d+'/assets.json'));now=datetime.datetime.utcnow().strftime('%Y-%m-%dT%H:%M:%SZ')
G={}
for a in A:
    h=hashlib.sha256(open(a['path'],'rb').read()).hexdigest();e=up[h]
    g=G.setdefault(a['g'],{'name':a['g'],'tile':{'Logos':'l','Apps':'m','Flock':'l','Scenes':'l','Icons':'s'}[a['g']],'order':[],'files':{}})
    g['order'].append(a['n']);g['files'][a['n']]={'name':a['n'],'blob':e['opaque_id'],'size':e['size_bytes'],'type':'image/svg+xml'}
json.dump({'v':3,'layout':'files','createdOnFiles':{'v':1,'at':now},'title':'OwnWing design system','namespace':'OwnWing','libraries':[],'sections':{},'groups':list(G),'assetGroups':G,'blobs':{},'docs':{'readme':'project/README.md','sections':[]},'lastChange':{'by':'Claude','at':now,'via':'Claude Code','note':'Flat paint instead of the tide, a free-standing logo and a real logo for each app'}},open(d+'/project/design-system.json','w'),indent=1)
print(len(A),'pictures named')
