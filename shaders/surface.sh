//#vary
float4 v_rel;
float4 v_nrm;
float2 v_uv;
float3 v_fog;
float4 v_col;
float4 v_shd;
//#common
float3 skyColor(float3 d){
  float t=sqrt(saturate(d.y+0.012));
  float3 c=lerp(pc[4].rgb,pc[2].rgb,t);
  float s=saturate(dot(d,pc[0].xyz));
  float low=1.0-saturate(d.y*1.6);
  float s2=s*s; float s5=s2*s2*s; float s16=s5*s5*s5*s; float s48=s16*s16*s16;
  return c+pc[5].rgb*(s5*0.45*low+s48*0.5);
}
float3 tone(float3 x){
  x=x*pc[7].w;
  x=saturate((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14));
  float3 r=sqrt(x); return r*(1.13-0.13*r);
}
float shadowTap(float2 uv,float z){ return TEX0(tex6,uv).r<z?0.0:1.0; }
float shadowAt(float3 p,float far){
  if(p.x<0.01||p.y<0.01||p.x>0.99||p.y>0.99||p.z>0.999) return 1.0;
  float t=pc[9].x; float z=p.z-pc[9].y;
  float2 g=p.xy/t; float2 f=frac(g); float2 b=(floor(g)+0.5)*t; float2 q=1.0-f;
  BRANCH if(far>CRISP){
    float2 h=g-0.5; float2 k=frac(h); float2 o=(floor(h)+0.5)*t;
    float n=lerp(lerp(shadowTap(o,z),shadowTap(o+float2(t,0.0),z),k.x),lerp(shadowTap(o+float2(0.0,t),z),shadowTap(o+float2(t,t),z),k.x),k.y);
    float2 e4=saturate((abs(p.xy-0.5)-0.42)*14.0);
    return lerp(n,1.0,max(e4.x,e4.y));
  }
  float r=(shadowTap(b+float2(-t,-t),z)*q.x+shadowTap(b+float2(0.0,-t),z)+shadowTap(b+float2(t,-t),z)*f.x)*q.y;
  r+=shadowTap(b+float2(-t,0.0),z)*q.x+shadowTap(b,z)+shadowTap(b+float2(t,0.0),z)*f.x;
  r+=(shadowTap(b+float2(-t,t),z)*q.x+shadowTap(b+float2(0.0,t),z)+shadowTap(b+float2(t,t),z)*f.x)*f.y;
  r*=0.25;
  float2 e=saturate((abs(p.xy-0.5)-0.42)*14.0);
  return lerp(r,1.0,max(e.x,e.y));
}
float3 lamp(int i,float3 rel,float3 n){
  float4 lp=pc[12+i*2]; float4 lc=pc[13+i*2];
  float3 d=lp.xyz-rel; float r2=dot(d,d);
  float k=saturate(1.0-r2*lp.w); float3 l=d/sqrt(r2+0.0001);
  float wrap=saturate(dot(n,l)*0.75+0.25);
  float cone=lc.w>1.5?1.0:saturate((dot(-l,pc[28+i].xyz)-lc.w)*6.0);
  return lc.rgb*(k*k*wrap*cone);
}
float3 lamps(float3 rel,float3 n){
  float3 sum=float3(0.0,0.0,0.0);
  LOOP for(int i=0;i<4;i++){ STOP(i) sum+=lamp(i,rel,n); }
  BRANCH if(pc[9].z>4.0){ LOOP for(int j=4;j<8;j++){ STOP(j) sum+=lamp(j,rel,n); } }
  return sum;
}
// Sun and sky through the windows of a room; the fourth part is how open its curtains leave it.
float4 windows(float3 rel,float3 n){
  float3 q=float3(dot(pc[36].xyz,rel)+pc[36].w,rel.y+pc[38].w,dot(pc[37].xyz,rel)+pc[37].w);
  float3 m=float3(dot(pc[36].xyz,n),n.y,dot(pc[37].xyz,n));
  float3 v=q+m*0.04; float3 s=pc[39].xyz; float t=max(-q.z,0.0)/max(s.z,0.03); float2 h=q.xy+s.xy*t; float e=1.0/(0.012+t*0.011);
  float sun=0.0; float sky=0.0; float open=pc[39].w;
  LOOP for(int i=0;i<5;i++){
    float4 a=pc[40+i*2]; float4 b=pc[41+i*2];
    BRANCH if(v.x>b.x&&v.x<b.y&&v.z>b.z){
    float w=floor(b.w); float k=floor(w/64.0);
    float2 c=(a.xz+a.yw)*0.5;
    float2 g=saturate((h-a.xz)*e+0.5)*saturate((a.yw-h)*e+0.5);
    sun+=g.x*g.y*saturate((abs(h.x-c.x)-0.02)*e+0.5)*k*0.02;
    float3 d=float3(c.x,c.y,0.0)-q; float r2=dot(d,d)+0.02; d*=1.0/sqrt(r2);
    float size=max(a.y-a.x,0.0)*max(a.w-a.z,0.0)*saturate(0.12-q.z*3.0);
    sky+=(w-k*64.0)*0.0159*size*saturate(d.z)*(saturate(dot(m,d))*0.7+0.3)/(r2+size*0.7);
    open=(b.w-w)*1.02; }
  }
  return float4(pc[1].rgb*(sun*saturate(dot(n,pc[0].xyz)))+pc[38].rgb*sky,open);
}
//#vs
float3 lp=a_pos; float4 nn=a_nrm*2.0-1.0; float3 rel; float3 nr; float4 col=a_col;
#if defined(SKINNED)
  float3 p=float3(0.0,0.0,0.0); float3 q=float3(0.0,0.0,0.0);
  for(int i=0;i<4;i++){
    int b=int(a_bone[i]*255.0+0.5)*3; float w=a_wgt[i];
    p+=w*float3(dot(vb[b],float4(lp,1.0)),dot(vb[b+1],float4(lp,1.0)),dot(vb[b+2],float4(lp,1.0)));
    q+=w*float3(dot(vb[b].xyz,nn.xyz),dot(vb[b+1].xyz,nn.xyz),dot(vb[b+2].xyz,nn.xyz));
  }
  lp=p; nn.xyz=q;
  float4 pal=vb[198+int(a_col.r*255.0+0.5)];
  col=float4(pal.rgb*(a_col.g*1.6-0.3),pal.a);
#endif
#if defined(INSTANCED)
  float3 sway=float3(sin(vc[12].x*1.7+i_r0.w*0.31+a_pos.y),0.0,cos(vc[12].x*1.3+i_r2.w*0.27+a_pos.x))*(vc[12].y*a_nrm.w*0.09);
  lp+=sway;
  rel=float3(dot(i_r0,float4(lp,1.0)),dot(i_r1,float4(lp,1.0)),dot(i_r2,float4(lp,1.0)))+vc[13].xyz;
  nr=normalize(float3(dot(i_r0.xyz,nn.xyz),dot(i_r1.xyz,nn.xyz),dot(i_r2.xyz,nn.xyz)));
  if(a_col.r>0.99&&a_col.b>0.99&&a_col.g<0.01) col=float4(i_tint.rgb,a_col.a); else col.rgb*=i_tint.a;
#else
  rel=float3(dot(vc[6],float4(lp,1.0)),dot(vc[7],float4(lp,1.0)),dot(vc[8],float4(lp,1.0)));
  nr=normalize(float3(dot(vc[6].xyz,nn.xyz),dot(vc[7].xyz,nn.xyz),dot(vc[8].xyz,nn.xyz)));
  #if !defined(SKINNED) && !defined(TERRAIN)
  if(a_col.r>0.99&&a_col.b>0.99&&a_col.g<0.01) col=vc[14];
  #endif
#endif
o_pos=float4(dot(vc[0],float4(rel,1.0)),dot(vc[1],float4(rel,1.0)),dot(vc[2],float4(rel,1.0)),dot(vc[3],float4(rel,1.0)));
v_rel=float4(rel,length(rel));
v_nrm=float4(nr,a_nrm.w);
v_uv=a_uv;
// Haze colour changes slowly across the view, so the corners are enough; vc[18..21] mirror the sky.
float3 fd=normalize(float3(v_rel.x,max(v_rel.y,0.015*v_rel.w),v_rel.z));
float fs=saturate(dot(fd,vc[20].xyz)); float fs2=fs*fs; float fs5=fs2*fs2*fs; float fs16=fs5*fs5*fs5*fs;
v_fog=lerp(vc[18].rgb,vc[19].rgb,sqrt(saturate(fd.y+0.012)))+vc[21].rgb*(fs5*0.45*(1.0-saturate(fd.y*1.6))+fs16*fs16*fs16*0.5);
v_col=col;
float graze=1.0-saturate(-dot(nr,vc[11].xyz)/sqrt(dot(vc[11].xyz,vc[11].xyz)+0.0000001));
float3 sp=rel+nr*(0.03+0.16*graze);
v_shd=float4(dot(vc[9],float4(sp,1.0))*0.5+0.5,0.5-dot(vc[10],float4(sp,1.0))*0.5,dot(vc[11],float4(sp,1.0)),rel.y+vc[5].y);
//#ps
float3 n=normalize(v_nrm.xyz); float3 view=v_rel.xyz/max(v_rel.w,0.001);
float4 mode=pc[8]; float3 glow=float3(0.0,0.0,0.0);
#if defined(TERRAIN)
  float4 g=TEX(tex0,v_uv*0.22); float4 g2=TEX(tex0,v_uv*0.031);
  float4 r=TEX(tex1,v_uv*0.13); float4 s=TEX(tex2,v_uv*0.25); float4 f=TEX(tex3,v_uv*0.2);
  float macro=TEX(tex5,v_uv*0.0023).r*0.7+TEX(tex5,v_uv*0.019).r*0.3;
  float4 w=v_col; w.g=saturate((w.g-0.5+(r.a-g.a)*0.5)*3.0+0.5); w.b=saturate((w.b-0.5)*2.5+0.5);
  float3 grass=lerp(g.rgb,g2.rgb,0.45)*lerp(float3(1.15,1.0,0.62),float3(0.72,0.98,0.7),macro)*1.15;
  grass*=lerp(float3(1.0,1.0,1.0),float3(1.55,1.02,0.62),w.r);
  s.rgb=lerp(s.rgb,float3(0.9,0.93,0.98),saturate(w.r*2.0-0.9)*w.b);
  float4 base=float4(lerp(grass,f.rgb,w.a),g.a);
  base=lerp(base,r,w.g); base=lerp(base,s,w.b);
  float3 alb=base.rgb*(0.75+0.5*macro); float h=base.a; float gloss=0.12;
#else
  float4 t=TEX(tex0,v_uv);
  #if defined(SKINNED)
  t=lerp(t,float4(0.96,0.96,0.96,0.5),saturate((v_col.a-0.18)*20.0));
  #endif
  #if defined(CUTOUT)
  if(t.a<0.42) discard;
  t.a=0.4;
  #endif
  float3 alb=t.rgb; float h=t.a; float gloss=v_col.a;
  float glass=mode.x*saturate((t.a-0.62)*8.0);
  alb*=lerp(v_col.rgb,float3(1.0,1.0,1.0),glass); gloss=lerp(gloss,0.95,glass);
  float2 cell=floor(v_uv*2.0); float rnd=frac(sin(dot(cell,float2(12.9898,78.233))+v_col.r*43.0)*43758.5453);
  float lit=glass*pc[7].y*step(pc[11].z,rnd);
  glow+=lerp(lerp(float3(1.0,0.62,0.28),float3(0.75,0.86,1.0),step(0.92,rnd))*(0.35+rnd*0.9)*lit,t.rgb*t.rgb*float3(5.0,3.6,2.1)*glass*pc[7].y,mode.y);
  glow+=alb*alb*mode.z;
#endif
#if !defined(CUTOUT)
float near=saturate(1.0-v_rel.w/CRISP);
float3 px=ddx(v_rel.xyz),py=ddy(v_rel.xyz); float hx=ddx(h),hy=ddy(h);
BRANCH if(near>0.0&&mode.w>0.0){
  float3 r1=cross(py,n),r2=cross(n,px); float det=dot(px,r1);
  float3 gr=(r1*hx+r2*hy)*sign(det); n=normalize(abs(det)*n-gr*(mode.w*(0.05-0.036*pc[7].z)*near));
}
#endif
alb*=alb;
float wet=pc[7].x*saturate(n.y*1.4-0.3)*(1.0-pc[7].z);
alb*=1.0-wet*0.45; gloss=lerp(gloss,0.9,wet*(0.55+0.45*(1.0-h)));
float ndl=dot(n,pc[0].xyz);
#if defined(CUTOUT)
ndl=ndl*0.55+0.4;
#endif
float sh=1.0-step(0.5,pc[7].z);
BRANCH if(ndl>0.0&&pc[7].z<0.5) sh=shadowAt(v_shd.xyz,v_rel.w);
float ao=v_nrm.w;
#if defined(INSTANCED)
ao=1.0;
#endif
float up=n.y*0.5+0.5;
float3 amb=lerp(pc[3].rgb,pc[10].rgb,up)*ao;
float4 day=float4(0.0,0.0,0.0,1.0);
#if !defined(GLAZE)
BRANCH if(pc[7].z>0.5) day=windows(v_rel.xyz,normalize(v_nrm.xyz));
#endif
amb*=0.14+0.86*day.a;
float3 light=pc[1].rgb*(saturate(ndl)*sh)+day.rgb*(0.4+0.6*ao)+amb;
BRANCH if(pc[7].y>0.02||pc[7].z>0.5) light+=lamps(v_rel.xyz,n);
float3 c=alb*light;
float polish=max(gloss*gloss-0.018,0.0); float fres=0.0;
BRANCH if(polish>0.0){
float3 refl=reflect(view,n);
float fk=1.0-saturate(-dot(view,n)); float fk2=fk*fk; fres=fk2*fk2*fk;
float3 env=lerp(pc[3].rgb*0.6,lerp(pc[4].rgb,pc[2].rgb,saturate(abs(refl.y)*1.2)),saturate(refl.y*3.0+0.6));
env=lerp(env,amb*0.6,pc[7].z);
c+=env*(polish*(0.05+0.75*fres))*ao;
}
float sp=0.0;
BRANCH if(ndl>0.0&&sh>0.0&&polish>0.0){ float3 hv=normalize(pc[0].xyz-view); sp=pow(saturate(dot(n,hv)),8.0+gloss*gloss*340.0)*(gloss*gloss*3.2); c+=pc[1].rgb*(sp*sh); }
c+=glow;
float wy=v_shd.w; float fd=v_rel.w;
float fog=1.0-exp(-fd*pc[4].w/(1.0+max(wy,0.0)*0.0016)-max(fd-9000.0,0.0)*0.0007);
fog*=1.0-pc[7].z;
fog=saturate(fog*1.012-0.012);
if(fog>0.0) c=lerp(c,v_fog,fog);
o_col=float4(tone(c),saturate(dot(glow,float3(0.5,0.5,0.5))+sp*sh*0.12*gloss));
#if defined(GLAZE)
o_col=float4(tone(c),saturate(0.34+mode.y+fres*0.6+sp));
#endif
