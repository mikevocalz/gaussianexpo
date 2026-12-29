#include <algorithm>
#include <cmath>
#include <limits>
using namespace std;
// Rasterize projected triangle vertices to a surface ID and barycentric buffer.
extern "C" void raster(int w,int h,int n,const float *data,int *idx,float *pixels){
 for(int i=0;i<n;i++){
  auto a=data+9*i,b=a+3,c=b+3;
  float dx=b[0]-a[0],dy=b[1]-a[1],ex=c[0]-a[0],ey=c[1]-a[1],d=dx*ey-ex*dy;
  if(!isfinite(d)||abs(d)<1e-7f)continue;
  int x0=max(0,int(ceil(min({a[0],b[0],c[0]}))));
  int x1=min(w-1,int(floor(max({a[0],b[0],c[0]}))));
  int y0=max(0,int(ceil(min({a[1],b[1],c[1]}))));
  int y1=min(h-1,int(floor(max({a[1],b[1],c[1]}))));
  for(int y=y0;y<=y1;y++) for(int x=x0;x<=x1;x++){
    float u=((x-a[0])*ey-(y-a[1])*ex)/d,v=(dx*(y-a[1])-dy*(x-a[0]))/d,t=1-u-v;
    if(min({u,v,t})<-.00001f)continue;
    int k=y*w+x;
    float z=t*a[2]+u*b[2]+v*c[2];
    auto p=pixels+4*k;
    if(idx[k]>=0&&p[0]<=z)continue;
    idx[k]=i;p[0]=z;p[1]=t;p[2]=u;p[3]=v;
  }
 }
}
