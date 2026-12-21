"""Offline conversion of pinned Rocketbox archives. Never downloads at runtime."""
import argparse
from copy import deepcopy
import ctypes
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

import numpy as np

from tools.canonicalize import import_rocketbox, retarget_to_canonical_v1, rocketbox_profile
from tools.canonicalize.import_rocketbox import expand, metric_positions, add_controls, pad4
from tools.canonicalize import import_rocketbox_motion as motion
from tools.canonicalize.import_rocketbox_motion import load_asset, world_matrices, write_glb, pack, evaluate
from tools.canonicalize.retarget_to_canonical_v1 import read_accessor

OUT = motion.OUT/'v2'
ACTORS = [f'{s}_{a}_01' for a in ['Adult','Child'] for s in ['Female','Male']]
LEVELS = ['mid','low','high','full']


def digest(data):
    return hashlib.sha256(data).hexdigest()


def profile(doc):
    world = world_matrices(doc)
    joints = {node['name']:world[i][:3,3] for i,node in enumerate(doc['nodes'])}
    pelvis = joints['Bip01 Pelvis']
    length = float(np.linalg.norm(pelvis-joints['Bip01 L Foot']))
    reference = dict(female=.8344, male=.8023, female_child=.7001, male_child=.6338)
    matches = [k for k,v in reference.items() if abs(length/v-1)<.005]
    if len(matches)!=1:
        raise ValueError(f'Unrecognized native leg measure {length}')
    return dict(family=matches[0], leg_m=length,
                hip_m=float(pelvis[1]-joints['Bip01 L Toe0'][1]),
                joints=[len(s['joints']) for s in doc['skins']])


def compact(doc, arrays):
    """Lossless sparse morph deltas. Preserve a dense zero when no vertex moves."""
    targets={i for m in doc['meshes'] for p in m['primitives']
             for t in p.get('targets',[]) for i in t.values()}
    blob=bytearray()
    doc['bufferViews']=[]
    shared={}
    def store(a):
        data=a.tobytes()
        key=digest(data)
        if key not in shared:
            shared[key]=len(doc['bufferViews'])
            doc['bufferViews'].append(dict(buffer=0,byteOffset=len(blob),byteLength=len(data)))
            blob.extend(pad4(data))
        return shared[key]
    for i,(acc,a) in enumerate(zip(doc['accessors'],arrays,strict=True)):
        acc.pop('byteOffset',None)
        for key in ['min','max']:
            if key in acc:
                acc[key]=getattr(a,key)(axis=0).tolist()
        if i in targets and len(a)<=65535:
            ids=np.flatnonzero(np.any(a!=0,axis=1)).astype('<u2')
            if 0<len(ids)<len(a)*.75:
                acc.pop('bufferView',None)
                acc['sparse']=dict(count=len(ids),indices=dict(componentType=5123,bufferView=store(ids)),
                                   values=dict(bufferView=store(a[ids])))
                continue
        acc['bufferView']=store(a)
    doc['buffers']=[dict(byteLength=len(blob))]
    return bytes(blob)


def textures(doc, images, folder, tmp, encoder):
    color={doc['textures'][m['pbrMetallicRoughness']['baseColorTexture']['index']]['source']
           for m in doc['materials'] if 'baseColorTexture' in m.get('pbrMetallicRoughness',{})}
    for i,(img,data) in enumerate(zip(doc['images'],images,strict=True)):
        mode='srgb' if i in color else 'linear'
        name=digest(data+mode.encode())+('.ktx2' if encoder else '.png')
        target=folder/name
        if not target.exists():
            if encoder:
                png=tmp/'image.png'
                png.write_bytes(data)
                subprocess.run([encoder,'--t2','--genmipmap','--zcmp','6','--assign_oetf',mode,
                                '--threads','2',str(tmp/name),str(png)],check=True)
                shutil.copyfile(tmp/name,target)
            else:
                target.write_bytes(data)
        img.pop('bufferView')
        img.pop('mimeType')
        img['uri']=name


def convert(path, label, decoder, folder, tmp, encoder):
    doc,blob,_=load_asset(path)
    info=profile(doc)
    arrays,images=expand(doc,blob,decoder)
    metric_positions(doc,arrays)
    native=deepcopy(doc)
    add_controls(doc, info['family'])
    doc['scenes'][0]['extras']['il_teatrino'].update(avatar=label,**info)
    textures(doc,images,folder,tmp,encoder)
    blob=compact(doc,arrays)
    motion.bind_player(folder/path.name,doc,blob)
    info['triangles']=sum(doc['accessors'][p['indices']]['count']//3 for m in doc['meshes'] for p in m['primitives'])
    info['morphs']=max(len(m.get('extras',{}).get('targetNames',[])) for m in doc['meshes'])
    info['textures']=[i['uri'] for i in doc['images']]
    info['layout']=[[m['name'] for m in doc['materials']],
                    [[p['material'] for p in m['primitives']] for m in doc['meshes']],
                    [[doc['nodes'][i]['name'] for i in s['joints']] for s in doc['skins']]]
    return info,native


def reduce_clip(doc, arrays, anim):
    """Reduce constant curves and quantize rotations only within the whole-rig FK budget."""
    times,base=evaluate(doc,arrays,anim)
    work=list(arrays)
    packed={}
    for ch in anim['channels']:
        i=anim['samplers'][ch['sampler']]['output']
        a=arrays[i]
        if ch['target']['path']=='rotation':
            q=np.rint(np.clip(a,-1,1)*32767).astype('<i2')
            packed[i]=q
            work[i]=q.astype('f4')/32767
    _,trial=evaluate(doc,work,anim)
    error=max(float(np.max(np.linalg.norm(trial[n][:,:3,3]-m[:,:3,3],axis=1))) for n,m in base.items())
    if error>.0005:
        packed={}
        error=0.
    return packed,error


def export_clips(path,folder):
    doc,blob,_=load_asset(path)
    arrays=[read_accessor(doc,blob,i) for i in range(len(doc['accessors']))]
    index={}
    for a in doc['animations']:
        if a['name'].endswith('_in_place'):
            continue
        group=[a]+[b for b in doc['animations'] if b['name']==a['name']+'_in_place']
        result={**doc,'animations':deepcopy(group),'accessors':[]}
        remap={}
        values=[]
        def add(arr,acc):
            key=(arr.dtype.str,arr.shape,digest(arr.tobytes()))
            if key not in remap:
                remap[key]=len(values)
                values.append(arr)
                result['accessors'].append({**acc,'count':len(arr)})
            return remap[key]
        for j,anim in enumerate(result['animations']):
            packed,error=reduce_clip(doc,arrays,group[j])
            for s in anim['samplers']:
                src,dst=s['input'],s['output']
                acc=doc['accessors'][dst].copy()
                data=arrays[dst]
                if dst in packed:
                    data=packed[dst]
                    acc.update(componentType=5122,normalized=True)
                keys=arrays[src]
                if np.all(data==data[0]):
                    data=data[:1]
                    keys=keys[:1]
                s['input']=add(keys[:,None],doc['accessors'][src])
                s['output']=add(data,acc)
            index[anim['name']]=dict(file=a['name']+'.glb#Animation'+str(j),max_fk_m=error,
                                     duration=float(arrays[src][-1]),**anim.get('extras',{}))
        write_glb(folder/(a['name']+'.glb'),result,pack(result,values,[]))
    return index


def bake_family(family, native, avatar, anims, decoder, folder, tmp):
    base=family.split('_')[0]
    work=tmp/family
    work.mkdir()
    shutil.copyfile(avatar,work/f'{base.title()}_Adult_01.mid.canonical.glb')
    index=motion.bake(anims,decoder,base,output=work,fit=native if family.endswith('_child') else None)
    clips=export_clips(work/(base+'.glb'),folder)
    assert clips.keys()==index.keys()
    return clips


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('archives',type=Path,help='mid.zip, high.zip, full.zip, low.zip, animations.zip')
    ap.add_argument('--decoder',required=True,type=Path)
    ap.add_argument('--toktx',type=Path)
    ap.add_argument('--actors',nargs='+',default=ACTORS)
    ap.add_argument('--all',action='store_true')
    ap.add_argument('--out',type=Path,default=OUT)
    args=ap.parse_args()
    out=args.out
    out.mkdir(parents=True,exist_ok=True)
    zips={l:zipfile.ZipFile(args.archives/(l+'.zip')) for l in LEVELS+['animations']}
    catalog=json.loads(zips['mid'].read('index.json'))
    assert catalog['version']=='0.1.5'
    decoder=ctypes.CDLL(str(args.decoder.resolve()))
    files=[Path(__file__),Path(motion.__file__),Path(import_rocketbox.__file__),
           Path(retarget_to_canonical_v1.__file__),*rocketbox_profile.PROFILE_SOURCES,args.decoder,args.archives/'animations.zip']
    if args.toktx:
        files.append(args.toktx)
    recipe=digest(b''.join(f.read_bytes() for f in files))
    manifest=out/'catalog.json'
    index=json.loads(manifest.read_text()) if manifest.exists() else dict(schema=1,avatars={},clips={})
    entries={e['id']:e for e in catalog['avatars']}
    with tempfile.TemporaryDirectory() as td:
        tmp=Path(td)
        for f in ['LICENSE-ROCKETBOX.md','CREDITS.md']:
            (out/f).write_bytes(zips['mid'].read(f))
        for sex in ('female','male'):
            name=f'rocketbox-anims-{sex}.glb'
            (tmp/name).write_bytes(zips['animations'].read(name))
        for label in dict.fromkeys(ACTORS+list(entries) if args.all else ACTORS+args.actors):
            entry=entries[label]
            key=digest((recipe+json.dumps(entry,sort_keys=True)).encode())
            prev=index['avatars'].get(label,{})
            if prev.get('key')==key and all((out/p).is_file() and digest((out/p).read_bytes())==h for p,h in prev['files'].items()):
                print('cached',label)
                continue
            levels={}
            paths=[]
            for level in LEVELS:
                data=entry['levels'][level]
                src=tmp/data['file']
                raw=zips[level].read(src.name)
                if digest(raw)!=data['sha256']:
                    raise ValueError(src.name)
                src.write_bytes(raw)
                info,native=convert(src,label,decoder,out,tmp,args.toktx)
                info['file']=src.name
                paths.extend([src.name,*info['textures']])
                levels[level]=info
                if level=='mid':
                    family=info['family']
                    if label in ACTORS:
                        index['clips'][family]=bake_family(family,native,out/src.name,tmp,decoder,out/family,tmp)
                        paths.extend(str(p.relative_to(out)) for p in (out/family).glob('*.glb'))
                assert info['family']==family and info['layout']==levels['mid']['layout']
            index['avatars'][label]=dict(key=key,family=family,levels=levels,
                                         files={p:digest((out/p).read_bytes()) for p in paths})
            temporary=manifest.with_suffix('.partial')
            temporary.write_text(json.dumps(index,indent=2,sort_keys=True))
            temporary.replace(manifest)
            print(label,family,len(paths))
if __name__=='__main__':
    main()
