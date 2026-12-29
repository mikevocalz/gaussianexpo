// Offline depth pass and premultiplied Gaussian point compositor.
#include <algorithm>
#include <cmath>
#include <vector>
extern "C" void depth(int w,int h,const float* v,int count,const int* faces,float* z){
 for(int i=0;i<count;i++){
  const float *a=v+3*faces[i*3],*b=v+3*faces[i*3+1],*c=v+3*faces[i*3+2];
  float bx=b[0]-a[0],by=b[1]-a[1],cx=c[0]-a[0],cy=c[1]-a[1],det=bx*cy-by*cx;
  if(std::abs(det)<1e-6f)continue;
  int x0=std::max(0,int(std::ceil(std::min({a[0],b[0],c[0]}))));
  int x1=std::min(w-1,int(std::max({a[0],b[0],c[0]})));
  int y0=std::max(0,int(std::ceil(std::min({a[1],b[1],c[1]}))));
  int y1=std::min(h-1,int(std::max({a[1],b[1],c[1]})));
  for(int y=y0;y<=y1;y++)for(int x=x0;x<=x1;x++){
   float u=((x-a[0])*cy-(y-a[1])*cx)/det,t=((y-a[1])*bx-(x-a[0])*by)/det;
   if(u>=0 && t>=0 && u+t<=1)z[y*w+x]=std::max(z[y*w+x],a[2]+u*(b[2]-a[2])+t*(c[2]-a[2]));
  }
 }
}
extern "C" void draw(int w,int h,int n,const float* points,const float* colors,float* out,float sigma){
 std::vector<float> z(w*h,-10000);
 for(int pass=0;pass<2;pass++)for(int i=0;i<n;i++){
  const float *p=points+3*i,*rgb=colors+4*i;
  int x=std::lround(p[0]),y=std::lround(p[1]);
  if(x<3||x>=w-3||y<3||y>=h-3||rgb[3]<=0)continue;
  if(!pass){for(int u=-1;u<=1;u++)for(int v=-1;v<=1;v++){
   int q=(y+v)*w+x+u;z[q]=std::max(z[q],p[2]);} continue;}
  for(int u=-2;u<=2;u++)for(int v=-2;v<=2;v++){
   int q=(y+v)*w+x+u;
   if(z[q]>p[2]+20)continue;
   float dx=x+u-p[0],dy=y+v-p[1],wt=std::exp(-.5f*(dx*dx+dy*dy)/(sigma*sigma));
   for(int k=0;k<4;k++)out[4*q+k]+=wt*rgb[k];
  }
 }
}
