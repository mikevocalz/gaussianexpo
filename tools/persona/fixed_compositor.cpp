// Offline depth pass and premultiplied Gaussian point compositor.
#include <algorithm>
#include <cmath>
#include <vector>
extern "C" void draw(int w,int h,int n,const float* points,const float* colors,float* out,float sigma){
 std::vector<float> z(w*h,-10000);
 for(int pass=0;pass<2;pass++)for(int i=0;i<n;i++){
  const float *p=points+3*i,*rgb=colors+4*i;
  int x=std::lround(p[0]),y=std::lround(p[1]);
  if(x<3||x>=w-3||y<3||y>=h-3||rgb[3]<=0)continue;
  if(!pass){for(int u=-1;u<=1;u++)for(int v=-1;v<=1;v++){
   int q=(y+v)*w+x+u;z[q]=std::max(z[q],p[2]);} continue;}
  for(int u=-3;u<=3;u++)for(int v=-3;v<=3;v++){
   int q=(y+v)*w+x+u;
   if(z[q]>p[2]+2.8f)continue;
   float dx=x+u-p[0],dy=y+v-p[1],wt=std::exp(-.5f*(dx*dx+dy*dy)/(sigma*sigma));
   for(int k=0;k<4;k++)out[4*q+k]+=wt*rgb[k];
  }
 }
}
