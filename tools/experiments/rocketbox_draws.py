"""Separate whole-editor Mesa Vulkan submission counters. Run outside timing trials."""
from tools.experiments.rocketbox_lab import Editor, OUT, COUNTS
import os
import sys
phase=sys.argv[1]
for n in COUNTS:
    dest=OUT/'draws'/phase/str(n)
    dest.mkdir(parents=True,exist_ok=True)
    path=dest/'commands.csv'
    os.environ['VK_INSTANCE_LAYERS']='VK_LAYER_MESA_overlay'
    os.environ['VK_LAYER_MESA_OVERLAY_CONFIG']=f'no_display=1,draw=1,draw_indexed=1,draw_indirect=1,draw_indexed_indirect=1,draw_indirect_count=1,draw_indexed_indirect_count=1,fps_sampling_period=1,output_file={path}'
    ed=Editor(dest)
    try:
        ed.open(phase+str(n),n)
        ed.measure(300,True)
    finally:
        ed.close()
    print(n,path.stat().st_size,flush=True)
