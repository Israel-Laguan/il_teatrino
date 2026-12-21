"""Aggregate raw, like-for-like editor samples without silently dropping trials."""
import json
from tools.experiments.rocketbox_lab import OUT, COUNTS, MODELS
import numpy as np

def summarize(phase,n):
    rows=[json.loads((OUT/'bench'/phase/str(i)/str(n)/f'{phase}{n}.json').read_text()) for i in range(3)]
    assert all(r['bound']==n and len(r['frames_ms_animation_ms'])==600 for r in rows)
    frames,anim=np.vstack([r['frames_ms_animation_ms'] for r in rows]).T
    counts=np.loadtxt(OUT/'draws'/phase/str(n)/'commands.csv',delimiter=',',skiprows=1)
    median=lambda k:np.median([r[k] for r in rows])
    return dict(phase=phase,n=n,load=median('load_ms'),warm=median('warm_ms'),unload=median('unload_ms'),
                scrub=median('scrub_ms'),fps=1000/frames.mean(),p50=np.median(frames),p95=np.percentile(frames,95),
                p99=np.percentile(frames,99),animation=np.median(anim),graphs=median('graphs'),
                triangles=median('visible_triangles'),draws=np.median(counts[-150:,4:].sum(axis=1)),
                rss=np.median([r['loaded']['rss_mib'] for r in rows]),gtt=np.median([r['loaded']['gtt_mib'] for r in rows]))

def disk():
    catalog=json.loads((MODELS/'v2/catalog.json').read_text())
    result={}
    for phase in ('before','after'):
        for kind in ('body','motion'):
            files=set()
            for rig in ('male','female'):
                name=rig.title()+'_Adult_01'
                if phase=='before':
                    files.add(MODELS/(name+'.mid.canonical.glb' if kind=='body' else rig+'.glb'))
                elif kind=='body':
                    tier=catalog['avatars'][name]['levels']['mid']
                    files.update(MODELS/'v2'/p for p in [tier['file'],*tier['textures']])
                else:
                    files.update((MODELS/'v2'/rig).glob('*.glb'))
            result[phase+'_'+kind]=sum(f.stat().st_size for f in files)
    return result

if __name__=='__main__':
    results=[summarize(phase,n) for n in COUNTS for phase in ('before','after')]
    (OUT/'summary.json').write_text(json.dumps(dict(bytes=disk(),results=results),indent=2))
    print(disk())
    print('| '+' | '.join(results[0])+' |')
    print('|'+'---|'*len(results[0]))
    for r in results:
        print('| '+' | '.join(str(round(v,3)) if isinstance(v,float) else str(v) for v in r.values())+' |')
