#include "ufbx.h"
#include <stdio.h>
#include <math.h>
static void sample(ufbx_scene *s) {
 for(size_t i=0;i<s->nodes.count;i++){
  ufbx_node *n=s->nodes.data[i];
  if(!n->bone) continue;
  ufbx_matrix m=n->node_to_world;
  printf("%s",n->name.data);
  for(int k=0;k<12;k++) printf(" %.10g",m.v[k]);
  puts("");
 }
}
int main(int argc,char **argv){
 if(argc!=2)return 1;
 ufbx_load_opts opt={0};
 opt.target_axes=ufbx_axes_right_handed_y_up;
 opt.target_unit_meters=1;
 ufbx_error err;
 ufbx_scene *s=ufbx_load_file(argv[1],&opt,&err);
 if(!s || !s->anim_stacks.count)return 2;
 ufbx_anim *a=s->anim_stacks.data[0]->anim;
 double duration=a->time_end-a->time_begin;
 int frames=(int)ceil(duration*30);
 fprintf(stderr,"%zu bones %.5f seconds %.1f fps\n",s->bones.count,duration,s->settings.frames_per_second);
 printf("%.10g %d\n",duration,frames);
 sample(s);
 for(int f=0;f<=frames;f++){
  ufbx_scene *v=ufbx_evaluate_scene(s,a,a->time_begin+duration*f/frames,NULL,&err);
  if(!v)return 3;
  sample(v);
  ufbx_free_scene(v);
 }
 ufbx_free_scene(s);
}
